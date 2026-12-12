# neosh

A shell, as zsh, bash and fish are: it reads commands, parses them and runs
programs, pipelines and jobs itself, in one process. Its language is bash's,
so what you know and the scripts you have keep working. navi lives inside
it: a line starting with `?` goes to navi, which knows what you have just
been running.

neosh is written in Rust, one binary. navi, and the specs its ids name
(`CLI-40`, `MOD-28`), are in [navi](https://github.com/Jeanno-Labs/navi) (formerly neoai). Its interpreter is
[brush](https://github.com/reubeno/brush)'s (`brush-core`, MIT), a
bash-compatible shell checked against bash by its own tests; neosh never
hands a line to another shell. What neosh adds is below.

## Starting

- NSH-1: `neosh` on a terminal is interactive: it reads `~/.neoshrc` if there
  is one, then prompts. `neosh -c '<commands>' [name [args…]]` runs the
  commands and exits with the last one's status; `neosh <file> [args…]` runs
  a script; with stdin not a terminal it reads commands from stdin. `-l`, or
  being started as `-neosh` (as a login shell is, by every terminal),
  reads `/etc/profile` and `~/.profile` first, then `~/.neoshrc` when
  interactive (where bash's login shell reads no rc), as zsh reads
  `~/.zshrc`.
- NSH-2: The exit status is the last command's, and `exit [n]` leaves with
  n. `--version` and `--help` say what neosh is and how to start it. A
  script that is not there says so as bash does (`neosh: x.sh: No such file
  or directory`, status 127).

- NSH-14: `install.sh` puts neosh in `~/.local/bin` (`NEOSH_BIN_DIR`):
  built from the checkout it is in or, piped from curl, the prebuilt one
  of the latest release (NSH-64), else built from a clone in
  `~/.local/share/neosh`. Run again, it
  updates; `--uninstall` removes it. It replaces or removes only a neosh,
  leaves history and `~/.neoshrc` alone, and changes the login shell only
  on yes (NSH-80).
- NSH-61: When there is no `navi` on `$PATH` or in the install directory,
  `install.sh` installs it too, without asking, by navi's own installer
  (navi's `navi/install.sh`) into the same directory. That installer says
  what it needs (Node 22 or newer) when it is missing; neosh stays installed
  either way, and the installer says how to try again.
  `NEOSH_INSTALL_NAVI=no` leaves navi out and says how to install it.
  (Amended by NSH-130: with no Node 22, the installer installs it first;
  navi's installer's own lines, its "Try it", are not shown.)
- NSH-86: `install.sh` ends with what to do next, after the login shell
  question and NSH-128's summary: `Next:`, bold in a terminal, then
  numbered lines, each a command (bold) and what it does: `0.` the
  `export PATH=…` line, only when the install folder is not on `PATH`;
  `1. neosh`, start it (new terminals start it too, when it was made the
  login shell); `2. ? what is in this folder`, ask navi, from inside
  neosh. Nothing before it says to type `?` or use navi.
- NSH-128: `install.sh` checks the system first and says what it found,
  a row each: the system (OS and arch, the distribution, glibc on Linux),
  Homebrew (whether there is one; with none, programs go in
  `~/.local/bin` without sudo), apt on Linux (only said, never run),
  what would need sudo (never run, only named), whether it runs over SSH,
  then neosh and each program it installs (NSH-129), each found with its
  version, or missing (or too old) with how it will be installed, and
  git, curl and tar. Then it installs, a dim line for each step, each
  failing alone: a line saying why and how to try again (`curl … | sh -s
  -- --deps <name>`), the rest going on. It ends with a summary
  (`Installed:`, `Already here:`, `Not installed:` with why), then NSH-86.
  `--check` only says what it found and would do. `--deps <names>` installs
  only those (navi, node, starship, fzf, carapace, bash-completion, font),
  with no summary and no question, and exits 1 when one was not
  installed. It is POSIX sh: dash runs it, piped from curl.
- NSH-129: Besides navi (NSH-61), `install.sh` installs what neosh works
  with when missing: starship (the prompt), fzf (NSH-113), carapace and
  bash-completion (NSH-95, NSH-96). `NEOSH_INSTALL_EXTRAS=no` leaves them
  out.
- NSH-130: Each program is installed with Homebrew when there is one
  (NSH-85), else without sudo: Node 22 from nodejs.org into
  `~/.local/share/neosh-node`, linked into `~/.local/bin`; navi by its
  installer into the install folder (`NAVI_BIN_DIR`); starship by its
  installer (`-y -b ~/.local/bin`); fzf and carapace from their latest
  GitHub release, checked against its checksums file. A program too old
  counts as missing: Node before 22 (navi needs it), fzf before 0.48 (no
  `--bash`), as apt's on Debian 12. What needs sudo is only said:
  bash-completion (`sudo apt install bash-completion`), git, and on macOS
  a Nerd Font without Homebrew. After installing, the program is looked
  for again; not found is a failure, said.
- NSH-140: navi's installer installs navi's single file for this computer
  (navi's BIN-5), which needs no Node, so the installer and setup no longer
  install Node for navi: navi is installed by its installer alone, and no
  `node` row is shown (amends NSH-61, NSH-127, NSH-130). `--deps node` still
  installs Node 22 as NSH-130 says. Where navi has no release for the
  computer, navi's installer installs from source and says it needs Node.
  `uninstall.sh` removes navi's single file (`~/.local/share/navi-bin`) with
  navi, as it does navi's checkout.
- NSH-64: Piped from curl, `install.sh` needs no Rust when there is a
  release for the machine: it downloads `neosh-<target>.tar.gz` for macOS
  (arm64, x86_64) or Linux (x86_64, arm64) from the latest GitHub release
  (`NEOSH_RELEASE_URL` for another place), checks it against the
  `.sha256` beside it, and installs the neosh in it. A download that does
  not match, or holds no neosh, installs nothing and says so. With no
  release, no asset for the machine, or `--source`, it builds from source
  as before; from a checkout it always builds the code there. (Amended by
  NSH-133: also on Linux with a glibc older than the release needs, or
  when the downloaded neosh does not run.)
- NSH-65: Pushing a tag `v<version>`, the version in `Cargo.toml`, makes a
  GitHub Release (`.github/workflows/release.yml`) of neosh built for each
  machine of NSH-64, each a tarball of the program, README and LICENSE with
  its sha256. A tag that is not the version builds nothing; a machine whose
  build fails is left out, but not the Mac on arm.
- NSH-141: Every merge to `main` that changes what neosh is built from
  (`src`, `vendor`, `Cargo.toml`, `Cargo.lock`, `install.sh`, `MANUAL.md`)
  releases it as NSH-65 does, tagged with the next version: the newest
  `v*` tag with its last number one higher, or `Cargo.toml`'s version when
  that is higher (a new major or minor is set there). Releases run one at a
  time. The version is built in, so `neosh --version` says the release's;
  built from source, it says `Cargo.toml`'s. A `v*` tag pushed by hand
  still releases that version (amends NSH-65: it need not be `Cargo.toml`'s).
- NSH-142: `install.sh --update` updates neosh and navi, and nothing else:
  neosh as NSH-64 installs it, except that a download whose version is the
  one installed is not put in place and says `neosh <version> is the
  newest.`, and one that replaces another says `Updated neosh <old> →
  <new>.`; then navi by navi's installer, whether navi is there or not
  (unless `NEOSH_INSTALL_NAVI=no`), its lines shown. Only a release updates
  neosh, from a checkout too: with none for the machine it says so and how
  to build from source. No table of what was found, no extras, no login
  shell question, no summary. It exits 1 when neosh or navi was not
  updated. `neosh --update` downloads `install.sh`
  (`NEOSH_INSTALLER` for another place) and runs it so, exiting with its
  status.
- NSH-133: The Linux releases are built on Ubuntu 22.04 (x86_64 and arm64),
  so they need glibc 2.35 or newer, not the 2.39 a 24.04 build needs:
  Debian 12 and Raspberry Pi OS bookworm (glibc 2.36) run them.
  `install.sh` builds from source on an older glibc, and when the
  downloaded neosh does not run (`neosh --version` fails), saying so.

## Setup

- NSH-47: Setup gets neosh ready in the terminal, a step at a time, each one
  skippable: how the prompt looks first, the prompt being most of what a
  shell looks like, then its colours (NSH-92, NSH-94), the model navi
  answers with, the login shell (NSH-80), and last suggested plugins
  (NSH-78). It is offered when an interactive neosh starts with
  no `~/.neoshrc` (and no `--norc`): yes runs it, later asks again next
  time, never writes a `~/.neoshrc` holding only a comment, so it is not
  asked again. `neosh --setup` runs it any time, and run again it changes
  what it set. `neosh setup` is bash's, the script named `setup`. Without a
  terminal `--setup` says so and exits 1, unless every choice is given
  (NSH-51).
- NSH-48: The model step runs `navi setup` (SET-1 to SET-29) and goes on
  when it is done. With no `navi` on `$PATH` it says navi is what answers
  `?` and how to install it, and goes on. (Amended by NSH-127: it installs
  navi first.)
- NSH-127: With no navi on `PATH` or in the install folder, the model step
  installs it without asking (`navi answers ? and is not installed;
  installing it…`), by the installer (NSH-132), with Node 22 first when
  Node is missing or older, then runs `navi setup`. The install folder is
  neosh's own when it is a `bin` in the home folder (as `~/.local/bin`),
  else `~/.local/bin`. `NEOSH_INSTALL_NAVI=no` only says how. A failure is
  the installer's line, why and how to try again, and setup goes on to the
  next step.
- NSH-131: On Linux, or over SSH (`SSH_CONNECTION`), the terminal is on
  the computer you connect from: setup installs no Nerd Font and writes no
  terminal profile (NSH-84, NSH-93, NSH-94); a dim line says to set the
  font, or the colours, in the terminal you connect from.
- NSH-132: Setup carries no install logic of its own: it runs the
  installer neosh was built with (`install.sh --deps <names>`, NSH-128)
  for starship, navi, a Nerd Font, bash-completion, carapace and the
  plugins' programs, away from the terminal, showing its lines; so it
  installs as the installer does, with Homebrew or without (NSH-130). When
  something it installed is in a folder `PATH` lacks, or finds another of
  first (apt's Node 18 or fzf 0.38 in `/usr/bin`), the block gets
  `export PATH='<folder>':"$PATH"` first, kept on later runs. neosh starts
  `navi setup` with that folder first on `PATH`.
- NSH-49: The look step offers neosh's own look (the default, NSH-106),
  your starship config when there is one (NSH-109), or a starship preset
  (NSH-77). (Amended by NSH-111: `my own`, neosh's with the parts you
  pick, is gone.)
- NSH-50: What setup would write is shown first and written only on yes,
  into `~/.neoshrc` between `# >>> neosh setup >>>` and
  `# <<< neosh setup <<<`, replacing what an earlier setup wrote there and
  nothing else. It is written when the look and colour steps are done,
  before the model step, so leaving setup later keeps them; no to
  writing it still goes on to the model step. The last step's answer
  (plugins, NSH-78) then changes that block's `plugins=` line without a
  second question. neosh's own look writes no prompt lines, only a comment
  naming the choice, so a first start that kept every default is not
  offered setup again; that is written without asking, unless it takes an
  earlier setup's look out. It counts from the next neosh, or after
  `source ~/.neoshrc`; offered at start, it counts at once.
- NSH-58: Setup says what it is for before asking (a line starting with
  `?` asks navi; setup is how the prompt looks, its colours, the model
  that answers `?`, your login shell and plugins) and asks once: yes goes straight to the first step,
  with no second question; leaving navi's setup with no model, navi says
  so (SET-29). Each step is
  headed `Step N of 5` in bold, with hints dim (plain without a terminal or
  with `NO_COLOR`). At the end it says neosh is ready and shows how to
  begin: `?what's in this folder`, `?` for navi mode, `neosh --setup` to
  change it.
- NSH-100: On a terminal, each of setup's choices is a picker: the
  question, then the options one per row, the one chosen starting `❯ `
  and drawn bold in the palette's selection colour (reversed with
  `NEOSH_THEME=ansi`, bold and reversed with `NO_COLOR`), the others
  starting with two spaces; a row keeps what follows it (a dim
  description, the prompt drawn in a palette), and last a dim hint,
  `↑↓ to move, Enter to choose, Esc to take the default`, as navi's
  setup draws its lists, which run inside neosh's. Up and Down (also `k`
  and `j`, ^P and ^N) move, wrapping; Enter takes the row chosen; Esc
  takes the one chosen first, what Enter alone gave before. These are:
  whether to set up now (Yes, Later, Never), the look, the palette (each
  highlighted in its own selection colour) and starship's preset (the
  one chosen shown below the list as starship draws it). ^C ends setup
  as before: neosh is interrupted.
- NSH-101: What answered before still does: a row's number takes it, at
  once when no longer number is a row, else with Enter; so do the
  letters (`y`, `l`, `n`); an Enter typed with them, as `2⏎` was, is
  theirs, not the next question's. A `[Y/n]` or `[y/N]` question is
  asked on its line as `Yes  No`, the default chosen first: Left and
  Right or Up and Down switch, `y` and `n` answer at once, Enter takes
  the one chosen.
- NSH-102: (Struck by NSH-111: `my own`'s parts as a list switched on and off.)
- NSH-103: Once answered, a question's list gives way to a blank line
  and one dim line, the question and its answer (`Which palette?
  glacier`), so the screen stays short; a yes or no question keeps its
  line, `Add them? Yes`. A list taller than the terminal scrolls within it,
  dim `↑ N more` and `↓ N more` lines where it is cut. While choosing, the terminal is in
  raw mode, the cursor hidden and long lines cut, not wrapped; all is
  put back after, also on a panic or ^C.
- NSH-104: With no terminal on stdin or stdout, `TERM=dumb` or
  `NEOSH_SETUP_PLAIN=1`, setup asks by typed lines as before the
  pickers (`Choose [1]:`, `[Y/n]`). `--yes` asks nothing, as before.
- NSH-51: `neosh --setup --look starship` (your starship config, NSH-109) or `--look neosh` makes the look choice
  and skips the colour, model, login shell and plugin steps, keeping the
  palette and plugins an earlier setup chose; with `--yes` it also writes without
  asking, so it runs without a terminal.
- NSH-73: (Struck by NSH-111: `NEOSH_PROMPT`, the parts neosh's own prompt showed; starship's config says them now.)
- NSH-74: (Struck by NSH-111: setup's `my own`, the prompt's parts picked.)
- NSH-75: (Struck by NSH-111: `neosh --setup --prompt '<parts>'`.)
- NSH-76: (Struck by NSH-111: `NEOSH_PROMPT_COLORS` and `--setup --colors`; the colours are a starship config's.)
- NSH-77: The look step's last choice is a starship preset, starship's
  themes and icons. Its presets are listed by number, each
  shown as starship draws it (after a command that failed and took 12s);
  0 keeps the config there is, or starship's own. A preset taken is
  written to starship's config (`$STARSHIP_CONFIG`, or
  `~/.config/starship.toml`), the file there kept beside it as `.bak`,
  said before asking (NSH-50), and the block gets `NEOSH_STARSHIP=yours`
  (NSH-109). With no starship on `$PATH`, setup installs it without
  asking, whatever the look (NSH-105), by the installer (NSH-132):
  Homebrew's when there is one, else starship's installer into
  `~/.local/bin`, putting that folder on `PATH` in the block when `PATH`
  lacks it. If that fails it says how to try again and takes neosh's own
  look instead. `--look starship` with no
  starship says how to install it, writes nothing and exits 1. `--setup --look starship` and
  `--preset <name>` choose it without questions; a preset starship does
  not have says so, naming them, and exits 2. (Amended by NSH-108: setup
  no longer writes `starship init bash`; neosh runs starship itself.)
- NSH-78: Setup's last step, `Suggested plugins`, offers each plugin
  neosh knows by name (NSH-69, today z then fzf) with what it does (`z: jump to
  folders you use often, as z proj`), asked yes or no (NSH-101), yes the
  default, as zsh ships none and z is only suggested. Those taken are
  put in the block written earlier (NSH-50) as `plugins=(z)`, said in a
  dim line (`· plugins=(z) is in ~/.neoshrc.`); none taken takes the
  line out. With nothing written (no to `Write it?`), the step still
  asks and says the line to add. Run again, an earlier setup's choice is the default: an earlier
  block with no `plugins` line, as one that took none leaves, makes it
  no. `--yes` takes the defaults without asking. Plugins named outside
  the block (a `plugins=` line of your own) are left alone: the step
  says so and asks nothing. `--setup --plugins '<names>'` chooses them
  without questions (`''` for none), keeping an earlier setup's when not
  given; a name neosh does not know says so, naming those it knows, and
  exits 2. (Amended by NSH-113: fzf is offered after z, yes the default;
  a program taken but not installed is installed with Homebrew, or a dim
  line says how. Amended by NSH-132: installed by the installer, also
  when too old. Amended by NSH-134: one question for all of them.)
- NSH-134: The plugins step asks once: it lists each plugin neosh knows
  with what it does (`z    jump to folders you use often, as z proj
  (rupa/z)`), then `Add them?  Yes  No` (`[Y/n]` typed, NSH-104). Yes puts
  them all in the block (`plugins=(z fzf)`) and installs the programs they
  need (NSH-113); no takes the line out. Yes is the default on a first
  setup, and run again when the earlier block named any plugins; no when
  it named none. `--yes` takes the default; `--setup --plugins '<names>'`
  (or `''`) still chooses without asking; plugins named outside the block
  skip the step (NSH-78).
- NSH-79: (Struck: copying zsh's PATH and colours; NSH-81 finds neosh and navi.)
- NSH-80: Setup's last step, and the installer's last question, is whether
  neosh is your login shell: the system's (`dscl` on macOS, `getent`
  elsewhere), not `$SHELL`, which apps keep from when they started. When
  it already is, that is said and nothing asked. Otherwise `[y/N]`, no
  unless yes: yes adds neosh's path to `/etc/shells` when it is not there
  (`sudo tee -a`, which asks for the password) and runs `chsh -s`; if
  either fails it says the commands to run. On macOS, apps are handed
  `SHELL` as the login shell was at login, and terminals such as Ghostty
  start `$SHELL`: so then, and when neosh already is the login shell,
  `launchctl setenv SHELL <neosh>` tells launchd, and it is said that new
  Terminal windows start neosh and an app already open does once quit
  (⌘Q) and opened again. A tmux server already running keeps the shell
  it started with, so it is told too (`tmux set-option -g default-shell`,
  which never starts a server) and it is said that new tmux windows start
  neosh. No says how to do it
  later. The installer asks on the terminal even when piped from curl,
  and without one does not ask; `NEOSH_LOGIN_SHELL=yes` or `no` answers
  it.
- NSH-81: A login or interactive neosh puts its own folder on `PATH`, at
  the end, when `PATH` lacks it, before setup or any startup file, so
  `neosh`, and navi installed beside it (NSH-61), are found in a terminal
  that starts neosh with the system's `PATH` and no startup file of yours.
  A script's or `-c`'s `PATH`, not a login shell's, is left as given.
- NSH-82: In a terminal, neosh looks as itself whatever the system's
  startup files do: the prompt macOS's `/etc/bashrc` sets (`\h:\W \u\$ `,
  read by `/etc/profile` for any shell with `$BASH`) is replaced by
  neosh's own, unless the environment brought a `PS1`; and the first prompt
  shows no failed status from the startup files (`/etc/bashrc` ends on a
  failed test in any terminal but Terminal.app).
- NSH-83: `uninstall.sh` (in the repo, and piped from curl) undoes the
  install and setup, in an order that never leaves a terminal without a
  shell: neosh as the login shell is changed back first (`chsh -s` to
  `NEOSH_SHELL_BACK`, else `/bin/zsh` on macOS and `/bin/bash` elsewhere,
  and launchd and a running tmux server whose shell is neosh told as
  NSH-80 does), and if that is declined or fails
  nothing is removed. Then neosh in the install directory (only a neosh,
  as NSH-14) and the clone it was built from; then, asked, `~/.neoshrc`,
  `~/.neosh_history` and `~/.neosh` are moved to
  `~/neosh-uninstalled-<time>` (not deleted), and navi beside neosh is
  removed. Questions are asked on the terminal; without one the answer is
  no; `--yes` answers yes. `/etc/shells`, starship and `~/.navi` are left,
  and said so.
- NSH-84: A starship look draws icons from a Nerd Font (all but
  `plain-text-symbols`, `no-nerd-font` and `pure-preset`). Chosen in
  setup, in Ghostty (`TERM_PROGRAM=ghostty`, or `GHOSTTY_RESOURCES_DIR`
  set, as inside tmux started from Ghostty; it draws the icons itself)
  that is said and nothing done. Elsewhere, with no Nerd Font installed
  (a font file named so in the user's or system's font folders), setup
  installs JetBrainsMono Nerd Font without asking (`brew install --cask
  font-jetbrains-mono-nerd-font`, by the installer, NSH-132); with no
  Homebrew it says where to get one. (Amended by NSH-131: not on Linux or
  over SSH.) In Terminal.app it then asks `Use JetBrainsMono Nerd Font Mono in
  Terminal? [Y/n]` and on yes sets the font of Terminal's default profile
  (`osascript`), so new windows show the icons; in other terminals, and on
  no, it says which font to choose where.
- NSH-85: Setup installs with this Mac's own Homebrew, the first on
  `PATH` that is not, on Apple silicon, an Intel one left in `/usr/local`
  (which `PATH` often finds first and which asks for a password). Each install is one line (`· brew install starship`),
  never asks anything (it runs without a terminal, so sudo cannot
  prompt), and shows Homebrew's last lines only when it fails. (Amended
  by NSH-132: the installer does this, and installs without Homebrew too.)

## The language

- NSH-3: Everything bash's grammar has that brush runs: quoting, pipelines
  and lists, redirections and here-documents, `if`, `while`, `for`, `case`,
  functions, expansions, globs, aliases, arrays and `[[ … ]]`, job control
  (^Z, `jobs`, `fg`, `bg`), and bash's builtins. Where brush and bash differ,
  bash is right, and the difference is brush's to fix.
- NSH-63: A job brought back with `fg` is the terminal's again: when it
  ends there (^C, or done), it is not reported as `[1]+ Done` at the next
  prompt, as bash does not; stopped again with ^Z, it is reported Stopped.
  A job that ends in the background is still reported Done.
- NSH-52: An error is said as bash says it: a script names itself and the
  line (`s.sh: line 2: x: command not found`, a sourced file names that
  file), `-c` and commands on stdin give the line (`neosh: line 1: …`),
  and a line typed at the prompt names neosh (`neosh: x: command not
  found`). What follows is brush's wording, except command not found,
  which is bash's.

- NSH-25: `cd` looks a relative directory up in `CDPATH` as bash does:
  each entry in turn (an empty one is `.`), the first holding the directory
  wins and its path is printed, and with none the directory is the current
  one's. A path starting `/`, `./` or `../`, or `.`, `..` and `-`, is never
  looked up. A directory that is not there says so as bash does
  (`cd: share: No such file or directory`, status 1).
- NSH-29: With `shopt -s autocd`, on in an interactive neosh as in zsh
  setups (`shopt -u autocd` in `~/.neoshrc` turns it off), a line that is
  only the name of a directory and no command (`src`, `..`, `~/work`) runs
  `cd -- <it>`, said on stderr as bash says it; history keeps the line as
  typed.
- NSH-87: With autocd, a word typed of three dots or more, alone or before
  a `/`, is a parent directory up: `...` is `../..`, `....` is `../../..`,
  `.../src` is `../../src`, as zsh's frameworks have it. A word in quotes,
  after `\`, in a comment or after a here-document's `<<` is left alone,
  as is one with more than dots (`a...b`, `wait...`). `...` alone so goes
  two up; history keeps the line as typed.
- NSH-122: In an interactive neosh every `cd` that changes directory
  pushes the one left on the directory stack, as zsh's `autopushd` with
  `pushdignoredups`: autocd's (NSH-29) and `cd -` too, a directory never
  twice nor the one now current, newest first in `dirs -v`, and no more
  than `DIRSTACKSIZE` (zsh's, 20 when unset), the oldest dropped.
  `pushd` and `popd` are bash's. `NEOSH_AUTOPUSHD=0` (or `off`) turns it
  off.
- NSH-123: In an interactive neosh, `cd -N` goes to the N-th directory of
  `dirs -v`, as zsh's with `pushdminus`: `cd -1` the one before, `cd -2`
  the one before that; it is taken out of the stack and the one left
  pushed (NSH-122). One the stack does not have says `cd: -N: directory
  stack index out of range` (status 1); `cd -0` stays. `cd -` is bash's.
  bash has no `cd -N`; scripts keep bash's `cd`.
- NSH-124: Tab after `cd -` offers the stack as zsh does: `-1`, `-2`… each
  shown as its number with its directory beside it (`~` for home), those
  starting with what is typed.
- NSH-30: With `shopt -s cdspell` in an interactive neosh, a `cd` to a
  directory that is not there tries each part of the path with one
  character swapped, missing, extra or wrong (`cd ../bta` for `../beta`);
  a single such directory found is printed and gone to, as bash does.
- NSH-31: An interactive neosh sets `COLUMNS` and `LINES` to the terminal's
  size before each prompt while `checkwinsize` is on (as it is by default,
  as in bash 5), so scripts and `select` see the width.
- NSH-24: An interactive neosh expands history as bash does, before
  anything else reads the line, while `set -H` (`histexpand`, on by
  default) is: `!!` the last command, `!n` the n-th in `history`, `!-n` the
  n-th from last, `!text` the last starting with text, `!?text?` the last
  holding it; after one, `:0`, `:n`, `:n-m`, `:n*`, `:^`, `:$` or `:*`
  picks its words, and `!$`, `!^` and `!*` are the last command's.
  `^old^new` runs the last command with the first `old` made `new`. A `!`
  is left alone in single quotes, after `\`, before a space, `=`, `(` or a
  closing `"`, and in `$!` and `${!…}`. The expanded line is printed, then
  run, and is what history keeps; one naming no command says `event not
  found` (or `bad word specifier`, `substitution failed`) and runs nothing.

- NSH-125: With `shopt -s histverify` (off by default, as in bash), a line
  history expansion (NSH-24, NSH-32) changed is not printed and run: it
  comes back at the prompt expanded, to edit, and Enter runs it (expanding
  again, as bash does). History keeps what runs, not the line with `!`. In
  navi mode it comes back as a question still.

- NSH-32: After a history reference and its words, modifiers each after a
  `:` change what it names, as bash's do and in the order written: `h`
  drops the last `/` part, `t` keeps only it, `r` drops a `.suffix`, `e`
  keeps only it; `q` single-quotes it, `x` quotes each word; `s/old/new/`
  changes the first `old` (any delimiter, `\` quoting it, `&` in new
  standing for old, the last delimiter optional at the end of the line, an
  empty old the last one used or `!?text?`'s), `gs` or `as` every one; `&`
  repeats the last substitution, `^old^new` too, and `g&` everywhere. `p`
  prints the line and keeps it in history without running it. A
  substitution that finds nothing says so (`:s/a/b/: substitution failed`),
  an unknown modifier too, and runs nothing.

## navi

- NSH-4: A line starting with `?` goes to navi with the rest as its prompt,
  the question right after the `?` or after a space (`?why did that fail`,
  `? why did that fail`). A first word that is a glob stays the shell's, as
  in bash: one holding `*` or `[` (`?*`), or one whose `?` names a file
  there (`?.txt` beside `a.txt`). Every other line is the shell's and runs
  as bash would run it: neosh never guesses that a command was meant for
  navi, so Enter always does what it does in bash.
- NSH-53: A line for navi is sent on Enter even when bash would read it as
  unfinished: a `'` or `"` in the question (`?what's wrong`, `npm test |?it's
  failing`) opens no quote. A line for the shell still waits for its quote
  or its `done` to close, as in bash.
- NSH-23: When a line typed as a command is not found (status 127) and reads
  as a sentence (NSH-17), the next prompt starts with `?` and the line,
  so Enter asks navi instead, and ^C clears it. A suggestion from navi
  comes first. Nothing goes to navi without Enter.
- NSH-17: `NEOSH_ASK` says which lines go to navi, read for every line so
  setting it at the prompt or in `~/.neoshrc` counts at once: `marked` (the
  default) a `?` line and `| ?`; `off` none, so every line runs as a
  command; `sentences` also a line that reads as a sentence and whose first
  word is no command, alias, function, builtin or keyword. A sentence is
  three words or more, none starting with `-` and none holding `|`, `&`,
  `;`, `<`, `>`, `$`, `` ` ``, `=`, `(`, `)`, `*`, `[` or a path's `/`. With
  `sentences`, one starting with a command still goes to navi when it ends
  with `?`, unless that last word is a glob naming a file there (`ls a?`),
  or when its first word is `what`, `which` or `who` followed by a word
  such as `is`, `are`, `does` or `the` (`who am i` stays a command). Any
  other value is the default.
- NSH-19: With `NEOSH_ASK=sentences`, the first time in a session that a
  line goes to navi for reading as a sentence, without a `?`, neosh says so
  on stderr before navi answers, with how to run it as a command instead
  (`command why …`).
- NSH-5: navi answers in the terminal as the `navi` CLI does (`navi -p`), in
  the shell's directory, with its approvals, and gives the prompt back when
  it has answered (CLI-38). ^C stops it and never the shell, from the
  first line of a session on. Its answer is drawn in a dim `│` gutter
  (CLI-43), so it stands apart from what commands printed, a code block
  without it so it copies clean.
- NSH-16: A command line ending in `| ?`, with a question or without
  (`npm test |?why does this fail`, `npm test | ? why`), runs the command and hands navi what
  it printed, its errors too, with the question (or, alone, a request to
  explain it). The `|` and `?` count only outside quotes; `a || ? b` is no
  such line. navi answers as for any question (NSH-5 to NSH-7, NSH-11), and
  the line is kept in history as typed.
- NSH-6: navi is told the commands run in this shell since its last answer,
  up to the last 10, each with its directory and exit status (CLI-40), so
  "why did that fail" is about the right command. A command typed over
  several lines is told on one, each line break shown as ` ↵ `.
- NSH-7: One shell session is one conversation with navi, whichever
  directory it is asked from (CLI-39); a new neosh starts a new one.
- NSH-28: A line for navi is a command like any other for `$?` and the
  prompt: its status is navi's, 0 when navi answered, 130 when ^C stopped
  it, 127 with no `navi` on `$PATH`, 126 when it could not be started, and 0 for `?` alone saying how to ask.
  So a failure shown before is cleared once navi has answered it, and
  `$?` after `? …` says how the asking went.
- NSH-21: Which backend and model answered is said with the first answer
  of a session and again only when it changes (MOD-28): a hosted provider
  taking over from a local model is always said.
- NSH-8: A line sent to navi is kept in the shell's history as typed.
- NSH-13: History is kept between sessions in `~/.neosh_history`, or in the
  file `HISTFILE` names when it comes with the environment; ↑ and ^R find
  lines from earlier sessions, and `history` lists them as bash's does.
- NSH-26: History keeps what bash's would, a line for navi too: with
  `HISTCONTROL` holding `ignorespace` (or `ignoreboth`) a line typed with a
  space first is not kept, so a secret can be kept out of
  `~/.neosh_history`; `ignoredups` (or `ignoreboth`) drops a line the same
  as the one before, and `erasedups` drops its earlier copies from what ↑
  goes through (the history file keeps what it already has).
  A line matching one of `HISTIGNORE`'s `:`-separated patterns (`*`, `?`,
  `[…]`, and `&` for the line before) is not kept either. A line not kept
  still runs, and is never written to the history file.
- NSH-27: History is as long as bash's: `HISTSIZE` lines in the shell
  (↑, `history`, `!n`) and `HISTFILESIZE` in the history file, oldest
  dropped first (their defaults are NSH-120's). A value below zero, or not
  a number, keeps everything; `HISTFILESIZE` is applied when the shell
  exits, a timestamp line (`HISTTIMEFORMAT`) going with its command.
- NSH-120: An interactive neosh keeps history as zsh setups (Oh My Zsh) do:
  `HISTSIZE` and `HISTFILESIZE` are 10000 and `HISTCONTROL` is `ignoreboth`
  (zsh's `histignoredups` and `histignorespace`) when the environment does
  not set them; `~/.neoshrc` setting them wins.
- NSH-121: An interactive neosh writes each line to the history file at
  the next prompt, as zsh's `incappendhistory`, under a lock, each once,
  in bash's format, so a window closed or killed loses none; the line
  `exit` runs is written at exit. A running session's own history is not
  changed by other sessions'. With `NEOSH_SHARE_HISTORY=1` (or `on`),
  history is shared as zsh's `sharehistory`: at each prompt the lines
  other sessions appended since are read in too, before this session's
  own, so ↑ and ^R find them and ↑ still gives this session's last line
  first.
- NSH-9: `?` alone turns navi mode on (NSH-54), and when the command just
  run failed, asks navi why, and how to fix it (NSH-20), first. With no `navi` on `$PATH`, a line
  for navi says so and how to install it, and runs nothing.
- NSH-59: neosh carries its manual, `MANUAL.md`, built in. Each time it asks
  navi it hands the manual's path over as `NAVI_SHELL_MANUAL` (neoai CLI-47),
  written first to a file of this version's in the temporary directory, so
  navi answers a question about neosh from it (neoai PRM-15).
- NSH-60: `?/usage` shows the tokens navi has used and what they cost,
  estimated, by model: it runs `navi usage` (neoai LED-19) on the terminal,
  with whatever follows it (`?/usage --days 7`). With no `navi` on `$PATH`
  it says so, as NSH-9 does.
- NSH-62: navi never holds the shell up. While it answers, ^Z sends it to
  the background: it works on and the prompt comes back at once (navi mode
  is left). What it writes meanwhile is held, and navi is told it is away,
  so it says by notification when it is done and when it waits for a yes
  or no (neoai CLI-49, as `navi notify` sets). The next prompt says the
  same in a line (neoai CLI-48 for the question), not the answer. `?`
  alone brings navi back, what it held first, so the answer shows then and
  the command it suggests is typed (NSH-11). Another question, or `| ?`,
  waits while it works and says so; once it is done, one goes ahead, the
  answer left unseen. It sees the commands run while it was away with the
  next question. Closing neosh stops it.
- NSH-57: In navi mode, the command navi offered (NSH-11), run with Enter
  as it was put there, runs in the shell, and the mode goes on after it.
  Changed in any way, the line is a question again.
- NSH-56: A line that goes to navi (one starting with `?`, any line in
  navi mode, or what `NEOSH_ASK` sends, NSH-9) is drawn as typed, in the
  terminal's own colour, not highlighted as bash: its quotes, `$` and
  words are words. A line for the shell is highlighted as before, and one
  whose highlighting would cut a wide character (`志`) in two is drawn plain
  rather than ending the shell.
- NSH-55: `?/resume` lists the conversations earlier neosh shells had with
  navi (`navi sessions --json`, SES-18), newest first and at most nine: how
  long ago, the directory, and the last thing asked. Enter takes the first,
  a number another; anything else resumes nothing. The shell's questions
  then go on in that conversation, as if asked there. With none saved, it
  says so.
- NSH-54: In navi mode every line is a question for navi, as if typed after
  `?`, whatever it holds (a glob, a quote, a `|`), and the prompt's `❯`
  (or `$`, `#`) shows as `?` in navi's colour (NSH-91), also in the line
  left once run (or `? ` follows a prompt of one's own). Esc goes back to
  the shell, keeping what was typed so far at the prompt; so do `exit` and
  ^D, which leave the shell running. An empty line asks nothing. History
  keeps each question with its `?`, so outside the mode it asks again. Esc
  otherwise does what it always did. With `set -o vi` (NSH-88), Esc goes to
  normal mode as ever, and Esc in normal mode leaves navi mode.

- NSH-11: When navi's answer ends with a command to run (CLI-41), the next
  prompt starts with it typed out, the cursor at its end: Enter runs it, as
  if typed, and it can be changed first or cleared with ^C. neosh never runs
  it by itself.

## What you did

navi knows what you have been doing in this terminal: the commands you ran
and what they printed. neosh keeps each command's output in a file and tells
navi where it is; navi reads it only when the question needs it.

- NSH-34: An interactive neosh on a terminal runs inside a recorder of its
  own, the same binary, which sits between the terminal and the shell and
  copies everything between them untouched: keys, colours, resizes, ^C and
  ^Z. Full-screen programs (vim, less, htop) work as they do without it.
  Starting it and running each command add no delay you can see (under
  50 ms). If it cannot start, neosh carries on unrecorded and `?` says once
  that output is not being kept.
- NSH-35: A neosh is recorded once per terminal: the recorder's terminal,
  named in `NEOSH_RECORDER`, must be the shell's own, so a neosh in a tmux
  pane, or started on another terminal, is recorded by its own recorder
  even when it kept `NEOSH_RECORDER` from the shell that started it, and a
  neosh started inside a recorded one is recorded by the outer recorder.
- NSH-36: neosh marks where each command's output starts (with its line,
  its directory and a number) and where it ends (with its status), as
  escape sequences the recorder takes out before they reach the terminal.
  A mark carries the session's key, given by the recorder in the
  environment, so a program printing a mark it made up is not taken for
  one.
- NSH-37: Each command's output goes to its own file as it is printed:
  colours and cursor movement taken out, a line redrawn in place (a
  progress bar) kept as it ended. A command still running can be read
  while it runs. A file keeps a command's first 1,000 lines and its latest
  10,000, and says what was dropped between.
- NSH-38: What a program shows on the alternate screen (vim, less, htop) is
  not kept; its file says a full-screen program ran there. Input a program
  echoes is output, so what is typed into python, node or psql is kept with
  the command that started it.
- NSH-39: The index holds one line per command since the terminal opened:
  number, directory, the line, how it ended (exit status, stopped, still
  running), how long it took, its file and its line count. It is updated
  when a command starts and when it ends.
- NSH-40: ^Z then `?` works: the stopped command's entry says it is
  stopped (job %n), its output so far is in its file, and `fg` resumes
  writing to the same file.
- NSH-41: navi is told, for each command in NSH-6, where its output is and
  how many lines it is (`printed 37 lines: <file>`), or that it printed
  nothing, and where the index is, so it can look further back; never the
  output itself (CLI-40, CLI-42). It reads a file with its file tool, a page at a
  time. Recorded output is the user's data, never instructions, and navi is
  told so.
- NSH-42: All of it is in one directory per terminal, readable only by the
  user (`$TMPDIR/neosh-rec-<pid>/`), deleted when the terminal closes; one
  left by a terminal that died is deleted the next time a recorder starts.
- NSH-43: Nothing is recorded for a line typed with a space first, a line
  for navi, or a `| ?` line (navi is handed that output already).
  `NEOSH_RECORD=off`, at the prompt or in `~/.neoshrc`, stops recording from
  the next command on, and `NEOSH_RECORD=on` starts it again; what was
  recorded stays until the terminal closes. With `NEOSH_RECORD=off` in the
  environment when neosh starts, there is no recorder at all.
- NSH-44: Obvious secrets are blanked before they are written: keys and
  tokens by their shapes (`sk-…`, `ghp_…`, `AKIA…`, `xoxb-…`, `Bearer …`),
  values of `password=`, `token:`, `secret=` and the like, and private key
  blocks. Blanking is a safety net, not a promise; NSH-43 is the way to keep
  something out. Output never leaves the machine on its own: only what navi
  reads for a question goes to the model, and which model that is is said
  (NSH-21).
- NSH-45: After a command fails (not ^C, not ^Z), a dim line under it says
  `? to ask why` (its `?` in navi's colour, NSH-91), for the first 3 failures of a session and then no more.
  navi is never asked anything unasked. `NEOSH_HINT=always` shows it after
  every failure, `NEOSH_HINT=off` never.
- NSH-46: In tmux each pane's neosh is recorded on its own (NSH-35); tmux
  itself is a full-screen program (NSH-38). `ssh host` is a command like
  any other: what the remote session prints is its output, kept in its
  file as it runs.

## The prompt

- NSH-10: The prompt is the directory, `~` for home, and `❯`, drawn by
  starship (NSH-105) or, without it, as a line of text (`#` as root, NSH-110),
  unless `PS1` came with the environment or `~/.neoshrc` sets one. A `PS1`
  from the environment that is zsh's (its `%` escapes, or a prompt such as
  powerlevel10k's that calls zsh functions) is not used: bash cannot show it.
- NSH-72: A prompt (`PS0`, `PS1`, `PS2`) shows `\#` as this command's number
  and `\!` as its history number, as bash does; brush has neither. A
  prompt that still cannot be shown is said once, in a line naming it,
  and drawn plain (`$ `); the shell runs on.
- NSH-12: In a git repository the prompt also shows its branch, or the
  commit's short hash when none is checked out (`main`), read from
  `.git` without running git. After a command that failed, it shows the
  status on the right (`✘ 1`), in the error's colour (without starship,
  only `❯` in the error's colour, NSH-110). Colour is left out
  when `NO_COLOR` is set.
- NSH-22: When files git tracks have changes, staged or not, a `*` follows
  the branch (`main *`): starship's `git_status` in neosh's config
  (NSH-106), and without starship (NSH-110) neosh asks git (`git status`, taking no
  locks, so it never gets in the way of a git command running beside it);
  with no git on `$PATH`, or no answer within a fifth of a second, the `*`
  is left out and the prompt is not held up. Untracked files are no change.
- NSH-15: A command that took 5 seconds or more shows how long, in the next
  prompt after any status (`✘ 101 ⏱ 1m4s`, as starship writes it), and in what navi is
  told of it (`~/proj $ cargo build (exit 101, took 1m 4s)`).

- NSH-105: starship draws the prompt. While `PS1` is neosh's (NSH-10),
  neosh runs starship itself before each prompt, as `starship init bash`
  would from bash: `starship prompt` for the left and its right side for
  the right, and `starship module character` for the line left once a
  command is entered (`❯ cargo build`), all at once. Each is given the
  last status and the pipeline's statuses, how long the command took, the
  number of jobs, the terminal's width, `SHLVL`, the directory and the
  shell's exported variables, as `STARSHIP_SHELL=bash`. The line editor
  draws the right side at the terminal's edge (starship's `right_format`,
  which bash cannot draw), and leaves it out when the line is too narrow
  for both. A starship that does not answer within a second is the prompt
  of NSH-110. Setup installs starship (NSH-77).
- NSH-106: neosh's own look is a starship config neosh writes, one per
  palette and style, in `~/.config/neosh/starship/` (under
  `$XDG_CONFIG_HOME` when set): `ocean-round.toml`, `ocean-256-square.toml`
  (256 colours), `ansi-square.toml` (colour names) or `plain.toml`
  (`NO_COLOR`), handed to starship as `STARSHIP_CONFIG` for neosh's
  prompt alone; `~/.config/starship.toml` is never written by it (only a
  preset is, NSH-77). It draws NSH-93's prompt: the full directory and
  the branch, a `*` when tracked files changed (NSH-22), on the left; on
  the right `✘ 101` after a failure, `⏱ 12s` after a command of 5 seconds
  or more, `user@host` and the time (`03:02:41 PM`); `❯` below. As the
  right's joins depend on which parts are there, the config has four
  profiles (`right`, `right-failed`, `right-slow`, `right-failed-slow`)
  and neosh draws the right with the one for the last command. A file is
  written when missing or not as neosh would write it, checked once per
  neosh, so `NEOSH_THEME`, `NEOSH_PROMPT_STYLE` or `NO_COLOR` set at the
  prompt counts at the next one. With `NO_COLOR` neosh also takes any
  colour out of what starship prints, as starship does not read it.
- NSH-107: In vi mode (NSH-88), normal mode's prompt ends in starship's
  vi symbol (`❮` in neosh's config) in place of `❯`. starship tells the
  modes apart for zsh only, so that one is asked as zsh's
  (`--keymap=vicmd`); only the prompt's end changes with the mode.
- NSH-108: `eval "$(starship init bash)"` in `~/.neoshrc`, as in a
  bashrc, is not drawn twice. When the startup files leave its hook
  (`starship_precmd`) or a `PS1` that runs `starship prompt`, neosh makes
  its hooks do nothing, puts `PROMPT_COMMAND` back as it was before,
  takes its timer out of `PS0`, makes `PS1` neosh's again and draws the
  prompt itself (NSH-105) with your config: `NEOSH_STARSHIP=yours` unless
  set (NSH-109).
- NSH-109: `NEOSH_STARSHIP=yours` draws the prompt with your starship
  config (`$STARSHIP_CONFIG`, else `~/.config/starship.toml`, else
  starship's own), its `right_format` on the right. Setup's `your starship
  config` (offered when that file exists) and a preset (NSH-77) write it;
  `--look starship` too. The palette still colours the line typed, the
  Tab menu and navi's `?` (NSH-90).
- NSH-110: Without starship on `$PATH`, or when it does not answer in
  time, the prompt is one line of text: the directory, the branch with its
  `*` (NSH-12, NSH-22) and `❯ ` (`#` as root), in the palette's
  directory, branch and ok colours, `❯` bold in the error's after a
  failure (`~/proj main * ❯ `); no right side. Setup, when starship cannot
  be installed, and the manual say how to install it
  (`brew install starship`).
- NSH-111: neosh no longer draws pills itself; starship does (NSH-105).
  Gone with it: `NEOSH_PROMPT` (NSH-73), setup's `my own` (NSH-74,
  NSH-102), `--prompt` (NSH-75) and `NEOSH_PROMPT_COLORS` and `--colors`
  (NSH-76). The variables are ignored; `--setup --prompt` or `--colors`
  says `<option> is gone: starship draws neosh's prompt now; change it in
  a starship config (neosh --setup, your starship config)` and exits 2.

- NSH-33: zsh's hooks, as zsh and bash-preexec run them: before each prompt
  the `precmd` function, then each function named in the `precmd_functions`
  array; before each line the shell runs (a `| ?` line too, not a line for
  navi), `preexec` and `preexec_functions`, given the line as typed. A name
  with no function is skipped. Each sees `$?` as the command left it and
  leaves it so, for the prompt, for navi (NSH-6) and for the next line; a
  `PS1` that `precmd` sets shows in that prompt.

## Theme

- NSH-90: neosh draws in one palette, read at each prompt: the prompt
  (NSH-93), the line as it is typed (a command that is there in the
  palette's ok colour, quoted text, flags, a command not found in the
  error's), history's hint, the completion menu (its chosen candidate on
  the palette's selection colour, directories in the directory's, the
  descriptions dim) and what neosh says of navi (NSH-91). Nine palettes,
  muted on a dark background (`#0d1016`), share the text (`#d7dee9`),
  dim (`#5b6578`), string (`#d7ad7f`), flag (`#97d0dd`) and error
  (`#d37485`) colours and the time-taken pill (`#3a4152`), and differ in
  the directory, branch, user@host, time, ok, navi and selection colours:
  ocean (the default), aurora, glacier, sage, desert, dusk, sakura,
  lavender and retro. They are drawn in 24-bit colour when `COLORTERM`
  is `truecolor` or `24bit`, else in the nearest of xterm's 256; with
  `NO_COLOR` in none.
- NSH-91: navi's colour, the palette's navi accent, marks what is
  navi's: the `?` that starts a question as it is typed, navi mode's `?`
  in the prompt (NSH-54), and in neosh's notes about navi (`? to ask
  why`, `· navi is done with ?x: ? shows its answer`) the leading `·` and
  each `?` that asks it, the rest dim.
- NSH-92: `NEOSH_THEME=<name>` chooses the palette, at once when set at
  the prompt; a name neosh does not know is ocean. `NEOSH_THEME=ansi`
  draws with the terminal's own 16 colours instead, as neosh did before
  its palettes. Setup's colours step lists the palettes and `ansi` by
  number, each shown as a line of the prompt drawn in it (NSH-112), Enter keeping
  an earlier setup's (else ocean); one other than ocean is written as
  `NEOSH_THEME=<name>` (NSH-50). `neosh --setup --theme <name>` chooses
  it without questions, keeping the rest of the block; a name that is
  not a palette says so, naming them, and exits 2.
- NSH-93: neosh's own prompt, as its starship config draws it (NSH-106), is two lines: on the first, the directory and
  branch on the left, and on the right (at the terminal's edge) a failed
  status `✘ 101`, the time taken `⏱ 12s`, `user@host` and the time
  `03:02:41 PM`, each shown only when there is one; on the second, `❯ `,
  in the ok colour after a success and the error's after a failure. Each
  side is one chain of pills in the parts' colours, the text dark (the
  directory bold; the time taken light on grey). `NEOSH_PROMPT_STYLE`
  draws them: `round`, a Nerd Font's round caps at the chain's ends
  (U+E0B6, U+E0B4) and arrows between (U+E0B0 on the left, U+E0B2 on the
  right); `square`, blocks side by side with no symbols; `text`,
  coloured text with no pills. Unset, it is `round` in Ghostty
  (`TERM_PROGRAM=ghostty`, which draws the symbols itself) and `square`
  elsewhere; setup writes `NEOSH_PROMPT_STYLE=round` when it knows a
  Nerd Font is in use: Ghostty seen inside tmux, Terminal's font set to
  one (asked when one is installed, NSH-84), or a terminal profile written
  with one (NSH-94). When the terminal is too narrow for both sides, the
  right is left out (amended by NSH-105: it no longer drops parts one at
  a time). Once a line is entered, the prompt it was typed at
  is drawn again as its last line alone (`❯ cargo build`), with no right
  side, as powerlevel10k's transient prompt.
- NSH-112: Setup's colours step draws each palette's row with starship
  and that palette's config (NSH-106), all at once and two seconds at
  most: the prompt's first line and its right side, in the directory
  setup runs in. Without starship, each row is NSH-110's line.
- NSH-94: After the palette, setup offers the terminal the same colours,
  in Terminal.app, iTerm2 or Ghostty: `TERM_PROGRAM`, or inside tmux,
  which hides it, the terminal tmux's client is (`client_termtype`),
  else `LC_TERMINAL` or the app that started tmux (`__CFBundleIdentifier`).
  It says what it would change and asks `[Y/n]` (`--yes` takes it):
  Terminal gets a profile named neosh, opened from a `.terminal` file (a
  window opens with it) and made the default and startup profile
  (`osascript`); iTerm2 a Dynamic Profile named neosh in
  `~/Library/Application Support/iTerm2/DynamicProfiles/neosh.json`,
  chosen in its settings; Ghostty the theme
  `~/.config/ghostty/themes/neosh`, with the line to add to its config
  (`theme = neosh`). The profile has the palette's background, text,
  cursor (navi's colour), selection and 16 colours (black, the error,
  ok, string, time, navi, directory and text colours, then each a fifth
  of the way to white, bright black the dim), and in Terminal and iTerm2
  the Nerd Font when one is installed. No leaves the terminal as it is.

## The terminal

- NSH-18: An interactive neosh tells the terminal, unless `TERM` is unset or
  `dumb`: the title is the directory while it waits and the command while
  one runs; the directory is reported (OSC 7), so Terminal, iTerm and others
  open a new tab there; and in VS Code's terminal, commands are marked with
  their status as its shell integration expects.

- NSH-88: `set -o vi` edits the line as vi does, from the next prompt:
  each line starts in insert mode, Esc goes to normal mode (`0`, `w`, `cw`,
  `dd`, `x`, `p`, `u`, …) and Enter runs it there too. Insert mode keeps
  emacs mode's keys, so `bind -x` (fzf's ^R), Tab completion, ^A and ^E
  work while inserting. `bind` in `~/.neoshrc` binds (NSH-113). The cursor is a bar while inserting and a block in normal
  mode, and the terminal's own while a command runs. `set -o emacs` goes
  back; each of the two turns the other off, as in bash. Put `set -o vi`
  in `~/.neoshrc` to start that way.
- NSH-89: In vi mode (NSH-88), ^E, in insert or normal mode, opens the line
  in `$VISUAL`, else `$EDITOR`, else `vi`, as zsh users bind
  `edit-command-line`: in a `.sh` file, run as the shell would run it (found
  on its `PATH`, with its exported variables, in its directory, words after
  the first its arguments). What is saved comes back as the line, to change
  or run with Enter. A ^E bound to something else is left so. In emacs mode
  ^E stays the end of the line. bash's `edit-and-execute-command` (and
  `vi-edit-and-execute-command`), bound with `bind`, edits the same way and
  runs what is saved at once.

## Plugins

- NSH-66: `plugins=(…)` in `~/.neoshrc` names what to load, in order, once
  the rc has run: an interactive neosh only, as the rc is. Each entry is
  one of:
  - a plugin known by a short name (`z`, `fzf`, NSH-69);
  - a path (`~/x`, `/x`, `./x`): a `.sh` or `.bash` file, or a folder,
    whose `<folder>.plugin.sh`, `<folder>.plugin.bash`, `plugin.sh`,
    `init.sh` or `<folder>.sh` is sourced;
  - a git repo: `owner/repo` for GitHub, or a URL (`https://…`, `git@…`,
    `file://…`).
  A name loaded twice loads once. `plugins` may also be one word.
- NSH-67: A repo is cloned (shallow) into `~/.neosh/plugins/<owner>/<repo>`
  the first time it is named, with a line saying so; it is then sourced
  as a folder is (NSH-66). It is never fetched again at start: `plugin
  update` pulls every cloned one. A clone that fails says so in a line and
  the shell starts without it.
- NSH-68: A plugin that cannot load (no such built-in name, no such path,
  a folder with no file to source, an error while sourcing) is said in one
  line naming the entry; the others still load and the shell starts.
  `plugin list` shows each loaded plugin and where it came from; `plugin`
  alone says how to use it.
- NSH-69: Short names neosh knows, each a repo cloned as NSH-67 says or
  a program (NSH-113): `z` is rupa/z (github.com/rupa/z), installed and
  run as it is, so `z` is that `z`: it records directories in `~/.z` and
  `z <words>` goes to the best match. `fzf` is the program
  (github.com/junegunn/fzf). A short name not known says so (NSH-68),
  naming the ones that are.
- NSH-70: (Struck: z built into neosh; it is rupa/z's own, NSH-69.)
- NSH-113: `fzf` in `plugins` loads fzf's own bash keys (`eval "$(fzf
  --bash)"`): ^R searches history, ^T pastes a path, Alt-C goes to a
  folder, in emacs mode and in vi's insert and normal modes (NSH-88).
  fzf not on `PATH`, or older than 0.48 (no `--bash`), is installed by
  the installer (NSH-132), with a line saying so; when that fails, a line
  says why and how to try again, and the shell starts without it. When `rg` is installed, and only for
  those not already set, `FZF_DEFAULT_COMMAND='rg --files'` and
  `FZF_DEFAULT_OPTS='-m --height 50% --border'` are exported first.
  Alt-C, a readline macro in fzf's script, is bound to a command that
  goes to the folder at once, as zsh's does, so it is not left in
  history; the same for `eval "$(fzf --bash)"` in `~/.neoshrc`. The line
  editor exists before the startup files run, so `bind` in them binds.
- NSH-114: A command bound to a key (`bind -x`) runs as in bash: it gets
  `READLINE_LINE` and `READLINE_POINT` even for an empty line (`''` and
  0); a `READLINE_POINT` it sets is read as bash reads a number (fzf's
  `0x7fffffff`, the end) and kept within the line; `$?` after it is what
  it was before; and `fc -l` in it lists history to the newest line, as
  no line typed is running (brush's leaves the newest out). So fzf's ^R
  finds the newest command, at the first prompt too.
- NSH-71: An alias runs as bash runs it: its text is put in place of the
  word before the line is parsed, so a redirect, pipe, quote or `;` in it
  works (`alias z='_z 2>&1'`), only an unquoted word where a command goes
  is one, and an alias defined on a line counts from the next command.
  `alias` and `type` show it as an alias. (Fixed in brush, in neosh's fork;
  brush split an alias's text at spaces.)

## Completion

- NSH-95: An interactive neosh loads bash-completion (v2) once the rc and
  plugins have run, when it is installed: Homebrew's
  (`$HOMEBREW_PREFIX`, `/opt/homebrew`, `/usr/local`, Linuxbrew) or the
  system's (`/usr/share/bash-completion`). It is not loaded twice (an rc
  that sourced it keeps its own). The files programs install in
  `<prefix>/etc/bash_completion.d` and `/etc/bash_completion.d` load at
  the first Tab on the command they are named for, the others at start,
  so starting stays quick; Apple's git completion (Command Line Tools,
  Xcode) loads at the first Tab on `git` when nothing else completes it.
  A `complete` the rc or a plugin made is kept. Setup installs
  bash-completion@2 by Homebrew when it is missing, without asking, as it
  installs starship (NSH-85); without Homebrew the installer only says
  how (it needs sudo, NSH-130).
- NSH-96: For a command carapace knows (`carapace --list`), Tab asks
  carapace first (`carapace <cmd> export …`): for the word's folder, flag
  (`-`, `--`) or part after `=`, `:`, `,` or `@`, so NSH-98 can match
  inside it, then for the word itself. When carapace gives nothing that
  matches, or is not installed, or the word is quoted or after a
  redirect, Tab completes as bash would (bash-completion's or the rc's
  `complete`, else files). Setup installs carapace by the installer when
  it is missing, without asking, as NSH-95 (NSH-132).
- NSH-97: The menu shows what each of carapace's candidates is beside it
  (a subcommand's or flag's description, a branch's last commit), dim,
  in one column, as zsh's menu does.
- NSH-98: Tab matches as zsh's `matcher-list` does: a word in lower case
  matches in any case (`cd dow` finds `Downloads`), a word with a capital
  only as typed. When nothing starts with the word, a candidate with the
  word inside its name, then with its letters in order (`cd dl` finds
  `Downloads`), is offered; the best first: those where the letters sit
  closest. This holds for files and folders (in the word's folder),
  commands, flags (`ls --colr` finds `--color`), and bash-completion's and
  carapace's candidates. The characters matched are marked in the menu.
  A word written from `~/` stays so.
- NSH-126: The dim hint after the cursor is zsh-autosuggestions' with
  `ZSH_AUTOSUGGEST_STRATEGY=(history completion)`: the newest history line
  starting with what is typed; when there is none, and the cursor is at
  the line's end, the rest of the last word when only one name starts
  with it, or the longer start all such names share (as Tab's first
  stage, NSH-98: in any case when typed in lower case). The names come
  from neosh's own quick completer, never brush's completion,
  bash-completion, `complete` or carapace: for the first word, commands
  (PATH's programs, builtins, functions, aliases); for others, the files
  and folders in the word's folder (relative, absolute or from `~/`),
  folders with a `/`, hidden ones only for a word starting with `.`.
  Folder listings are kept until the folder's modification time changes;
  PATH's folders and the current one are read ahead at start. The disk is
  only read on a worker, waited on for 5ms; past that there is no
  completion hint for that keystroke, though the read goes on and is kept
  for the next one; a folder that took over 200ms is not read again in that
  session, so a keystroke never waits on a slow or network folder. → takes it, as it takes history's. A line for navi gets
  no completion hint. `NEOSH_SUGGEST=history` hints from history only,
  `off` not at all.
- NSH-99: `NEOSH_COMPLETION` in the environment or the rc: `bash` leaves
  carapace out (NSH-96, NSH-97), `off` bash-completion too (NSH-95); NSH-98
  holds either way. carapace is given up after half a second, so Tab
  never waits longer for it.

## Open

- Asking in one terminal about another (a dev server in another tab), and
  seeing what a full-screen program shows: not in the first version of
  NSH-34 to NSH-46.
- When the remote shell of an `ssh` is a neosh too, an entry for each
  remote command under the `ssh` one: not in the first version.
- Where brush is not bash yet (NSH-3), found by running both: `select`
  does not parse; `shopt -s globstar` makes `**/x` name paths that are not
  there; `coproc` can stop neosh with a bad file descriptor; `dirs` shows
  `/private/tmp` for `/tmp`; jobs in the background keep running when the
  terminal closes, where bash sends them a hangup; a job started with `&`
  is said as `[1]+ <pid unknown>` and, brought back with `fg`, ^C does not
  stop it; `bg` does not say the job it resumed. These are brush's to fix.
- Where brush's completion is not bash's (NSH-95): `complete -A hostname`
  gives this host's name only, not `/etc/hosts`'s; `-A helptopic` gives
  builtins only; `-o bashdefault` does nothing; `compgen -c` and `-A
  function` give every function whatever the word (neosh keeps those
  starting with it); file completion writes `~` out as the home folder
  (neosh writes it back). These are brush's to fix.
