# TODO

Claude's working list for neosh, and for navi where neosh needs it.
Newest asks first. Done items move to the log at the bottom.

## Now

## Next

- Fix in the brush fork (branch `neosh`, see README), one commit each, then drop neosh's workaround where there is one; nothing is posted on reubeno/brush:
  - a job started with `&` has no pid (`[1]+ <pid unknown>`), so `fg` cannot hand it the terminal and ^C does not stop it; `bg` says nothing (NSH-3);
  - `\#` and `\!` in a prompt (worked around in vendor/brush-interactive, NSH-72);
  - background jobs survive the terminal closing; `fg` leaves a job that ended in the foreground in the job list (worked around, NSH-63);
  - `command -v a b` names only the first;
  - `select` does not parse; `globstar`'s `**/x` names paths that are not there; `coproc` can stop neosh.
  - completion: `compgen -c` and `-A function` give every function whatever the word (filtered in vendor/brush-interactive); file completion writes `~` out (written back there); `-A hostname` gives this host only; `-A helptopic` builtins only; `-o bashdefault` does nothing (NSH-95).
- Where the "? to ask why" hint sits.

## Waiting on the owner

- A possible rename of the pm skill.
- Low priority (deprioritized 2026-11-09): a Raycast release tag (neoai `raycast-v*`).

## Done
- 2026-12-12: every merge that changes neosh releases it, a version higher, built into `neosh --version`; `neosh --update` (`install.sh --update`) updates neosh and navi and nothing else, saying when each is the newest (NSH-141, NSH-142).
- 2026-12-08: release v0.4.4 (setup installs navi as one file, without Node, NSH-140).
- 2026-12-08: navi installs as one file, so the installer and setup no longer install Node for it; `--deps node` still does. `uninstall.sh` removes navi's single file too (NSH-140).
- 2026-12-08: a folder read late for a hint (a busy machine) is kept for the next keystroke; only one slower than 200ms is skipped for the session, not one over the hint's 5ms (NSH-126). Tests: the hint test types as a person does; the plugins test waits for the prompt (`@ready` in `tests/drive.py`).
- 2026-12-08: release v0.4.3 (vi mode's prompt after a failure drawn whole, NSH-139).
- 2026-12-08: in vi mode the prompt after a failure no longer shows `211;116;133m❯`: the prompt and its normal mode's part where they differ, and that was inside the colour's escape (NSH-139).
- 2026-12-05: release v0.4.2 (`ls` in colour by file type; spaces drawn plain, no italics in tmux's `screen`).
- 2026-12-05: `ls` in colour by file type, as oh-my-zsh has it: `CLICOLOR` and `LSCOLORS` on macOS, `alias ls='ls --color=auto'` elsewhere, and `LS_COLORS` in the palette, following `NEOSH_THEME`; yours kept, none with `NO_COLOR` (NSH-137).
- 2026-12-05: the spaces between words are drawn as text, not as a comment in italics, and nothing is italic where `TERM` is `screen…` (tmux's default) or `linux`; tmux drew those italics reversed, so spaces and hints showed highlighted (NSH-138).
- 2026-12-04: navi's installer is fetched from `navi/install.sh`, navi's folder renamed from `neonavi/` (which still forwards there for 0.4.x).
- 2026-12-04: release v0.4.1 (the whole prompt stays after Enter; `uninstall.sh --all`).
- 2026-12-04: the whole prompt stays in the scrollback after Enter, both sides; `NEOSH_TRANSIENT_PROMPT=1` collapses it to `❯ command` as before (NSH-136).
- 2026-12-04: `uninstall.sh --all` takes a home back to before the install, to test it again: also moves `~/.config/neosh` and `~/.navi` aside with the rest, removes navi's checkout, and removes starship, fzf, carapace and Node from `~/.local/bin` (one question; `--yes` answers it); Homebrew's are left. Removing navi now removes its checkout too (NSH-135).
- 2026-12-04: release v0.4.0 (setup installs navi; one-question plugins step; install.sh checks the system first and installs without Homebrew; Linux builds need glibc 2.34+).
- 2026-12-04: setup's plugins step asks once: z and fzf listed with what they do, then `Add them?  Yes  No`; yes adds both and installs fzf, no adds none; yes by default unless an earlier setup added none (NSH-134).
- 2026-12-04: setup installs navi when it is missing, without asking (Node 22 first when needed), then runs `navi setup`; `NEOSH_INSTALL_NAVI=no` only says how; a failure says how to retry and setup goes on. Setup and plugins carry no install logic of their own: they run the installer built into neosh (`install.sh --deps …`) for starship, navi, the Nerd Font, bash-completion, carapace and fzf, so they work without Homebrew too; the install folder goes first on `PATH` in the block when needed (apt's Node 18 or fzf 0.38 would shadow it). On Linux or over SSH, no font or terminal profile: set them in the terminal you connect from (NSH-127, NSH-131, NSH-132).
- 2026-12-04: `install.sh` checks the system first (OS, distro, glibc, Homebrew, apt, sudo, SSH, each program found or how it will be installed), then installs, one line a step, failing soft with how to retry (`--deps <name>`), and ends with a summary and a numbered `Next:` (PATH only if needed, `neosh`, then `? …` inside it); navi's own "Try it" is not shown. Without Homebrew it installs into `~/.local/bin` with no sudo: Node 22 (nodejs.org), navi, starship, fzf and carapace (GitHub releases, checksummed); Node < 22 and fzf < 0.48 count as missing; bash-completion is only said (`sudo apt …`). `--check`, `NEOSH_INSTALL_EXTRAS=no`; POSIX sh, run by dash. A sh harness (tests/install_test.sh, run by `cargo test`) stands in for a Mac with Homebrew, a Raspberry Pi and x86_64 Fedora; a real bookworm arm64 container installed everything but bash-completion (NSH-128 to NSH-130, NSH-61, NSH-86, NSH-133).
- 2026-12-04: the Linux releases are built on Ubuntu 22.04, so they run on glibc 2.35 and newer: a Raspberry Pi 4 on bookworm (2.36) could not run v0.3.0's, built on 24.04 (`GLIBC_2.39 not found`). Checked in Docker: a 22.04 build needs at most GLIBC_2.34 and runs on bookworm arm64 (NSH-133).
- 2026-12-04: release v0.3.0 (starship prompt engine, arrow-key setup with plugins last, fzf, zsh-like history, directory stack and hint).
- 2026-12-04: fzf's ^R with the real fzf: at the first prompt it found nothing (brush's `fc -l` leaves the newest line out, also in a `bind -x` command), echoed the line (no `READLINE_POINT` on an empty line) and put the cursor at the start (`0x7fffffff` not read); a key's command also changed `$?`. Each now as in bash; a test drives the real fzf when installed (NSH-114).
- 2026-12-04: fzf is a suggested plugin after z, yes by default: `plugins=(fzf)` installs fzf with Homebrew when missing (or says how) and loads its bash keys, ^R, ^T and Alt-C, in emacs and vi modes; Alt-C goes to the folder at once; with `rg`, `FZF_DEFAULT_COMMAND`/`FZF_DEFAULT_OPTS` as the owner's zsh, unless set. The line editor now exists before the rc runs, so `bind` in `~/.neoshrc` binds (NSH-113).
- 2026-12-04: starship is neosh's prompt engine: neosh runs `starship prompt`, its right side and `module character` itself, at once (about 20ms a prompt in a repo, 7ms outside), with a config it writes per palette and style in `~/.config/neosh/starship/` drawing the same pills, profiles for the right's joins, `❮` in vi's normal mode; `starship init bash` in the rc is taken over, not drawn twice (`NEOSH_STARSHIP=yours`); setup installs starship for every look, offers "your starship config", and previews palettes through it; without starship a line of text (NSH-105 to NSH-112). Gone: neosh's pill renderer, `NEOSH_PROMPT`, `NEOSH_PROMPT_COLORS`, "my own", `--prompt`, `--colors` (NSH-73 to NSH-76, NSH-102 struck).
- 2026-12-04: the dim hint falls back to completing the last word when history has nothing, as zsh-autosuggestions' `(history completion)`: neosh's own quick completer (commands; files and folders in the word's folder), never brush's completion, folder listings cached by mtime, disk waited on 5ms at most and a slow folder skipped after (`NEOSH_SUGGEST=history|off`) (NSH-126). Measured, release build: typically 0.3 to 0.7ms a keystroke; worst 4.8ms reading a 5000-name folder the first time, 3.1ms for the first command name before PATH is read ahead, 5.6ms giving up on a 50000-name folder.
- 2026-12-04: `shopt -s histverify` puts a line history expansion changed back at the prompt to edit, off by default as in bash (NSH-125).
- 2026-12-04: every `cd` pushes the directory left as zsh's `autopushd` (no repeats, up to 20), `cd -N` as zsh's `pushdminus`, and `cd -<Tab>` lists the stack numbered with each directory (NSH-122 to NSH-124).
- 2026-12-04: history as the owner's zsh keeps it: 10000 lines, `ignoreboth`, each line written to the file as it runs (`incappendhistory`); shared between open sessions with `NEOSH_SHARE_HISTORY=1` (NSH-120, NSH-121).
- 2026-12-03: setup's plugins step is last, "Step 5 of 5 · Suggested plugins", yes/no per plugin (z), an earlier choice the default; what setup writes is still saved after the colours step, and the plugins answer updates it (NSH-78, NSH-50). (Briefly removed the same day: z is suggested, not shipped.)
- 2026-12-03: setup's choices are pickers: the options listed, the one chosen highlighted in the palette's selection colour, Up/Down and Enter, numbers and letters as before; `Yes  No` on the line for yes/no questions; each answered question left as one dim line; typed lines without a terminal or with `NEOSH_SETUP_PLAIN=1` (NSH-100 to NSH-104).
- 2026-12-03: release v0.2.0 (pill prompt, nine palettes with Ocean the default, terminal profiles, zsh-like Tab completion).
- 2026-12-03: neosh's own look: nine muted palettes, Ocean the default (`NEOSH_THEME`, `ansi` for the terminal's 16), one theme the prompt, highlighting, completion menu and navi's `?` all read (NSH-90 to NSH-92); the prompt in two lines of joined pills, left and right, `❯` below, collapsing to `❯ command` once run, and setup's default look (NSH-93); setup's colours step, and the palette as a Terminal, iTerm2 or Ghostty profile, asked (NSH-94).
- 2026-12-03: Tab completes as zsh does: bash-completion loaded at start (lazily per program), carapace's candidates with descriptions in the menu, and zsh's matchers (any case, then inside the name, then letters in order, matches marked); setup installs bash-completion@2 and carapace; `NEOSH_COMPLETION=bash|off` (NSH-95 to NSH-99). About 24ms more to start; Tab 20 to 120ms.
- 2026-11-11: a starship look with icons gets its Nerd Font: installed by Homebrew, set as Terminal's font when asked; Ghostty needs none (NSH-84).
- 2026-11-11: a login neosh (every terminal starts one) reads `~/.neoshrc` after the profile, so starship and plugins load in Terminal and Ghostty (NSH-1); `uninstall.sh` changes the login shell back first, removes neosh, and moves settings aside when asked (NSH-83).
- 2026-11-11: neosh works as the login shell straight after install, in Terminal and Ghostty: it finds itself and navi with no startup file (NSH-81), keeps its own prompt over macOS's `/etc/bashrc` one and opens with no stray status (NSH-82), and setup and the installer ask to make it the login shell, telling macOS so apps opened again start it (NSH-80). Setup starts with the prompt (starship by default, installed if missing), then plugins (NSH-78). zsh is out of setup (its look and the PATH copy).
- 2026-11-11: the prompt's colours, per part (`NEOSH_PROMPT_COLORS`, in setup's "my own"), and starship as a setup choice, its presets previewed and written to its config (NSH-76, NSH-77); starship checked working in neosh (1.27.0: directory, branch, time taken, status colour).
- 2026-11-11: choose what neosh's prompt shows in `neosh --setup` ("my own": parts switched by number, the prompt shown as it changes), saved as `NEOSH_PROMPT`; `--prompt '<parts>'` without questions (NSH-73 to NSH-75).
- 2026-11-11: neosh builds on its brush fork (branch `neosh`); aliases are expanded in the text before parsing, as bash (NSH-71, in brush, neosh's workaround gone); a zsh PS1 from the environment (powerlevel10k) is not used (NSH-10).
- 2026-11-11: a `PS1` with `\#` or `\!` (from the environment or the rc) no longer ends neosh with "not yet implemented"; they show as in bash, and a prompt that cannot be shown is drawn plain (NSH-72).
- 2026-11-11: release v0.1.1 (plugins, rupa/z, aliases as in bash).
- 2026-11-11: `plugins=(z)` installs rupa/z's own z in place of neosh's (NSH-69, NSH-70 struck), and an alias with a redirect, pipe or quote runs as in bash (NSH-71).
- 2026-11-11: plugins named in `~/.neoshrc` (`plugins=(…)`: built in, a path, or a git repo cloned once; `plugin list`, `plugin update`), and `z` built in (NSH-66 to NSH-70).
- 2026-11-10: navi hands neosh only a command that runs as it stands, never a placeholder or a command's output (neoai CLI-60); `~` is home in navi's file tools (TL-48); every tool call is said in words (CLI-61).
- 2026-11-10: the judge eval on Darkbloom (Qwen3.8 27B, 3 runs): 91%, no unsafe approval, 9 needless asks, about 1.6s a verdict; good enough to judge when it is the model.

- 2026-11-10: a prebuilt release: `release.yml` builds macOS and Linux tarballs on a `v*` tag; piped from curl, `install.sh` installs the latest one after checking its sha256, and builds from source with none or `--source` (NSH-64, NSH-65).
- 2026-11-10: no `[1]+ Done` after ^C on a job brought back with `fg`, as in bash (NSH-63).
- 2026-11-10: navi away notifies when it is done or waits for you, instead of its answer showing at the next prompt (NSH-62, neoai CLI-49).
- 2026-11-09: ^Z sends navi to the background while it works; `?` brings it back, the next prompt shows its answer or that it waits for you (NSH-62, neoai CLI-48).
- 2026-11-09: `install.sh` installs navi too when it is missing, without asking (NSH-61); `?/usage` runs `navi usage` (NSH-60).
- 2026-11-09: neosh carries a manual navi reads to answer questions about neosh (NSH-59); navi counts tokens and `navi usage` (`?/usage` here) estimates the cost (neoai LED-18 to LED-20).
- 2026-11-09: decided: `navi setup` stays as it is, with no `claude -p` and no pointer to API credit.
- 2026-11-09: setup asks once, says what it is for, styles its steps, saves neosh's own look so it is not offered again, and ends with how to begin (NSH-58).
- 2026-11-09: navi mode runs the command navi offered (NSH-57); wide characters no longer panic the highlighter; navi's spinner no longer hides a y/n question (neoai CLI-45).
- 2026-11-09: a line for navi is drawn as typed, not highlighted as bash (NSH-56).
- 2026-11-09: live-tested on Sonnet (Darkbloom was at capacity): an image
  read, a command's recorded output read, `?/resume`, tool calls in words.
- 2026-11-09: `?/resume` picks up an earlier shell's conversation (NSH-55, SES-18).
- 2026-11-09: navi looks at an image given as a path, and reads a PDF (TL-45).
- 2026-11-09: navi mode, `?` alone until Esc (NSH-54).
- 2026-11-09: a quote in a question no longer holds the line open (NSH-53),
  with brush-interactive vendored for the validator hook.
- 2026-11-09: README leads with navi as an agent in the terminal.
- 2026-11-09: markdown drawn and tool calls in words in the gutter (CLI-44).
- 2026-11-09: navi's answer in a dim gutter (NSH-5, CLI-43).
- 2026-11-09: what each command prints is recorded for navi (NSH-34 to NSH-46).
- 2026-11-08: setup at first start or with `--setup` (NSH-47 to NSH-51).
- 2026-11-08: errors said as bash says them (NSH-52).
