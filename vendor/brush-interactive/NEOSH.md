# brush-interactive, as neosh uses it

This is [brush-interactive](https://github.com/reubeno/brush) 0.4.0 from
crates.io (MIT, see LICENSE), with eleven changes. The first: `src/reedline/validator.rs`
takes a hook, `set_completes`, that neosh uses to say a line for navi is
complete even when bash would read it as unfinished (`?what's wrong`, whose
`'` opens a quote). Without it, Enter on such a line waits for more input. The same check
tells `src/reedline/highlighter.rs` to draw a line for navi as typed,
not highlighted as bash (NSH-56); and a line whose highlighting would cut
a character in two (brush can, on `志`) is drawn plain rather than panic.

A third, one line in `src/reedline/edit_mode.rs`: readline's `abort` is
bound as reedline's Esc, so neosh can give Esc back its own job after navi
mode (NSH-54) has used it.

A fourth, `src/numbers.rs`: the prompts get `\#` and `\!` put in before
brush expands them, and a prompt brush cannot expand is drawn plain
rather than ending the shell (NSH-72).

A fifth, `src/reedline/edit_mode.rs` and `src/reedline/input_backend.rs`:
`set -o vi` is honoured (NSH-88). The backend tells the bindings the shell's
`vi` option before each line, and they build reedline's `Vi` (insert mode
on the emacs bindings, so `bind -x` still works) or `Emacs`. Esc in vi's
normal mode goes to a command bound to Esc, so navi mode can be left. The
cursor is a bar or a block by mode, and the terminal's own once a line is
read. The `reedline` feature takes `crossterm` for the cursor shapes.
In vi mode ^E opens reedline's buffer editor (NSH-89), set before each line
from the shell's `$VISUAL`/`$EDITOR`, `PATH` and exported variables; readline's
`edit-and-execute-command` is that editor and then Enter.

A sixth, `src/theme.rs` and the reedline files: neosh's nine palettes
(Ocean the default) in one place (NSH-90 to NSH-92), which neosh's
starship configs are written from (NSH-106). The highlighter, the
completion menu, its directories and the history hint take their styles
from it, read from the shell's variables (`NEOSH_THEME`, `COLORTERM`,
`NO_COLOR`), so a change at the prompt counts at the next line; the `?`
of a line for navi is drawn in the palette's navi colour.

A seventh, `src/input_backend.rs` and `src/reedline/input_backend.rs`:
`InteractivePrompt` has a `transient_prompt`, handed to reedline's
`with_transient_prompt` before each line, so an entered line is left as
`❯ command` (NSH-93).

An eighth, for Tab (NSH-96 to NSH-98): `src/reedline/completer.rs` takes
hooks, `set_aids`: candidates with descriptions (carapace's) tried first,
and zsh's matchers when nothing starts with the word, retried on the
word's folder or dashes with the matched characters marked. A lower-case
word completes files in any case (`nocaseglob` while completing), and
functions brush's `compgen -c` gives that do not start with the word are
dropped. `src/completion.rs` keeps a word written from `~/` so (brush
writes the home folder out).

A ninth, `src/input_backend.rs` and `src/reedline/prompt.rs`:
`InteractivePrompt` has a `vi_normal_prompt`, the prompt as vi's normal
mode shows it (starship's `❮`, NSH-107). Reedline draws the part both
share as the prompt and the rest as its mode indicator, so a change of
mode changes only the end. They part at a character, never inside an
escape (NSH-139): after a failure `❯` and `❮` share `ESC[1;38;2;` and
differ in the colour, whose rest was drawn as text.

A tenth, `src/interactive_shell.rs`: a command bound to a key (`bind -x`)
runs as in bash (NSH-114): `READLINE_LINE` and `READLINE_POINT` are set
for an empty line too, a `READLINE_POINT` set to `0x7fffffff` (fzf) is
read as a number and kept within the line, `$?` is left as it was, and
`running_bound_command()` tells neosh's `fc` that no typed line is the
newest in history.

An eleventh, `src/reedline/hinter.rs` in place of reedline's `DefaultHinter`
(NSH-126): history's hint first, else what neosh's quick completer, set
with `hinter::set_suggest`, gives for the last word (brush's completion is
never asked); `NEOSH_SUGGEST` (`history`, `off`) read at each keystroke.

`highlighting.rs` (NSH-138): a gap between words that is only spaces is
`Default`, not `Comment`. `theme.rs`, `reedline/mod.rs`: no italics where
`TERM` is `screen…` or `linux` (`theme::italics`).

To move to a newer brush, copy the new crate here and make the same changes.
