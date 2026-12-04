use reedline::MenuBuilder;

use crate::theme::{Role, Theme};

use super::{completer, edit_mode, highlighter, hinter, history, validator};
use crate::{InputBackend, ReadResult, ShellError, input_backend::InteractivePrompt, refs};

/// Represents an interactive shell capable of taking commands from standard input
/// and reporting results to standard output and standard error streams.
pub struct ReedlineInputBackend {
    reedline: Option<reedline::Reedline>,
    /// neosh: told `set -o vi` before each line.
    bindings: std::sync::Arc<tokio::sync::Mutex<edit_mode::UpdatableBindings>>,
    /// neosh: the theme the menu and hint were drawn in, and whether colour is off.
    theme: Theme,
    disable_color: bool,
}

const COMPLETION_MENU_NAME: &str = "completion_menu";

impl ReedlineInputBackend {
    /// Returns a new interactive shell instance, created with the provided options.
    ///
    /// # Arguments
    ///
    /// * `options` - Options for creating the input backend.
    /// * `shell_ref` - Shell that the backend will be used with.
    pub fn new(
        options: &crate::UIOptions,
        shell_ref: &refs::ShellRef<impl brush_core::ShellExtensions>,
    ) -> Result<Self, ShellError> {
        // Set up key bindings.
        let key_bindings = compose_key_bindings(COMPLETION_MENU_NAME);

        // Set up mutable edit mode.
        let mutable_edit_mode = edit_mode::MutableEditMode::new(key_bindings);
        let updatable_bindings = mutable_edit_mode.bindings();

        // Create helper objects that implement reedline traits; each will
        // hold a reference to the shell.
        let completer = completer::ReedlineCompleter {
            shell: shell_ref.clone(),
        };
        let validator = validator::ReedlineValidator {
            shell: shell_ref.clone(),
        };
        let highlighter = highlighter::ReedlineHighlighter {
            shell: shell_ref.clone(),
        };
        let history = history::ReedlineHistory {
            shell: shell_ref.clone(),
        };

        // neosh: the menu and the hint in the theme's colours (NSH-90),
        // made again when the theme changes (`read_line`).
        let theme = {
            let shell = tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(shell_ref.lock()));
            Theme::of_shell(&shell)
        };

        // Instantiate reedline with some defaults and hand it ownership of
        // the helpers.
        let mut reedline = reedline::Reedline::create()
            .with_ansi_colors(!options.disable_color)
            .use_bracketed_paste(!options.disable_bracketed_paste)
            .with_completer(Box::new(completer))
            .with_quick_completions(true)
            .with_validator(Box::new(validator))
            .with_hinter(hinter(shell_ref, theme, options.disable_color))
            .with_menu(completion_menu(theme))
            .with_edit_mode(Box::new(mutable_edit_mode))
            .with_history(Box::new(history))
            // neosh: a block in vi's normal mode, a bar in insert mode.
            .with_cursor_config(reedline::CursorConfig {
                vi_insert: Some(crossterm::cursor::SetCursorStyle::SteadyBar),
                vi_normal: Some(crossterm::cursor::SetCursorStyle::SteadyBlock),
                emacs: None,
            });

        // If requested, apply some additional niceties.
        if !options.disable_highlighting && !options.disable_color {
            reedline = reedline.with_highlighter(Box::new(highlighter));
        }

        let mut shell = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(shell_ref.lock())
        });

        shell.set_key_bindings(Some(updatable_bindings.clone()));
        drop(shell);

        Ok(Self {
            reedline: Some(reedline),
            bindings: updatable_bindings,
            theme,
            disable_color: options.disable_color,
        })
    }
}

impl Drop for ReedlineInputBackend {
    fn drop(&mut self) {
        // It's unpleasant to need to do so, but if we detect a panic in the process of being
        // unwound, then we arrange for our reedline::Reedline instance to *not* get dropped.
        // Without this, then there's a chance that our panic handler emitted important
        // diagnostics to stdout but dropping the Reedline object will end up erasing it
        // when the latter object's internal Painter gets dropped and, in turn, may flush
        // some not-yet-flushed terminal control sequences. This isn't theoretical; we've
        // actively seen this in various cases where a panic occurs with Reedline::read_line()
        // on the stack.
        let _ = std::fs::remove_file(line_file());
        if std::thread::panicking() {
            let reedline = std::mem::take(&mut self.reedline);
            std::mem::forget(reedline);
        }
    }
}

impl InputBackend for ReedlineInputBackend {
    /// Reads a line of input, using the given prompt.
    ///
    /// # Arguments
    ///
    /// * `prompt` - The prompt to display to the user.
    fn read_line(
        &mut self,
        shell: &crate::ShellRef<impl brush_core::ShellExtensions>,
        prompt: InteractivePrompt,
    ) -> Result<ReadResult, ShellError> {
        // neosh: vi or emacs, as `set -o` says now, and ^E's editor.
        let (vi, editor, theme) = match shell.try_lock() {
            Ok(s) => (Some(s.options().vi_mode), line_editor(&s), Some(Theme::of_shell(&s))),
            Err(_) => (None, None, None),
        };
        // neosh: `NEOSH_THEME` or `NO_COLOR` set at the prompt counts at once (NSH-92).
        if let Some(theme) = theme.filter(|t| *t != self.theme) {
            self.theme = theme;
            let disable_color = self.disable_color;
            self.reedline = self.reedline.take().map(|r| {
                r.clear_menus().with_menu(completion_menu(theme)).with_hinter(hinter(shell, theme, disable_color))
            });
        }
        if let Some(editor) = editor {
            self.reedline = self.reedline.take().map(|r| r.with_buffer_editor(editor, line_file()));
        }
        let vi = {
            let mut bindings = tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(self.bindings.lock()));
            if let Some(vi) = vi {
                bindings.set_vi(vi);
            }
            bindings.is_vi()
        };
        // neosh: what the line is left with once entered (NSH-93); the prompt
        // itself when there is none.
        let transient = InteractivePrompt {
            prompt: prompt.transient_prompt.clone().unwrap_or_else(|| prompt.prompt.clone()),
            alt_side_prompt: if prompt.transient_prompt.is_some() { String::new() } else { prompt.alt_side_prompt.clone() },
            continuation_prompt: prompt.continuation_prompt.clone(),
            transient_prompt: None,
            vi_normal_prompt: None,
        };
        self.reedline = self.reedline.take().map(|r| r.with_transient_prompt(Box::new(transient)));
        if let Some(reedline) = &mut self.reedline {
            let read = reedline.read_line(&prompt);
            // neosh: what runs next gets the terminal's own cursor back.
            if vi {
                use std::io::Write as _;
                let mut out = std::io::stdout();
                let _ = crossterm::QueueableCommand::queue(&mut out, crossterm::cursor::SetCursorStyle::DefaultUserShape);
                let _ = out.flush();
            }
            match read {
                Ok(reedline::Signal::Success(s)) => {
                    if edit_mode::is_reedline_host_command(s.as_str()) {
                        Ok(ReadResult::BoundCommand(s))
                    } else {
                        Ok(ReadResult::Input(s))
                    }
                }
                Ok(reedline::Signal::CtrlC) => Ok(ReadResult::Interrupted),
                Ok(reedline::Signal::CtrlD) => Ok(ReadResult::Eof),
                Ok(reedline::Signal::ExternalBreak(_)) => Err(ShellError::UnexpectedInputFailure),
                Ok(_) => Err(ShellError::UnexpectedInputFailure),
                Err(err) => Err(ShellError::InputError(err)),
            }
        } else {
            Ok(ReadResult::Eof)
        }
    }

    fn get_read_buffer(&self) -> Option<(String, usize)> {
        self.reedline.as_ref().map(|r| {
            (
                r.current_buffer_contents().to_owned(),
                r.current_insertion_point(),
            )
        })
    }

    fn set_read_buffer(&mut self, buffer: String, cursor: usize) {
        if let Some(reedline) = &mut self.reedline {
            reedline.run_edit_commands(&[
                reedline::EditCommand::MoveToStart { select: false },
                reedline::EditCommand::ClearToLineEnd,
                reedline::EditCommand::InsertString(buffer),
                reedline::EditCommand::MoveToPosition {
                    position: cursor,
                    select: false,
                },
            ]);
        }
    }
}

/// The completion menu, in the theme's colours (NSH-90). Its marker is empty
/// so the line does not shift while it is open; up to 10 columns, as many
/// as fit.
fn completion_menu(theme: Theme) -> reedline::ReedlineMenu {
    let selected = super::style(theme.paint(Role::MenuSelected));
    reedline::ReedlineMenu::EngineCompleter(Box::new(
        reedline::ColumnarMenu::default()
            .with_name(COMPLETION_MENU_NAME)
            .with_marker("")
            .with_columns(10)
            .with_text_style(super::style(theme.paint(Role::MenuText)))
            .with_description_text_style(super::style(theme.paint(Role::MenuDescription)))
            .with_selected_text_style(selected)
            .with_selected_match_text_style(selected),
    ))
}

/// History's suggestion after the cursor, dim and italic (NSH-90), or
/// Tab's when history has none (NSH-126).
fn hinter<SE: brush_core::ShellExtensions>(shell: &refs::ShellRef<SE>, theme: Theme, disable_color: bool) -> Box<hinter::ReedlineHinter<SE>> {
    let style = (!disable_color).then(|| super::style(theme.paint(Role::Hint)));
    Box::new(hinter::ReedlineHinter::new(shell.clone(), style))
}

/// neosh: the file ^E edits the line in, `.sh` so the editor highlights it.
fn line_file() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("neosh-line-{}.sh", std::process::id()))
}

/// neosh: `$VISUAL`, `$EDITOR` or `vi`, run as the shell runs a command: found
/// on its `PATH`, in its directory, with its exported variables.
fn line_editor<SE: brush_core::ShellExtensions>(shell: &brush_core::Shell<SE>) -> Option<std::process::Command> {
    let named = ["VISUAL", "EDITOR"]
        .iter()
        .find_map(|v| shell.env_str(v).filter(|e| !e.trim().is_empty()).map(|e| e.into_owned()))
        .unwrap_or_else(|| "vi".to_string());
    let mut words = named.split_whitespace();
    let program = words.next()?;
    let found = if program.contains('/') { Some(std::path::PathBuf::from(program)) } else { shell.find_first_executable_in_path(program) }?;
    let mut command = std::process::Command::new(found);
    command.args(words).current_dir(shell.working_dir()).env_clear();
    for (k, v) in shell.env().iter_exported() {
        if v.value().is_set() {
            command.env(k.as_str(), v.value().to_cow_str(shell).as_ref());
        }
    }
    Some(command)
}

fn compose_key_bindings(completion_menu_name: &str) -> reedline::Keybindings {
    let mut key_bindings = reedline::default_emacs_keybindings();

    // Wire up tab to completion.
    key_bindings.add_binding(
        reedline::KeyModifiers::NONE,
        reedline::KeyCode::Tab,
        reedline::ReedlineEvent::UntilFound(vec![
            reedline::ReedlineEvent::Menu(completion_menu_name.to_string()),
            reedline::ReedlineEvent::MenuNext,
            reedline::ReedlineEvent::Edit(vec![reedline::EditCommand::Complete]),
        ]),
    );
    // Wire up shift-tab for completion.
    key_bindings.add_binding(
        reedline::KeyModifiers::SHIFT,
        reedline::KeyCode::BackTab,
        reedline::ReedlineEvent::MenuPrevious,
    );

    // Add undo.
    // NOTE: To match readline, we bind Ctrl+_ to undo; in practice, the only way
    // to get that to work out is to specify Ctrl+7 for the binding. It's not clear
    // that this is terribly portable across terminals/environments.
    key_bindings.add_binding(
        reedline::KeyModifiers::CONTROL,
        reedline::KeyCode::Char('7'),
        reedline::ReedlineEvent::Edit(vec![reedline::EditCommand::Undo]),
    );

    // Capitalize.
    key_bindings.add_binding(
        reedline::KeyModifiers::ALT,
        reedline::KeyCode::Char('c'),
        reedline::ReedlineEvent::Edit(vec![
            reedline::EditCommand::CapitalizeChar,
            reedline::EditCommand::MoveWordRight { select: false },
        ]),
    );

    // Add comment.
    key_bindings.add_binding(
        reedline::KeyModifiers::ALT,
        reedline::KeyCode::Char('#'),
        reedline::ReedlineEvent::Multiple(vec![
            reedline::ReedlineEvent::Edit(vec![
                reedline::EditCommand::MoveToStart { select: false },
                reedline::EditCommand::InsertChar('#'),
            ]),
            reedline::ReedlineEvent::Enter,
        ]),
    );

    key_bindings
}
