use nu_ansi_term::Style;
use std::borrow::BorrowMut;

use crate::{completion, refs};

pub(crate) struct ReedlineCompleter<SE: brush_core::ShellExtensions> {
    pub shell: refs::ShellRef<SE>,
}

/// neosh: a candidate for the word at the cursor, found by neosh (NSH-96).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Candidate {
    /// What goes in the line, quoted as it needs.
    pub value: String,
    /// What the menu shows, when not the value (a file's name for its path).
    pub display: Option<String>,
    /// What it is, shown beside it.
    pub description: Option<String>,
    /// The characters of what the menu shows that the typed word matched.
    pub matched: Vec<usize>,
    /// Whether a space follows it.
    pub space: bool,
}

/// neosh: what neosh adds to Tab (NSH-96 to NSH-98).
#[derive(Clone, Copy)]
pub struct Aids {
    /// Candidates with what each is (carapace's) for the line at the cursor,
    /// tried before the shell's own completion: where the word they replace
    /// starts, and them. It is given the shell, a `brush_core::Shell<SE>`, to
    /// downcast.
    pub described: fn(&str, usize, &mut dyn std::any::Any) -> Option<(usize, Vec<Candidate>)>,
    /// Of the candidates, those the typed word matches as zsh's matchers
    /// would, best first: each one's index and the characters matched.
    pub matching: fn(&str, &[String]) -> Vec<(usize, Vec<usize>)>,
    /// Whether the word starting at this index of the line is where a command goes.
    pub command_word: fn(&str, usize) -> bool,
}

static AIDS: std::sync::OnceLock<Aids> = std::sync::OnceLock::new();

/// neosh: sets the aids `Aids` describes, once.
pub fn set_aids(aids: Aids) {
    let _ = AIDS.set(aids);
}

/// neosh: whether `candidate` starts with `typed`, in any case when it is
/// typed in lower case (NSH-98).
fn starts_with(candidate: &str, typed: &str) -> bool {
    let fold = !typed.chars().any(char::is_uppercase);
    let mut c = candidate.chars();
    typed.chars().all(|t| {
        c.next()
            .is_some_and(|c| c == t || (fold && c.to_lowercase().eq(t.to_lowercase())))
    })
}

impl<SE: brush_core::ShellExtensions> reedline::Completer for ReedlineCompleter<SE> {
    fn complete(&mut self, line: &str, pos: usize) -> Vec<reedline::Suggestion> {
        tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(self.complete_async(line, pos))
        })
    }
}

impl<SE: brush_core::ShellExtensions> ReedlineCompleter<SE> {
    async fn complete_async(&self, line: &str, pos: usize) -> Vec<reedline::Suggestion> {
        let mut shell_guard = self.shell.lock().await;
        let shell = shell_guard.borrow_mut().as_mut();
        // neosh: directories in the theme's colour (NSH-90).
        let directory = super::style(crate::theme::Theme::of_shell(shell).paint(crate::theme::Role::MenuDirectory));
        let Some(aids) = AIDS.get().copied() else {
            return Self::brush_completions(shell, line, pos, directory).await.0;
        };

        // neosh (NSH-96): what carapace knows, with descriptions, first.
        if let Some((start, found)) = (aids.described)(line, pos, &mut *shell) {
            if !found.is_empty() && start <= pos {
                return found
                    .into_iter()
                    .map(|c| Self::described(c, start, pos, directory))
                    .collect();
            }
        }

        // neosh (NSH-98): a word in lower case matches files and commands in
        // any case, as zsh's `m:{a-z}={A-Z}` does.
        let before = line.get(..pos).unwrap_or(line);
        let word = before
            .rsplit(|c: char| c.is_whitespace() || "|&;<>(".contains(c))
            .next()
            .unwrap_or("");
        let fold = !word.chars().any(char::is_uppercase);
        let was = shell.options().case_insensitive_pathname_expansion;
        shell.options_mut().case_insensitive_pathname_expansion = was || fold;
        let (mut suggestions, start, end) = Self::brush_completions(shell, line, pos, directory).await;
        if suggestions.is_empty() {
            suggestions = Self::matched(shell, &aids, line, start, end, directory).await;
        }
        shell.options_mut().case_insensitive_pathname_expansion = was;
        suggestions
    }

    /// brush's completions, as brush has them, and the word they replace.
    async fn brush_completions(
        shell: &mut brush_core::Shell<SE>,
        line: &str,
        pos: usize,
        directory: Style,
    ) -> (Vec<reedline::Suggestion>, usize, usize) {
        let mut completions = completion::complete_async(shell, line, pos).await;

        let insertion_index = completions.insertion_index;
        let delete_count = completions.delete_count;
        let options = completions.options;

        // neosh: brush's `compgen -c` and `-A function` give every function,
        // whatever the word; bash gives those starting with it.
        if AIDS.get().is_some() {
            let typed = line.get(insertion_index..insertion_index + delete_count).unwrap_or("");
            completions.candidates.retain(|c| {
                starts_with(c, typed) || shell.funcs().get(c.trim_end()).is_none()
            });
        }

        let suggestions = completions
            .candidates
            .into_iter()
            .map(|candidate| {
                Self::to_suggestion(line, candidate, insertion_index, delete_count, &options, directory)
            })
            .collect();
        (suggestions, insertion_index, insertion_index + delete_count)
    }

    /// neosh (NSH-98): nothing starts with the word, so the word's folder
    /// (or nothing) is completed instead and the typed word matched against
    /// what that gives, in any case, inside the name, or as letters in order.
    #[allow(clippy::string_slice, reason = "indices come from brush's tokens and rfind")]
    async fn matched(
        shell: &mut brush_core::Shell<SE>,
        aids: &Aids,
        line: &str,
        start: usize,
        end: usize,
        directory: Style,
    ) -> Vec<reedline::Suggestion> {
        let Some(typed) = line.get(start..end) else {
            return Vec::new();
        };
        // The word's folder, or its dashes: a flag is matched among flags.
        let dashes = if typed.starts_with("--") { 2 } else { usize::from(typed.starts_with('-')) };
        let base = typed.rfind('/').map_or(dashes, |i| i + 1);
        if base == typed.len() {
            return Vec::new();
        }
        let wider = format!("{}{}", &line[..start + base], &line[end..]);
        let all = completion::complete_async(shell, &wider, start + base).await;
        let mut candidates = all.candidates;
        let at_end = end == line.len();
        // Where a command goes, every command too (brush gives none for no word).
        if base == 0 && (aids.command_word)(line, start) {
            let mut names: Vec<String> = shell
                .find_executables_in_path_with_prefix("", false)
                .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .chain(shell.builtins().keys().cloned())
                .chain(shell.funcs().iter().map(|(n, _)| n.clone()).filter(|n| !n.starts_with('_')))
                .chain(shell.aliases().keys().cloned())
                .collect();
            names.sort();
            names.dedup();
            candidates.extend(names.into_iter().map(|n| if at_end { n + " " } else { n }));
        }
        let mut seen = std::collections::HashSet::new();
        candidates.retain(|c| seen.insert(c.clone()));
        let found = (aids.matching)(typed, &candidates);
        let prefix = &typed[..base];
        found
            .into_iter()
            .filter_map(|(i, matched)| {
                let mut value = candidates.get(i)?.clone();
                let mut from = start;
                let mut matched = matched;
                // A file in the word's folder shows as its name, as above.
                if all.options.treat_as_filenames && prefix.ends_with('/') && value.starts_with(prefix) {
                    value = value.split_off(prefix.len());
                    from += prefix.len();
                    let skip = prefix.chars().count();
                    matched = matched.into_iter().filter_map(|m| m.checked_sub(skip)).collect();
                }
                let append_whitespace = value.ends_with(' ');
                if append_whitespace {
                    value.pop();
                }
                let style = if value.ends_with('/') {
                    directory
                } else {
                    Style::new()
                };
                Some(reedline::Suggestion {
                    value,
                    description: None,
                    style: Some(style),
                    extra: None,
                    span: reedline::Span { start: from, end },
                    match_indices: Some(matched),
                    display_override: None,
                    append_whitespace,
                })
            })
            .collect()
    }

    /// neosh (NSH-96): one of neosh's candidates, replacing the word from `start`.
    fn described(candidate: Candidate, start: usize, pos: usize, directory: Style) -> reedline::Suggestion {
        let style = if candidate.value.ends_with('/') {
            directory
        } else {
            Style::new()
        };
        reedline::Suggestion {
            value: candidate.value,
            description: candidate.description,
            style: Some(style),
            extra: None,
            span: reedline::Span { start, end: pos },
            match_indices: Some(candidate.matched),
            display_override: candidate.display,
            append_whitespace: candidate.space,
        }
    }

    #[allow(
        clippy::string_slice,
        reason = "all indices + counts are expected to be at char boundaries"
    )]
    fn to_suggestion(
        line: &str,
        mut candidate: String,
        mut insertion_index: usize,
        mut delete_count: usize,
        options: &brush_core::completion::ProcessingOptions,
        directory: Style,
    ) -> reedline::Suggestion {
        let mut style = Style::new();

        // Special handling for filename completions.
        if options.treat_as_filenames {
            if brush_core::sys::fs::ends_with_path_separator(&candidate) {
                style = directory;
            }

            if insertion_index + delete_count <= line.len() {
                let removed = &line[insertion_index..insertion_index + delete_count];
                if let Some(last_sep_index) = brush_core::sys::fs::rfind_path_separator(removed) {
                    if candidate.starts_with(removed) {
                        candidate = candidate.split_off(last_sep_index + 1);
                        insertion_index += last_sep_index + 1;
                        delete_count -= last_sep_index + 1;
                    }
                }
            }
        }

        // See if there's whitespace at the end.
        let append_whitespace = candidate.ends_with(' ');
        if append_whitespace {
            candidate.pop();
        }

        reedline::Suggestion {
            value: candidate,
            description: None,
            style: Some(style),
            extra: None,
            span: reedline::Span {
                start: insertion_index,
                end: insertion_index + delete_count,
            },
            match_indices: None,
            display_override: None,
            append_whitespace,
        }
    }
}
