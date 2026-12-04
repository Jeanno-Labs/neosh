//! `fc` around brush's own: in a command bound to a key (`bind -x`), `fc -l`
//! lists to the newest line, as bash does there (NSH-114). Brush's always
//! leaves the newest out, taking it for the `fc` line typed.

use std::sync::OnceLock;

use brush_core::builtins::{BoxFuture, CommandExecuteFunc};
use brush_core::commands::{CommandArg, ExecutionContext};
use brush_core::ExecutionResult;
use crate::errors::Extensions as SE;

static BRUSH_FC: OnceLock<CommandExecuteFunc<SE>> = OnceLock::new();

/// Puts neosh's `fc` in place of brush's, which it then calls.
pub fn install(shell: &mut brush_core::Shell<SE>) {
    if let Some(fc) = shell.builtin_mut("fc") {
        let _ = BRUSH_FC.set(fc.execute_func);
        fc.execute_func = execute;
    }
}

/// Whether `fc`'s options, before its first other word, include `-l`.
fn lists(args: &[CommandArg]) -> bool {
    let words = args.iter().skip(1).map_while(|a| match a {
        CommandArg::String(s) if s.starts_with('-') && s != "--" && s.parse::<i64>().is_err() => Some(s),
        _ => None,
    });
    words.into_iter().any(|w| w.contains('l'))
}

fn execute(context: ExecutionContext<'_, SE>, args: Vec<CommandArg>) -> BoxFuture<'_, Result<ExecutionResult, brush_core::Error>> {
    Box::pin(async move {
        let Some(brush_fc) = BRUSH_FC.get().copied() else {
            return Ok(ExecutionResult::general_error());
        };
        let ExecutionContext { shell, command_name, params } = context;
        // A line in the newest's place for brush's `fc` to leave out, taken away after.
        let stand_in = (brush_interactive::running_bound_command() && lists(&args))
            .then(|| shell.history_mut().and_then(|h| h.add(brush_core::history::Item::new("")).ok()))
            .flatten();
        let result = brush_fc(ExecutionContext { shell: &mut *shell, command_name, params }, args).await;
        if let (Some(id), Some(h)) = (stand_in, shell.history_mut()) {
            let _ = h.delete_item_by_id(id);
        }
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // NSH-114
    #[test]
    fn only_listing_is_told_apart() {
        let args = |w: &[&str]| w.iter().map(|s| CommandArg::String((*s).to_string())).collect::<Vec<_>>();
        assert!(lists(&args(&["fc", "-lnr", "-2147483648"])));
        assert!(lists(&args(&["fc", "-n", "-l"])));
        assert!(!lists(&args(&["fc", "-s", "ls"])));
        assert!(!lists(&args(&["fc", "-1"])));
        assert!(!lists(&args(&["fc", "--", "-l"])));
    }
}
