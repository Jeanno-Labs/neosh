//! `set` around brush's own: `-o vi` and `-o emacs` turn each other off, as
//! in bash (NSH-88).

use std::sync::OnceLock;

use brush_core::builtins::{BoxFuture, CommandExecuteFunc};
use brush_core::commands::{CommandArg, ExecutionContext};
use brush_core::ExecutionResult;
use crate::errors::Extensions as SE;

static BRUSH_SET: OnceLock<CommandExecuteFunc<SE>> = OnceLock::new();

/// Puts neosh's `set` in place of brush's, which it then calls.
pub fn install(shell: &mut brush_core::Shell<SE>) {
    if let Some(set) = shell.builtin_mut("set") {
        let _ = BRUSH_SET.set(set.execute_func);
        set.execute_func = execute;
    }
}

/// Whether the last of `-o vi` and `-o emacs` in `args` is vi; `None` with neither.
fn vi_chosen(args: &[CommandArg]) -> Option<bool> {
    let words: Vec<&str> = args
        .iter()
        .skip(1)
        .map(|a| match a {
            CommandArg::String(s) => s.as_str(),
            _ => "",
        })
        .collect();
    let mut chosen = None;
    let mut i = 0;
    // Options end at `--`, `-` or the first positional parameter.
    while let Some(&w) = words.get(i) {
        if w == "--" || w == "-" || !(w.starts_with('-') || w.starts_with('+')) {
            break;
        }
        if w == "-o" || w == "+o" {
            match (w, words.get(i + 1).copied()) {
                ("-o", Some("vi")) => chosen = Some(true),
                ("-o", Some("emacs")) => chosen = Some(false),
                _ => {}
            }
            i += 1;
        }
        i += 1;
    }
    chosen
}

fn execute(context: ExecutionContext<'_, SE>, args: Vec<CommandArg>) -> BoxFuture<'_, Result<ExecutionResult, brush_core::Error>> {
    Box::pin(async move {
        let Some(brush_set) = BRUSH_SET.get().copied() else {
            return Ok(ExecutionResult::general_error());
        };
        let ExecutionContext { shell, command_name, params } = context;
        let chosen = vi_chosen(&args);
        let result = brush_set(ExecutionContext { shell: &mut *shell, command_name, params }, args).await?;
        if let (Some(vi), true) = (chosen, result.is_success()) {
            let options = shell.options_mut();
            options.vi_mode = vi;
            options.emacs_mode = !vi;
        }
        Ok(result)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // NSH-88
    #[test]
    fn the_last_of_vi_and_emacs_wins() {
        let args = |s: &[&str]| s.iter().map(|w| CommandArg::String(w.to_string())).collect::<Vec<_>>();
        assert_eq!(vi_chosen(&args(&["set", "-o", "vi"])), Some(true));
        assert_eq!(vi_chosen(&args(&["set", "-o", "vi", "-o", "emacs"])), Some(false));
        assert_eq!(vi_chosen(&args(&["set", "-o", "errexit"])), None);
        assert_eq!(vi_chosen(&args(&["set", "+o", "vi"])), None);
        assert_eq!(vi_chosen(&args(&["set", "-e", "-o", "vi", "-o", "pipefail"])), Some(true));
        assert_eq!(vi_chosen(&args(&["set", "--", "-o", "vi"])), None, "positional parameters");
        assert_eq!(vi_chosen(&args(&["set", "a", "-o", "vi"])), None, "positional parameters");
    }
}
