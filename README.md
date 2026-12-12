# neosh

**A bash shell with an agent living inside it.** navi sees your terminal as
you do: what you ran, where, how it ended and what it printed. Start a line
with `?` to hand it any task. It can read and edit files, run commands and
search the web, and it asks before it changes anything.

```
~/proj $ ?set up a venv and install what app.py needs
│ · read app.py
│ · run python3 -m venv .venv && .venv/bin/pip install requests
│ Done: **requests** is installed in `.venv`. Activate it with:

    source .venv/bin/activate

~/proj $ source .venv/bin/activate      ← typed for you; Enter runs it
```

It picks up where you are. After a command fails, `?` alone asks why. To
point it at a command's output, ask about it (`?what was the exact error`)
or pipe it in (`npm test |?`).

Every other line is plain bash, run by [brush](https://github.com/reubeno/brush),
so your commands and scripts keep working and Enter never does anything bash
would not.

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/jeanno-labs/neosh/main/install.sh | sh
```

It checks your system first and lists what it found and how it will install
what is missing, then installs, a line a step, and ends with a summary and
what to type next. It puts `neosh` in `~/.local/bin`: the prebuilt one from
the latest [release](https://github.com/jeanno-labs/neosh/releases) for macOS
(arm64 or Intel) or Linux (x86_64 or arm64, glibc 2.35 or newer), its sha256
checked. With no release for your machine, or with `-s -- --source`, it
builds neosh from source, which needs [Rust](https://rustup.rs) and git. From
a checkout, `./install.sh` builds the code you have.

What is missing of [navi](https://github.com/Jeanno-Labs/navi#navi-in-the-terminal)
(one file, no Node needed), starship, fzf, carapace and bash-completion is
installed too: with Homebrew when there is one, else into `~/.local/bin`
without sudo, so a Raspberry Pi works as a Mac does
(`NEOSH_INSTALL_NAVI=no` and `NEOSH_INSTALL_EXTRAS=no` leave them out).
`neosh --update` updates neosh and navi to their newest releases; `uninstall.sh` (same URL) removes neosh,
changing your login shell back first. At the end it asks whether neosh
should be your login shell (no unless you say yes).

The first start offers setup (`neosh --setup` any time): how the prompt
looks (neosh's own by default, your starship config, or a starship preset;
starship draws them and is installed if missing), its colours
(nine palettes, and the same colours for Terminal, iTerm2 or Ghostty, asked),
the model navi answers with (installing navi if it is missing), your login
shell, then suggested plugins (z and fzf, added with one yes). It writes
only between the `# >>> neosh setup >>>` markers in `~/.neoshrc`.

## Asking navi

- `?<anything>` is a task or a question: `?find the big files here`,
  `?rename these photos by date`, `?why did that fail`.
- `?` alone starts **navi mode**: every line goes to navi, no `?` needed,
  until Esc (or `exit`) takes you back to the shell. Right after a failure,
  it first asks why.
- `cmd |?question` hands navi the output too: `npm test |?why does this fail`.
- If the answer ends with a command, it is typed at your next prompt: Enter
  runs it, ^C clears it.
- Forgot the `?` and got `command not found`? The next prompt offers your
  sentence to navi.
- The answer is drawn in a dim `│` gutter, with code blocks outside it so
  they copy clean. navi asks before it changes anything.
- navi never holds you up: ^Z while it works sends it to the background and
  gives you the prompt. It notifies you when it's done or needs a yes or
  no, and `?` alone brings it back with its answer.
- One conversation per shell; `?/resume` picks up one an earlier shell had.
  `NEOSH_ASK=sentences` also sends lines that
  start with no known command; `NEOSH_ASK=off` sends nothing.

## What gets recorded

neosh keeps each command's output in a file, so navi can read it when a
question needs it, without you pasting it. navi is told where the files are,
not what they hold.

- Your terminal works as always (colours, ^C, ^Z, vim, less).
- Files are readable by you only and are deleted when the terminal closes.
  Obvious secrets (tokens, `password=…`, private keys) are blanked.
- Full-screen programs aren't kept, and a long output keeps its first 1,000
  and last 10,000 lines.
- To leave a line out, type a space first. `NEOSH_RECORD=off` pauses
  recording; set it before neosh starts to turn the recorder off.

## Shell

- bash's language and builtins: job control, history expansion (`!!`,
  `^old^new`), `set -o vi` (^E edits the line in `$EDITOR`), `CDPATH`, `shopt -s cdspell`; autocd on, so `..`
  and `...` (`../..`) go up as in zsh; every `cd` is remembered, so `cd -2`
  (or `cd -` and Tab) goes back to where you were.
- Tab completes as zsh does: commands' arguments with descriptions
  (carapace, bash-completion), any case, and inside names (`cd dl` finds
  `Downloads`).
- The prompt, drawn by starship, which neosh runs itself: two lines of pills,
  the directory and git branch on the left; a failed status, slow-command
  time, user@host and the time on the right; `❯` below. A line run keeps
  only `❯` and the command. Nine palettes (ocean the default,
  `NEOSH_THEME=dusk` for another, `ansi` for the terminal's own); your own
  starship config with `NEOSH_STARSHIP=yours`, or set `PS1` in `~/.neoshrc`.
  Without starship, a line of text (`neosh --setup` installs it).
- Plugins named in `~/.neoshrc`: `plugins=(z fzf ~/my/plugin owner/repo)`, where `z`
  is rupa/z, installed from GitHub, and `fzf` is fzf's ^R, ^T and Alt-C (installed
  when missing).
- `precmd`/`preexec` hooks, `PROMPT_COMMAND`, `trap DEBUG` and `bind -x`
  work, so zoxide, fzf and direnv use their bash setup.
- History lives in `~/.neosh_history`, each line written as it runs, as in
  zsh setups (10000 lines, no repeats; `NEOSH_SHARE_HISTORY=1` shares it
  between open windows); `HISTCONTROL`, `HISTIGNORE` and `HISTSIZE` work
  as in bash.
- `neosh -c`, scripts and stdin work as in bash. `-l` also reads `~/.profile`.

All the details are in [spec.md](spec.md).

## Development

```bash
cargo test
```

This includes end-to-end tests that drive neosh on a pseudo-terminal
(`tests/drive.py`, which needs python3) with a stand-in navi.

### brush

neosh builds against its fork of brush, [Jeanno/brush](https://github.com/Jeanno/brush),
branch `neosh`: brush-core 0.5.0 and its parser and builtins with the fixes
neosh needs, one commit each (`[patch.crates-io]` in `Cargo.toml`). To move to
a newer brush, rebase that branch onto the new release tag, then update the
three brush entries.
A fix that neosh can make from outside brush stays in neosh.

### Releases

Every merge to `main` that changes neosh releases it: the newest `v*` tag
with its last number one higher (`scripts/next-version.sh`), built into
`neosh --version`. For a new major or minor, set `version` in `Cargo.toml`
(and run `cargo build` so `Cargo.lock` follows): the next release takes
it. A tag pushed by hand releases that version:

```bash
git tag v0.5.0 && git push origin v0.5.0
```

`.github/workflows/release.yml` builds neosh for macOS (arm64, x86_64) and
Linux (x86_64, arm64), and makes a GitHub Release of
`neosh-<target>.tar.gz` and its `.sha256`, which `install.sh` downloads.
