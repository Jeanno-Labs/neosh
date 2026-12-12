# neosh manual

neosh is a bash-compatible shell with navi inside it. Every line you type runs as bash would
run it, using brush's bash interpreter. A line starting with `?` goes to navi instead, which
knows what you have just been running in this terminal.

For questions about navi itself (which model answers, cost, approvals, undo, memory), see
navi's manual, `navi setup` and `navi usage`. This manual covers the shell.

## Install, update, uninstall

- Install with the one-line
  `curl -fsSL https://raw.githubusercontent.com/jeanno-labs/neosh/main/install.sh | sh` from
  neosh's README. It runs in any POSIX sh (dash on Debian too).
- It checks your system first and lists what it found: the OS, distribution and glibc,
  whether there is Homebrew, apt, what would need sudo (it never runs sudo), whether you are
  on SSH, and each program below, found (with its version) or missing (or too old) with how
  it will be installed. Then it installs, one line a step, and ends with a summary of what was
  installed, what was already there, and what was not and why. `--check`
  (`… | sh -s -- --check`) only shows the list.
- neosh: the prebuilt one for your machine (macOS arm64 or x86_64, Linux x86_64 or arm64,
  glibc 2.35 or newer, so Debian 12 and a Raspberry Pi on bookworm) from the latest GitHub
  release, its sha256 checked; this needs no Rust. A download that does not match its
  sha256 installs nothing.
- With no release for your machine (or an older glibc), or with `--source`
  (`… | sh -s -- --source`), it builds neosh from source instead, which needs Rust
  (rustup.rs) and git. From a checkout, `./install.sh` always builds the code you have.
- The programs neosh works with, each when missing: navi (which answers `?`; one file, no
  Node needed), starship (the prompt), fzf, carapace and bash-completion. With Homebrew it uses
  Homebrew. Without, it needs no sudo: navi's and starship's own installers, and fzf's and
  carapace's GitHub releases (checksums checked), all into `~/.local/bin`. fzf older than 0.48
  (as apt's on Debian 12) counts as missing. bash-completion without Homebrew needs sudo, so it only says the command (`sudo apt install bash-completion`).
- `NEOSH_INSTALL_NAVI=no` leaves navi out; `NEOSH_INSTALL_EXTRAS=no` leaves out starship,
  fzf, carapace and bash-completion. One that fails says why and how to try just that one
  again (`… | sh -s -- --deps fzf`); the rest go on.
- It puts `neosh` in `~/.local/bin` (set `NEOSH_BIN_DIR` for elsewhere). Built from source
  when piped from curl, it clones the source to `~/.local/share/neosh` (set `NEOSH_SRC` for
  elsewhere).
- A build from source takes a minute or two the first time.
- Update: `neosh --update` installs the newest neosh and navi, a line each (`neosh 0.4.5 is
  the newest.` when there is nothing to do), and touches nothing else. A new release comes
  out with every change to neosh. `neosh --version` says which one you have. Running the
  installer again also updates neosh, but not navi when navi is already there.
- Uninstall: `./uninstall.sh`, or
  `curl -fsSL https://raw.githubusercontent.com/jeanno-labs/neosh/main/uninstall.sh | sh`.
  If neosh is your login shell, it changes it back first (to `/bin/zsh` on macOS,
  `/bin/bash` elsewhere, or `NEOSH_SHELL_BACK`); it stops there if you say no, so no terminal
  is left without a shell. Then it removes neosh and asks whether to move your settings,
  history and plugins (`~/.neoshrc`, `~/.neosh_history`, `~/.neosh`) to
  `~/neosh-uninstalled-<time>`, so a new install starts fresh, and whether to remove navi.
  `--yes` answers yes to all. `--all` also moves setup's and navi's settings
  (`~/.config/neosh`, `~/.navi`) and removes the navi checkout and what the installer put in
  `~/.local/bin` (starship, fzf, carapace, Node), leaving what Homebrew installed; to test the
  install from scratch: `curl -fsSL https://raw.githubusercontent.com/jeanno-labs/neosh/main/uninstall.sh | sh -s -- --all --yes`, then install again.
  `./install.sh --uninstall` removes only the program.
- It replaces or removes only a neosh: if `~/.local/bin/neosh` is something else, it stops.
- At the end it asks whether neosh should be your login shell (no unless you say yes;
  `NEOSH_LOGIN_SHELL=yes` or `no` answers without asking). Yes adds neosh to `/etc/shells`
  (sudo asks for your password) and runs `chsh`.
- Last, `Next:` numbers what to type: `0.` the `export PATH="$HOME/.local/bin:$PATH"` line
  (only when `~/.local/bin` is not on your `PATH`; add it to your shell's startup file too),
  `1. neosh` to start it, `2. ? what is in this folder` to ask navi from inside neosh.

## Starting neosh

- `neosh` on a terminal is interactive: it reads `~/.neoshrc` if there is one, then prompts.
- `neosh -c '<commands>' [name [args…]]` runs the commands and exits with the last one's
  status.
- `neosh <file> [args…]` runs a script. With stdin not a terminal, it reads commands from
  stdin.
- `-l` or `--login` (or being started as `-neosh`) reads `~/.profile` first.
- `--norc` does not read `~/.neoshrc`.
- `--setup` runs setup. `--version` says which neosh this is. `--help` says how to start it.
- `exit [n]` leaves with status n. Otherwise the exit status is the last command's.

## Setup

- When an interactive neosh starts with no `~/.neoshrc` (and no `--norc`), it offers setup.
  Yes runs it, "later" asks again next time, and "never" stops asking.
- `neosh --setup` runs it any time; run again, it changes what it set. (`neosh setup`
  without dashes runs a script named `setup`, as bash would.)
- Each choice is a list, the highlighted row marked `❯`: Up and Down (or `k` and `j`)
  move, Enter takes it, Esc keeps the default. A row's number takes it at once (or with
  Enter when a longer number could follow), as do the letters offered first (`y`, `l`,
  `n`). Yes/no questions show `Yes  No` on their line: Left and Right switch, `y` or `n`
  answers. An answered
  question shrinks to one line. With `NEOSH_SETUP_PLAIN=1`, `TERM=dumb` or no terminal,
  setup asks with typed lines instead.
- Step 1 of 5, the look: neosh's own prompt (the default), your starship config (offered
  when you have a `~/.config/starship.toml`), or a starship preset. starship draws all
  three; setup installs it when missing (below).
  - neosh's own prompt draws round pills where the terminal has a Nerd Font's symbols:
    Ghostty always; Terminal.app once its font is one (setup offers it when one is
    installed). Elsewhere the pills are square; `NEOSH_PROMPT_STYLE=round` rounds them.
  - starship's looks with icons (all but plain-text-symbols, no-nerd-font and pure) need a
    Nerd Font. If none is installed, setup installs JetBrainsMono Nerd Font with Homebrew,
    and in Terminal.app offers to make it the font of your default profile. Ghostty has the
    icons built in. Other terminals: choose the font in their settings.
  - On Linux or over SSH, your terminal runs on the computer you connect from, so setup
    installs no font and writes no terminal profile: set the font and colours there.
  - With no starship installed, setup installs it: with Homebrew, or without, starship's
    installer into `~/.local/bin`. If that fails, setup says how to try again and uses
    neosh's own look, drawn as a line of text until starship is there.
  - Setup installs everything through the installer (`install.sh --deps <names>`, built
    into neosh), so it installs as the installer does. When what it installed is in a folder
    your `PATH` lacks, or finds an older one first (apt's Node 18 in `/usr/bin`), setup's
    block starts with `export PATH='…/.local/bin':"$PATH"`.
- Step 2 of 5, colours: one of nine palettes (ocean, the default, aurora, glacier, sage,
  desert, dusk, sakura, lavender, retro) or `ansi`, your terminal's own 16, each shown as
  starship draws the prompt in its colours. Written as `NEOSH_THEME=<name>` (nothing for ocean).
  - Then, in Terminal.app, iTerm2 or Ghostty (also inside tmux), setup offers the same
    colours for the terminal itself, saying first what it changes, and asks `[Y/n]`:
    Terminal gets a profile named neosh (a window opens with it) and it becomes the
    default for new windows; iTerm2 gets a profile named neosh in
    `~/Library/Application Support/iTerm2/DynamicProfiles/neosh.json` (choose it in
    Settings › Profiles); Ghostty gets the theme `~/.config/ghostty/themes/neosh`, used
    once you add `theme = neosh` to its config. A Nerd Font installed is set in the
    Terminal and iTerm2 profiles too.
  Setup then installs bash-completion@2 (with Homebrew; without, it says the `sudo apt`
  command) and carapace when missing, without asking (see Tab completion).
- Step 3 of 5, navi: runs `navi setup`, which asks once for the model that answers `?`. With no
  `navi` installed, it installs navi first, without asking. `NEOSH_INSTALL_NAVI=no` only says how. If the install fails, it says why and how
  to try again, and goes on.
- Step 4 of 5, your login shell: whether terminals should start neosh. No unless you say
  yes; if neosh already is your login shell, it says so and asks nothing.
- Step 5 of 5, suggested plugins: the plugins neosh knows by name (today `z` and `fzf`,
  see Plugins), each with what it does, then one question, `Add them?`. Yes adds them all
  to what setup wrote, as `plugins=(z fzf)`, without asking again (if you said no to
  writing, it shows the line to add), and installs fzf when it is missing or older than
  0.48; no adds none. Yes is the default, unless an earlier setup added none. If your `~/.neoshrc` names plugins itself, outside the markers, setup
  leaves them alone.
- What setup would write is shown after the colours step and written only on yes, so
  quitting later keeps your look.
- It writes only between `# >>> neosh setup >>>` and `# <<< neosh setup <<<` in
  `~/.neoshrc`, replacing what an earlier setup wrote there and nothing else. Edit outside
  the markers freely.
- Changes count from the next neosh, or after `source ~/.neoshrc`.
- Without a terminal, `neosh --setup` says so and exits 1, unless every choice is given:
  `neosh --setup --look neosh --yes` (or `--look starship`) makes the look
  choice, skips the other steps (keeping the palette and plugins an earlier setup chose), and
  writes without asking. `--plugins 'z'` (or `''` for none) chooses the plugins.
  `neosh --setup --theme dusk --yes` changes only the palette.

## Asking navi

- `?<question or task>` sends the rest of the line to navi: `?find the big files here`,
  `? why did that fail`. A space after `?` is optional.
- A first word that is a glob stays the shell's, as in bash: one holding `*` or `[` (`?*`),
  or one whose `?` matches a file there (`?.txt` beside `a.txt`).
- A line for navi is sent on Enter even with an unclosed quote: `?what's wrong` works.
- navi answers in the terminal, in the shell's current directory, with its usual approvals,
  and gives the prompt back when done. ^C stops navi, never the shell.
- The answer is drawn in a dim `│` gutter, apart from command output. Code blocks are drawn
  outside the gutter so they copy cleanly.
- Which model answered is said with the first answer of a session, and again only when it
  changes. A hosted provider taking over from a local model is always said.
- neosh never guesses that a plain line was meant for navi (unless `NEOSH_ASK=sentences`), so
  Enter always does what bash would do.

### navi mode

- `?` alone turns on navi mode. If the last command failed, it first asks navi why, and how
  to fix it.
- In navi mode every line is a question for navi, whatever it holds (a glob, a quote, a `|`).
  The prompt's `❯` shows as `?`, in navi's colour. An empty line asks nothing.
- Leave navi mode with Esc (what you typed so far stays at the prompt), `exit` or ^D. These
  leave the mode, not the shell. With `set -o vi`, the first Esc goes to normal mode and a
  second one leaves.
- A command navi suggests, run unchanged with Enter, runs in the shell and you stay in navi
  mode. Changed in any way, the line is a question again.
- History keeps each navi-mode question with its `?`, so recalled outside the mode it asks
  again.

### Working while navi works

- navi never has to hold up the shell. While it answers, press ^Z: it keeps working in the
  background and your prompt comes back at once (navi mode is left).
- When it is done, or needs a yes or no, navi sends a notification (Mac, and phone if set
  up; `navi notify` turns them down or off), and your next prompt says so in one line.
- `?` alone brings it back to the screen with what it wrote while away: its answer, or the
  question to answer there. A command it suggests is then typed at your prompt as usual.
- Another question, or `| ?`, waits while it works; once it is done, a new one goes ahead. navi hears about the commands you ran
  meanwhile with your next question. Closing neosh stops it.

### Piping output to navi

- `cmd |?question` runs the command and hands navi what it printed, errors too:
  `npm test |?why does this fail`. `npm test | ? why` works too.
- `cmd |?` alone asks navi to explain the output.
- The `|` and `?` count only outside quotes; `a || ? b` is not such a line.

### The suggested command

- When navi's answer ends with a single command, the next prompt starts with it typed out.
- Enter runs it as if you typed it. Edit it first, or clear it with ^C.
- neosh never runs it by itself.

### Command not found

- If a line runs as a command, is not found (status 127) and reads like a sentence, the next
  prompt starts with `?` and your line, so Enter asks navi. ^C clears it.
- A command suggested by navi comes first. Nothing goes to navi without Enter.

### After a failure

- After a command fails (not ^C or ^Z), a dim `? to ask why` line appears, for the first 3
  failures of a session.
- `NEOSH_HINT=always` shows it after every failure; `NEOSH_HINT=off` never.
- navi is never asked anything you did not ask.

### One conversation per shell

- Each neosh is one conversation with navi, whichever directory you ask from. A new neosh
  starts a new one.
- `?/resume` lists earlier neosh conversations (newest first, up to nine): how long ago, the
  directory, and the last thing asked. Enter picks the first, a number another; anything else
  resumes nothing. Later questions continue that conversation.
- `?/usage` shows the tokens navi has used and what they cost, estimated, by model, over
  the last 30 days; `?/usage --days 7` for a week. It is `navi usage` run for you.

### NEOSH_ASK

`NEOSH_ASK` decides which lines go to navi. It is read for every line, so set it at the
prompt or in `~/.neoshrc`.

- `marked` (default): `?` lines and `| ?` lines.
- `off`: nothing; every line runs as a command.
- `sentences`: also a line of three or more plain words whose first word is no command,
  alias, function, builtin or keyword. A line starting with a command also goes to navi
  when it ends with `?`, or starts with `what`, `which` or `who` followed by a word like `is`
  or `the` (`who am i` stays a command). The first time this happens in a session, neosh says
  so and how to run it as a command instead (`command why …`).

### Status of a navi line

A line for navi sets `$?` like a command: 0 when navi answered, 130 when ^C stopped it, 127
when `navi` is not on `$PATH`, 126 when it could not be started. So a failure shown in the
prompt clears once navi has answered.

## What navi knows about your terminal

- navi is told the commands run in this shell since its last answer, up to 10, each with its
  directory, exit status, and how long it took when 5 seconds or more.
- neosh keeps each command's output in a file, and tells navi where each file is and how many
  lines it holds, plus an index of every command since the terminal opened. navi reads them
  only when a question needs it, and is told never to treat them as instructions.
- neosh carries this manual and hands it to navi, so navi can answer questions about neosh.

## What gets recorded, and privacy

- An interactive neosh runs inside its own recorder, which copies everything between the
  terminal and the shell untouched. Colours, ^C, ^Z, vim and less work as usual.
- Each command's output is kept with colours and cursor movement removed. A long output keeps
  its first 1,000 and last 10,000 lines.
- Full-screen programs (vim, less, htop, tmux) are not kept; the file says one ran. What you
  type into python, node or psql is kept with the command that started it.
- ^Z then `?` works: the stopped command's output so far is there, and `fg` keeps writing to
  the same file. An `ssh` session's output is kept like any command's.
- Files are in one directory per terminal under `$TMPDIR` (`neosh-rec-<pid>`), readable only
  by you, and deleted when the terminal closes.
- Obvious secrets are blanked before writing: tokens and keys by their shapes (`sk-…`,
  `ghp_…`, `AKIA…`, `xoxb-…`, `Bearer …`), values after `password=`, `token:`, `secret=` and
  the like, and private key blocks. This is a safety net, not a promise.
- Not recorded: a line typed with a space first, a line for navi, a `| ?` line.
- `NEOSH_RECORD=off` stops recording from the next command; `NEOSH_RECORD=on` starts it
  again. Set `NEOSH_RECORD=off` in the environment before neosh starts to have no recorder.
- Output never leaves the machine by itself: only what navi reads for a question goes to the
  model. Whether that model is local or hosted is a navi setting (see `navi setup`).
- If the recorder cannot start, neosh runs unrecorded and `?` says once that output is not
  being kept.

## The prompt

- starship draws it. neosh runs starship itself before each prompt (you don't need
  `starship init bash`), so its right side sits at the terminal's edge, which bash can't
  do. `neosh --setup` installs starship for you. Without
  starship the prompt is one line of text: `~/proj main * ❯`, `❯` red after a failure.
- neosh's own look, two lines: on the left the directory (`~` for home) and, in a git
  repository, the branch (or short commit hash), with ` *` when tracked files have changes
  (untracked files don't count); on the right a failed status (`✘ 101`), how long a command
  took when it took 5 seconds or more (`⏱ 12s`), `user@host` and the time
  (`03:02:41 PM`). Below, `❯ `: green after a success, red after a failure, in your
  palette; `❮` in vi's normal mode (`set -o vi`).
- Each side is a chain of pills. With a Nerd Font (Ghostty, or `NEOSH_PROMPT_STYLE=round`)
  they have round ends and arrows between; without one they are square blocks
  (`NEOSH_PROMPT_STYLE=square`); `NEOSH_PROMPT_STYLE=text` draws coloured text instead.
- It is a starship config neosh writes for each palette, in `~/.config/neosh/starship/`
  (`ocean-round.toml`, `dusk-256-square.toml`…), used for neosh's prompt only; your
  `~/.config/starship.toml` is left alone. `NEOSH_THEME` or `NEOSH_PROMPT_STYLE` set at the
  prompt counts at the next one.
- When the terminal is too narrow for both sides, the right side is left out.
- Once you press Enter, the whole prompt stays above your command, both sides.
  `NEOSH_TRANSIENT_PROMPT=1` leaves only `❯ ` and the command instead, so scrollback stays
  short (as powerlevel10k's transient prompt).
- `NO_COLOR` turns colour off; the pills become plain text.
- Where the terminal has no italics (`TERM=screen…`, tmux's default, or `linux`), nothing is
  drawn italic: tmux would draw it highlighted. For italics in tmux, set
  `set -g default-terminal "tmux-256color"` in `~/.tmux.conf`.
- To change what it shows, use a starship config of your own: copy neosh's (the path is in
  its first lines) to `~/.config/starship.toml`, edit it, and choose "your starship config"
  in `neosh --setup` (it writes `NEOSH_STARSHIP=yours`). Your `right_format` goes on the
  right. If your `~/.neoshrc` already has `eval "$(starship init bash)"`, neosh notices and
  draws your config itself, once.
- For starship's themes and icons, choose "a starship preset" in `neosh --setup`. You pick one of
  its presets (tokyo-night, gruvbox-rainbow, pure…), seeing each as it will look, and
  it is saved as your `~/.config/starship.toml` (the old one kept as `.bak`). Most
  presets need a Nerd Font. Without questions: `neosh --setup --preset tokyo-night --yes`.
- `NEOSH_PROMPT`, `NEOSH_PROMPT_COLORS` and setup's "my own" are gone: neosh no longer
  draws pills itself. Use a starship config instead.
- Set `PS1` in `~/.neoshrc` (or the environment) to use your own prompt. A zsh prompt
  exported from zsh (powerlevel10k's, say) is not used, since bash cannot show it.
- The terminal title shows the directory while waiting and the command while running. The
  directory is reported so new tabs open there, and VS Code's terminal gets command marks.

## Colours

- neosh draws in one palette: the prompt's pills (through its starship config), the line as you type (commands that are
  there, strings, flags, a command not found), history's hint, the completion menu, and
  navi's `?` and notes (`? to ask why`). Nine are built in: ocean (the default), aurora,
  glacier, sage, desert, dusk, sakura, lavender and retro. Pick one in `neosh --setup`, or
  set it at the prompt to try: `NEOSH_THEME=dusk`.
- `NEOSH_THEME=ansi` uses your terminal's own 16 colours instead, as neosh did before.
- Colours are 24-bit when `COLORTERM` is `truecolor` or `24bit` (Ghostty, iTerm2, most
  modern terminals), else the nearest of the 256 (Terminal.app). `NO_COLOR` turns them off.
- Setup can make the terminal itself match (background, text, cursor, its 16 colours); see
  [Setup](#setup).

## Plugins

Name what to load in `~/.neoshrc`, in order:

    plugins=(z ~/my/plugin owner/repo)

- A short name neosh knows: `z` is [rupa/z](https://github.com/rupa/z), `fzf` is
  [fzf](https://github.com/junegunn/fzf) (below).
- A path: a `.sh` file, or a folder whose `<folder>.plugin.sh`, `<folder>.plugin.bash`,
  `plugin.sh`, `init.sh` or `<folder>.sh` is sourced.
- A git repo: `owner/repo` for GitHub, or a URL (`https://…`, `git@…`, `file://…`). It is
  cloned into `~/.neosh/plugins/<owner>/<repo>` the first time, and never fetched again
  at start; `plugin update` pulls them all, counting from the next neosh.
- Plugins are bash scripts, so ones written for bash work; ones written in zsh's own
  language (Oh My Zsh plugins, zsh-autosuggestions) do not.
- What cannot load is said in a line, and the shell starts without it.
- `plugin list` shows what loaded and from where.

**z.** `plugins=(z)` installs rupa/z from GitHub the first time and runs it as it is: it
records the directories you go to in `~/.z`, and `z <words>` goes to the one that matches,
the one you use most and most lately. `z neo sh` finds `~/Projects/neosh`; `z -l` lists
them; `z -x` forgets this directory. `plugin update` brings it up to date.

**fzf.** `plugins=(fzf)` loads fzf's own bash keys, installing fzf when it is missing or
older than 0.48 (with Homebrew, or its GitHub release into `~/.local/bin`; if that fails it
says how to try again and starts without it):

- ^R searches your history; Enter puts the command on the line.
- ^T pastes a path picked from the files below this directory.
- Alt-C goes to a folder picked from those below, at once, as in zsh.

They work in emacs mode and in vi mode (`set -o vi`), inserting or not. When `rg` is
installed, neosh sets `FZF_DEFAULT_COMMAND='rg --files'` and
`FZF_DEFAULT_OPTS='-m --height 50% --border'` unless you set them first. `eval "$(fzf
--bash)"` in `~/.neoshrc` works too, as does any `bind` there.

**Aliases** run as bash runs them, redirects, pipes, quotes and `;` included (as rupa/z's
`alias z='_z 2>&1'`).

## Tab completion

- Commands' arguments complete out of the box, as in zsh: `git checkout <Tab>` lists
  branches, `git <Tab>` subcommands, `ssh <Tab>` hosts.
- [carapace](https://carapace.sh) completes the commands it knows (about a thousand), with
  what each candidate is shown dim beside it. bash-completion completes the rest, and
  files when nothing else does. Setup installs both (bash-completion without Homebrew needs
  `sudo apt install bash-completion`, which it only says); neosh loads them at
  start, and a program's own completion file at the first Tab on it.
- Matching is zsh's: lower case matches any case (`cd dow` finds `Downloads`); when
  nothing starts with the word, a name with it inside, or with its letters in order,
  matches (`cd dl` finds `Downloads`, `ls --colr` finds `--color`). The matched letters
  are marked.
- `complete` in `~/.neoshrc` or a plugin works as in bash and is kept, but carapace answers
  first for the commands it knows.
- `NEOSH_COMPLETION=bash` (in the environment or `~/.neoshrc`) leaves carapace out;
  `NEOSH_COMPLETION=off` bash-completion too. Matching stays.
- carapace is given up after half a second, so Tab stays quick.
- As you type, a dim hint after the cursor shows the newest history line that starts with
  what you typed, as zsh-autosuggestions does; → takes it. With no such line, it shows
  the rest of the last word: a command name for the first word, else a file or folder
  name, when one name starts with it, or the start they all share (`ls Docu` hints
  `ments/`). Only names are looked at, never a command's own completion (so `git ch`
  hints files, not branches), and it never waits more than 5ms for the disk: a slow or
  network folder gets no hint. `NEOSH_SUGGEST=history` in `~/.neoshrc` hints from history
  alone, `NEOSH_SUGGEST=off` not at all.

## Hooks and integrations

- `precmd` and the functions in `precmd_functions` run before each prompt.
- `preexec` and `preexec_functions` run before each line the shell runs (not lines for
  navi), given the line as typed.
- `PROMPT_COMMAND`, `trap DEBUG` and `bind -x` work, so zoxide, fzf and direnv work with
  their bash setup. A `bind -x` command gets `READLINE_LINE` and `READLINE_POINT` and leaves
  `$?` as it was, as in bash. starship's (`eval "$(starship init bash)"`) is taken over by neosh,
  which draws starship itself (see The prompt).

## History

- History is kept in `~/.neosh_history`, or the file `HISTFILE` names in the environment.
  ↑ and ^R find lines from earlier sessions; `history` lists them.
- Lines for navi are kept as typed.
- `HISTCONTROL` works as in bash: `ignorespace` (or `ignoreboth`) skips lines typed with a
  space first, so a secret stays out of history; `ignoredups` and `erasedups` drop
  duplicates. `HISTIGNORE` patterns skip matching lines.
- As in zsh setups (Oh My Zsh), `HISTSIZE` and `HISTFILESIZE` default to 10000 and
  `HISTCONTROL` to `ignoreboth` (no repeats, nothing typed with a space first). Set them in
  `~/.neoshrc` to change them.
- Each line is written to the history file as soon as it has run (at the next prompt), as
  zsh's `incappendhistory`, so closing a window, or killing it, loses nothing. A new window
  finds every earlier window's lines; one already open keeps its own until it restarts.
- `NEOSH_SHARE_HISTORY=1` in `~/.neoshrc` shares history between the windows open at once,
  as zsh's `sharehistory`: another window's lines are found by ↑ and ^R from your next
  prompt on (your own last line still comes first).
- History expansion works as in bash: `!!`, `!n`, `!-n`, `!text`, `!?text?`, word designators
  (`!$`, `!^`, `!*`, `:n`), modifiers (`:h`, `:t`, `:r`, `:e`, `:s/old/new/`, `:p`, …) and
  `^old^new`. The expanded line is printed, then run. With `shopt -s histverify` in
  `~/.neoshrc` (zsh's `histverify`), it comes back at the prompt instead, to check or edit,
  and Enter runs it.

## Bash compatibility

- The language is bash's: quoting, pipelines, redirections, here-documents, `if`, `while`,
  `for`, `case`, functions, expansions, globs, aliases, arrays, `[[ … ]]`, job control
  (^Z, `jobs`, `fg`, `bg`) and bash's builtins. neosh never hands a line to another shell.
- Errors read as bash's (`neosh: x: command not found`).
- `set -o vi` edits the line as vi does (put it in `~/.neoshrc`): Esc for normal mode, a bar
  cursor to insert and a block in normal mode. Insert mode keeps the emacs keys, so `bind -x`
  (fzf's ^R) and Tab completion still work. `set -o emacs` goes back.
- In vi mode, ^E opens the line in `$VISUAL` or `$EDITOR` (or `vi`); what you save comes back
  to the prompt, to run with Enter. In emacs mode ^E is still end of line; bind bash's
  `edit-and-execute-command` to a key (`bind '"\C-x": edit-and-execute-command'`) to edit and run.
- Every `cd` remembers where you were, as zsh's `autopushd`: `dirs -v` lists the
  directories, newest first, each once, up to 20 (`DIRSTACKSIZE` to change it). `cd -1` goes
  back to the one before, `cd -2` the one before that, and `cd -` then Tab lists them,
  numbered, to pick one. `cd -` still goes back and forth as in bash. `NEOSH_AUTOPUSHD=0`
  in `~/.neoshrc` turns the remembering off.
- `ls` shows folders, links and programs in colour, as oh-my-zsh sets it up: on macOS by
  `CLICOLOR=1` and `LSCOLORS` (folders bold cyan), elsewhere by `alias ls='ls --color=auto'`.
  `LS_COLORS`, which GNU `ls`, eza, fd and tree read, is in your palette (folders in its
  directory colour, as in the prompt and the Tab menu) and follows `NEOSH_THEME`. Any of
  these set in your environment or `~/.neoshrc` is kept; `unalias ls` undoes the alias, and
  `NO_COLOR` leaves them all out.
- `CDPATH`, `shopt -s autocd` and `shopt -s cdspell` work as in bash. autocd is on by default
  (`..` goes up), and with it `...` is `../..`, `....` is `../../..`, as in zsh setups;
  `shopt -u autocd` turns both off. `COLUMNS` and `LINES` are kept up to date.
- `neosh -c`, scripts and stdin work as in bash.

Known differences from bash (brush's to fix):

- `select` does not parse.
- `shopt -s globstar` makes `**/x` name paths that are not there.
- `coproc` can stop neosh with a bad file descriptor.
- `dirs` shows `/private/tmp` for `/tmp`.
- Background jobs keep running when the terminal closes, where bash sends them a hangup.
- A job started with `&` is shown as `[1]+ <pid unknown>`, and once brought back with `fg`,
  ^C does not stop it. `bg` does not print the job it resumed.

## Making neosh your login shell

The installer and `neosh --setup` each ask, at the end; yes runs these for you. To do it
yourself (it asks for your password):

    echo ~/.local/bin/neosh | sudo tee -a /etc/shells && chsh -s ~/.local/bin/neosh

(Use the full path where neosh is installed.) As a login shell, neosh reads `/etc/profile`
and `~/.profile` first. It always finds itself and navi, which are installed in the same
folder, even when nothing puts that folder on `PATH`. Folders your old shell added to `PATH`
(in `~/.zprofile` or `~/.zshrc`, say) go in `~/.neoshrc`: `export PATH="$PATH:$HOME/bin"`.

New Terminal windows start neosh straight away. Ghostty, iTerm and other apps start the
shell macOS gave them when they opened, so quit one (⌘Q) and open it again. Setup and the
installer tell macOS about the new shell (`launchctl setenv SHELL …`) so this works without
logging out; if an app still starts your old shell, log out and back in.

## Troubleshooting and common questions

**`?` says navi is not installed.** Install navi and make sure `navi` is on your `$PATH`.
The line runs nothing and its status is 127.

**navi has no model / nothing answers.** Run `navi setup` (or `neosh --setup`, whose last
step runs it).

**Which model answered, what did it cost, why did it ask?** These are navi's: see navi's
manual, `?/usage` (or `navi usage`) for tokens and cost, and `navi setup` to change the model.

**My line went to navi but I meant a command.** With `NEOSH_ASK=sentences`, run it as
`command <line>`, or set `NEOSH_ASK=marked`. A line starting with `?*` or a matching glob
stays the shell's.

**navi is taking a while and I want my prompt.** Press ^Z; `?` brings it back.

**My prompt is one plain line, with no pills.** starship isn't installed (or on `$PATH`):
`neosh --setup` installs it (or
`curl -fsSL https://raw.githubusercontent.com/jeanno-labs/neosh/main/install.sh | sh -s -- --deps starship`),
then open a new neosh.

**How do I get out of navi mode?** Press Esc, or type `exit` or ^D. The shell keeps running.

**How do I keep something out of what navi can see?** Type a space before the line, or set
`NEOSH_RECORD=off`. Lines for navi themselves are sent to navi.

**How do I stop the `? to ask why` hint?** `NEOSH_HINT=off`.

**Continue an earlier conversation.** `?/resume`.

**A script behaves differently from bash.** Check the known differences above.

**Re-run setup.** `neosh --setup`. It changes only its own section of `~/.neoshrc`.
