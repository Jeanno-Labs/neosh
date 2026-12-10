# neosh, for whoever works on it

A bash-compatible shell with navi inside, in Rust, one binary. What it does
for its user is in `MANUAL.md` and `README.md`; what it must do is in
`spec.md`. This file is how to change it. It goes with every turn navi takes
here, so keep it under 6000 characters.

## Check your work

    cargo test                                 # everything
    cargo test --bin neosh                     # unit tests, in src/
    cargo test --test interactive <name>       # one end-to-end test
    cargo run                                  # the shell itself
    cargo run -- -c 'echo hi'                  # one command

The end-to-end tests type into neosh on a pseudo-terminal through
`tests/drive.py` (needs python3), with a stand-in navi that logs what it was
given; `DRIVE_RAW=1` shows the escape sequences. `tests/install.rs` runs
`install_test.sh`, which tries the installer on stand-in machines. CI also
installs a real build, on macOS. No test calls a model.

Compare with bash when the question is what bash does: run the same line in
`bash` and neosh, and match bash.

## Change something

1. `spec.md` first. Each behaviour has an ID (`NSH-126`). Take the next free
   number, checked on an up-to-date `main`: branches that each took the next
   one have clashed. Never reuse a number, even one whose rule is gone.
2. A test that cites the ID: a unit test beside the code, or an end-to-end
   one in `tests/` for what is only seen on a terminal.
3. The code. A comment cites an ID or says why, never what.
4. `MANUAL.md`, when a user would notice. It is compiled into the binary
   (NSH-59) so navi can answer questions about neosh.
5. `TODO.md`, when the item was listed there.

IDs with other letters (`CLI-40`, `MOD-28`) are navi's, in
https://github.com/Jeanno-Labs/navi under `navi/spec/`.

## Where things are

`src/main.rs` starts the shell and reads lines; `src/navi.rs` decides which
lines go to navi, what navi is told, and runs it.

| Area | Files in `src/` |
|---|---|
| navi on its own terminal (^Z, `fg`) | `away.rs` |
| What commands printed, kept for navi | `record.rs` |
| Setup, plugins, terminal profiles | `setup.rs`, `picker.rs`, `plugins.rs`, `profiles.rs` |
| Prompt | `prompt.rs`, `starship.rs`, `term.rs` |
| Completion and the grey hint | `complete.rs`, `suggest.rs` |
| History | `bang.rs`, `histctl.rs`, `histsize.rs`, `share.rs` |
| Builtins wrapped around brush's | `cd.rs`, `fc.rs`, `fg.rs`, `editing.rs` (`set -o vi`) |
| Errors worded as bash's | `errors.rs` |
| `...` and `ls` colours | `dots.rs`, `lscolors.rs` |

## brush

The interpreter is brush's. Fix what you can from outside it, in `src/`.
When you cannot:

- `brush-core`, `brush-parser` and `brush-builtins` come from the `neosh`
  branch of https://github.com/Jeanno/brush, one commit per fix. A fix there
  is a change to that repo, then `cargo update` of those three here.
- `vendor/brush-interactive` (line editor, highlighting, and the palettes, in
  `vendor/brush-interactive/src/theme.rs`) is a changed copy of 0.4.0. Edit it
  here, and describe the change in `vendor/brush-interactive/NEOSH.md`.

## Easy to get wrong

- neosh is people's login shell. It must start and take commands when navi,
  starship, the network or a plugin is missing, slow or broken.
- Nothing slow between a keystroke and the screen: read disk or run programs
  on a worker thread, with a time limit (NSH-126).
- It runs on macOS and Linux, a Raspberry Pi included; put what only one has
  behind `cfg` or a check at run time.
- Setup writes to `~/.neoshrc` only between its `# >>> neosh setup >>>`
  markers.
- An installed navi may be older or newer than this neosh: what passes
  between them is flags and `NAVI_*` variables, set in `src/navi.rs`.

## Release

Only when asked. Set `version` in `Cargo.toml`, run `cargo build` so
`Cargo.lock` follows, commit, then push the tag `v<version>`; CI builds and
publishes it. A tag that is not `Cargo.toml`'s version builds nothing.
