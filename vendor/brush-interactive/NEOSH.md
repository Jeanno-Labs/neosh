# brush-interactive, as neosh uses it

This is [brush-interactive](https://github.com/reubeno/brush) 0.4.0 from
crates.io (MIT, see LICENSE), with six changes. The first: `src/reedline/validator.rs`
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

A sixth, for Tab (NSH-96 to NSH-98): `src/reedline/completer.rs` takes
hooks, `set_aids`: candidates with descriptions (carapace's) tried first,
and zsh's matchers when nothing starts with the word, retried on the
word's folder or dashes with the matched characters marked. A lower-case
word completes files in any case (`nocaseglob` while completing), and
functions brush's `compgen -c` gives that do not start with the word are
dropped. `src/completion.rs` keeps a word written from `~/` so (brush
writes the home folder out). `src/reedline/input_backend.rs` draws the
menu's descriptions dim.

To move to a newer brush, copy the new crate here and make the same changes.
