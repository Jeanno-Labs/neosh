//! neosh end to end on a terminal: a pseudo-terminal from `drive.py`, a
//! home of its own, and a stand-in navi that logs what it was given.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Logs its arguments, directory, what it was told and what was piped in; a
/// prompt asking for a suggestion hands one back (CLI-41).
const STAND_IN: &str = r#"#!/bin/sh
[ "$1" = sessions ] && { cat "$HOME/sessions.json" 2>/dev/null; exit 0; }
[ "$1" = usage ] && { echo "USAGE GIVEN: $*"; exit 0; }
{ echo "ARGS: $*"; echo "PWD: $PWD"; printf 'RECENT: %s\n' "$NAVI_RECENT"; echo "INDEX: $NAVI_SHELL_INDEX"; [ -t 0 ] || echo "STDIN: $(cat)"; echo ---; } >> "$HOME/navi.log"
[ -n "$NAVI_SHELL_INDEX" ] && rm -rf "$HOME/rec" && cp -R "$(dirname "$NAVI_SHELL_INDEX")" "$HOME/rec"
case "$*" in *suggest*) echo 'echo suggested-ran' > "$NAVI_COMMAND_FILE" ;; esac
case "$*" in *slow*) sleep 6; [ -e "$NAVI_AWAY_FILE" ] && echo "AWAY AT THE END" >> "$HOME/navi.log" ;; esac
case "$*" in *confirm*) sleep 2; printf '\033]6974;Q\007run? [y/N] '; read a; printf '\033]6974;A\007'; echo "got $a" ;; esac
case "$*" in *judged*) printf '\033]6974;Q\007run? [y/N] \033]6974;A\007allowed\n'; sleep 3 ;; esac
echo "navi says hi"
case "$*" in *"cannot answer"*) exit 3 ;; esac
"#;

/// NSH-105: a stand-in starship that logs how it was asked: the left is the
/// directory then `❯` on a line of its own, the right `✘ N` on a failure then
/// `u@h`, and the character `❯`, coloured after a failure, or `❮` in vi's
/// normal mode, its colour's escape starting as the failure's does.
const STARSHIP: &str = r#"#!/bin/sh
echo "$*|$STARSHIP_SHELL|$STARSHIP_CONFIG" >> "$HOME/starship.log"
status=0; keymap=; kind=left
for a; do case "$a" in --status=*) status=${a#--status=} ;; --keymap=*) keymap=${a#--keymap=} ;; --right|--profile) kind=right ;; character) kind=char ;; init) kind=init ;; esac; done
case $kind in
char) if [ "$keymap" = vicmd ]; then printf '\[\033[1;38;2;1;2;3m\]❮\[\033[0m\] '; elif [ "$status" != 0 ]; then printf '\[\033[1;38;2;211;116;133m\]❯\[\033[0m\] '; else printf '❯ '; fi ;;
init) printf '%s\n' 'starship_precmd() { echo PRECMD >> "$HOME/starship.log"; }' 'STARSHIP_PROMPT_COMMAND=$PROMPT_COMMAND; PROMPT_COMMAND=starship_precmd' 'PS1='"'"'$(starship prompt)'"'"'' ;;
right) [ "$status" != 0 ] && printf '✘ %s ' "$status"; printf 'u@h' ;;
left) printf ' %s \n' "${PWD##*/}"; if [ "$status" != 0 ]; then printf '\[\033[1;38;2;211;116;133m\]❯\[\033[0m\] '; else printf '❯ '; fi ;;
esac
"#;

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let home = std::env::temp_dir().join(format!("neosh-e2e-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("bin")).unwrap();
        std::fs::create_dir_all(home.join("work")).unwrap();
        let navi = home.join("bin/navi");
        std::fs::write(&navi, STAND_IN).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&navi, std::fs::Permissions::from_mode(0o755)).unwrap();
        // NSH-132: no network: the installer's downloads fail, logged.
        let curl = home.join("bin/curl");
        std::fs::write(&curl, "#!/bin/sh\necho \"CURL: $*\" >> \"$HOME/navi.log\"\nexit 7\n").unwrap();
        std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
        // So neosh does not offer setup (NSH-47); the tests of setup take it out.
        std::fs::write(home.join(".neoshrc"), "").unwrap();
        Home(home)
    }

    /// With the stand-in starship on `PATH`.
    fn starship(self) -> Home {
        let bin = self.0.join("bin/starship");
        std::fs::write(&bin, STARSHIP).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        self
    }

    /// How starship was asked, one line a run: its arguments, its shell and config.
    fn starship_log(&self) -> String {
        std::fs::read_to_string(self.0.join("starship.log")).unwrap_or_default()
    }

    /// What the screen showed for these lines, typed into a fresh neosh.
    fn run(&self, lines: &[&str], env: &[(&str, &str)]) -> String {
        self.run_as(env!("CARGO_BIN_EXE_neosh"), lines, env)
    }

    /// As a terminal starts a login shell: named `-neosh`.
    fn run_login(&self, lines: &[&str], env: &[(&str, &str)]) -> String {
        let wrapper = self.0.join("as-login");
        std::fs::write(&wrapper, format!("#!/bin/bash\nexec -a -neosh {} \"$@\"\n", env!("CARGO_BIN_EXE_neosh"))).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
        self.run_as(&wrapper.display().to_string(), lines, env)
    }

    fn run_as(&self, program: &str, lines: &[&str], env: &[(&str, &str)]) -> String {
        let driver = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/drive.py");
        let out = Command::new("python3")
            .arg("-I")
            .arg(driver)
            .arg(program)
            .args(lines)
            .current_dir(self.0.join("work"))
            .env_clear()
            .env("HOME", &self.0)
            .env("PATH", format!("{}:/usr/bin:/bin", self.0.join("bin").display()))
            .env("TERM", "xterm-256color")
            .envs(env.iter().copied())
            .output()
            .expect("python3 to drive neosh");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.0.join("navi.log")).unwrap_or_default()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// NSH-4 to NSH-7, NSH-17, NSH-19
#[test]
fn a_sentence_and_a_question_reach_navi_with_what_was_run() {
    let home = Home::new("ask");
    let screen = home.run(&["false", "why did that fail", "? and now", "gti status", "exit"], &[("NEOSH_ASK", "sentences")]);
    let log = home.log();
    assert!(log.contains("-p why did that fail"), "{log}");
    assert!(log.contains("-p and now"), "{log}");
    assert!(log.contains("RECENT: ~/work $ false (exit 1, printed nothing)"), "{log}");
    let work = std::fs::canonicalize(home.0.join("work")).unwrap();
    assert!(log.contains(&format!("PWD: {}", work.display())), "{log}");
    // One conversation: both asked in the same session.
    let sessions: Vec<&str> = log.lines().filter(|l| l.starts_with("ARGS:")).map(|l| l.split_whitespace().nth(3).unwrap()).collect();
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[0], sessions[1]);
    assert!(sessions[0].starts_with("neosh-"));
    // Said once, for the sentence only; a typo is still a typo.
    assert_eq!(screen.matches("a sentence goes to navi").count(), 1, "{screen}");
    assert!(screen.contains("gti: command not found"), "{screen}");
}

// NSH-4, NSH-23
#[test]
fn a_sentence_runs_as_a_command_then_waits_as_a_question() {
    let home = Home::new("marked");
    let screen = home.run(&["why did that fail", "", "?how about now", "exit"], &[]);
    assert!(screen.contains("why: command not found"), "{screen}");
    assert!(screen.contains("❯ ?why did that fail"), "{screen}");
    let log = home.log();
    assert_eq!(log.matches("ARGS:").count(), 2, "{log}");
    assert!(log.contains("-p how about now"), "{log}");
    assert!(log.contains("-p why did that fail"), "{log}");
    assert!(log.contains("RECENT: ~/work $ why did that fail (exit 127, printed 1 line: "), "{log}");
    assert!(!screen.contains("a sentence goes to navi"), "{screen}");
}

// NSH-23, NSH-17, NSH-9
#[test]
fn the_offered_question_can_be_cleared_and_nothing_is_sent() {
    let home = Home::new("cleared");
    let screen = home.run(&["show me the files", "\u{15}true", "?", "@esc", "NEOSH_ASK=off", "show me the files", "? hi", "exit"], &[]);
    assert!(screen.contains("navi mode: each line goes to navi"), "{screen}");
    assert_eq!(screen.matches("show: command not found").count(), 2, "{screen}");
    assert_eq!(home.log(), "");
}

// NSH-11
#[test]
fn the_command_navi_suggests_waits_at_the_prompt() {
    let home = Home::new("suggest");
    let screen = home.run(&["? suggest something", "", "exit"], &[]);
    assert!(screen.lines().any(|l| l.trim() == "suggested-ran"), "{screen}");
}

// NSH-16, NSH-8
#[test]
fn output_piped_to_a_question_reaches_navi_and_history_keeps_the_line() {
    let home = Home::new("piped");
    let screen = home.run(&["ls missing-folder | ? why", "history", "exit"], &[]);
    let log = home.log();
    assert!(log.contains("-a - -p why"), "{log}");
    assert!(log.contains("STDIN: ls: missing-folder"), "{log}");
    assert!(screen.contains("  ls missing-folder | ? why"), "{screen}");
}

// NSH-12, NSH-13
#[test]
fn the_prompt_shows_the_branch_and_history_outlives_the_session() {
    let home = Home::new("prompt");
    std::fs::create_dir_all(home.0.join("work/.git")).unwrap();
    std::fs::write(home.0.join("work/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
    // NSH-110: with no starship, a line of text.
    let screen = home.run(&["false", "echo from-the-first", "exit"], &[]);
    assert!(screen.contains("~/work main ❯ false") && screen.contains("~/work main ❯ echo from-the-first"), "{screen}");
    let again = home.run(&["history", "exit"], &[]);
    assert!(again.contains("echo from-the-first"), "{again}");
    assert!(home.0.join(".neosh_history").exists());
}

// NSH-105, NSH-106, NSH-107
#[test]
fn starship_draws_the_prompt_with_neosh_s_config() {
    let home = Home::new("starship").starship();
    let screen = home.run(&["set -o vi", "sleep 5; false", "@wait 5", "@esc", "@type i", "NEOSH_THEME=dusk", "exit"], &[]);
    // The right is starship's.
    assert!(screen.contains("✘ 1 u@h"), "{screen}");
    assert!(screen.contains("u@h\x1b8sleep 5; false"), "the whole prompt stays: {screen}");
    assert!(screen.contains("\n❮ "), "vi's normal mode: {screen}");
    // NSH-139: the prompt and its normal mode part at a character, not inside its colour's escape.
    assert!(!screen.contains("116;133m"), "{screen}");
    let log = home.starship_log();
    let config = home.0.join(".config/neosh/starship");
    // `sleep 5` takes 5 seconds and some: 5121ms on a busy CI machine.
    let slow = regex::Regex::new(r"prompt --profile right-failed-slow --terminal-width=120 --status=1 --jobs=0 --pipestatus=1 --cmd-duration=5\d{3}\b").unwrap();
    assert!(slow.is_match(&log), "{log}");
    assert!(log.contains(&format!("|bash|{}", config.join("ocean-256-square.toml").display())), "{log}");
    assert!(log.contains("module character --status=1 --keymap=vicmd|zsh|"), "{log}");
    // A palette changed at the prompt is the next prompt's.
    assert!(log.lines().last().unwrap().ends_with("dusk-256-square.toml"), "{log}");
    assert!(config.join("ocean-256-square.toml").exists() && config.join("dusk-256-square.toml").exists());
}

// NSH-93, NSH-136: a line run keeps its whole prompt, drawn again with it
// on Enter; with `NEOSH_TRANSIENT_PROMPT=1`, only starship's character.
#[test]
fn the_whole_prompt_stays_unless_a_transient_one_is_asked_for() {
    let home = Home::new("transient").starship();
    let typed = ["echo one", "echo two", "exit"];
    let kept = home.run(&typed, &[]);
    let short = home.run(&typed, &[("NEOSH_TRANSIENT_PROMPT", "1")]);
    assert!(kept.contains("u@h\x1b8echo one"), "{kept}");
    assert!(short.contains("❯ echo one") && !short.contains("u@h\x1b8echo one"), "{short}");
    assert_eq!(kept.matches(" work ").count(), 6, "{kept}");
    assert_eq!(short.matches(" work ").count(), 3, "{short}");
}

// NSH-108
#[test]
fn starship_init_in_the_rc_is_drawn_once_by_neosh() {
    let home = Home::new("starinit").starship();
    std::fs::write(home.0.join(".neoshrc"), "eval \"$(starship init bash)\"\n").unwrap();
    let screen = home.run(&["false", "echo pc=$PROMPT_COMMAND look=$NEOSH_STARSHIP", "exit"], &[]);
    assert!(screen.contains("pc= look=yours"), "{screen}");
    assert!(screen.contains("✘ 1 u@h"), "{screen}");
    let log = home.starship_log();
    assert!(!log.contains("PRECMD") && log.contains("prompt --right --terminal-width=120 --status=1"), "{log}");
    assert!(log.lines().filter(|l| l.contains("--right")).all(|l| l.ends_with("|bash|")), "its own config: {log}");
}

// NSH-5
#[test]
fn ctrl_c_stops_navi_and_never_the_shell() {
    let home = Home::new("interrupt");
    std::fs::write(home.0.join("bin/navi"), "#!/bin/sh\necho thinking\nsleep 30\necho never\n").unwrap();
    let screen = home.run(&["? a slow one", "\x03", "echo still-here", "? again", "\x03", "echo here-too", "exit"], &[]);
    assert!(screen.contains("still-here"), "{screen}");
    assert!(screen.contains("here-too"), "{screen}");
    assert!(!screen.contains("never"), "{screen}");
}

// NSH-3, NSH-6
#[test]
fn job_control_and_a_command_of_several_lines_work_through_neosh() {
    let home = Home::new("jobs");
    let screen = home.run(
        &["sleep 20", "@wait 1", "\x1a", "jobs", "fg", "@wait 1", "\x03", "for f in a b; do", "echo got-$f", "done", "? what ran", "exit"],
        &[],
    );
    assert!(screen.contains("Stopped\tsleep 20"), "{screen}");
    assert!(screen.contains("got-a") && screen.contains("got-b"), "{screen}");
    let log = home.log();
    assert!(log.contains("~/work $ for f in a b; do ↵ echo got-$f ↵ done (ok, printed 2 lines: "), "{log}");
}

// NSH-63
#[test]
fn a_job_brought_back_and_stopped_by_ctrl_c_is_not_reported_done() {
    let home = Home::new("fg-done");
    let screen = home.run(
        &["sleep 20", "@wait 1", "\x1a", "bg", "fg", "@wait 1", "\x03", "echo after-fg", "sleep 1 &", "@wait 2", "echo after-bg", "exit"],
        &[],
    );
    assert!(screen.contains("Stopped\tsleep 20") && screen.contains("after-fg"), "{screen}");
    assert!(!screen.contains("Done\tsleep 20"), "{screen}");
    // A job that ends in the background is still reported, as in bash.
    assert!(screen.contains("Done\tsleep 1"), "{screen}");
}

// NSH-53
#[test]
fn a_quote_in_a_question_does_not_hold_it_open() {
    let home = Home::new("quote");
    let screen = home.run(&["?what's wrong", "echo ok |?why's that", "echo 'held", "closed'", "exit"], &[]);
    let log = home.log();
    assert!(log.contains("-p what's wrong"), "{log}");
    assert!(log.contains("STDIN: ok"), "{log}");
    assert!(log.contains("why's that"), "{log}");
    // The shell's own line still waits for its quote.
    assert!(screen.contains("held\nclosed"), "{screen}");
}

// NSH-9, NSH-54
#[test]
fn a_question_mark_alone_after_a_failure_asks_why() {
    let home = Home::new("why");
    let screen = home.run(&["ls missing-folder", "?", "@esc", "true", "?", "@esc", "exit"], &[]);
    let log = home.log();
    assert_eq!(log.matches("ARGS:").count(), 1, "{log}");
    assert!(log.contains("-p why did my last command fail"), "{log}");
    assert!(log.contains("~/work $ ls missing-folder (exit 1, printed 1 line: "), "{log}");
    // Each time, the mode begins; after a command that worked, nothing is asked.
    assert_eq!(screen.matches("navi mode: each line goes to navi").count(), 2, "{screen}");
}

// NSH-60
#[test]
fn usage_runs_navi_usage() {
    let home = Home::new("usage");
    let screen = home.run(&["?/usage", "?/usage --days 7", "exit"], &[]);
    assert!(screen.contains("USAGE GIVEN: usage\r") || screen.contains("USAGE GIVEN: usage\n"), "{screen}");
    assert!(screen.contains("USAGE GIVEN: usage --days 7"), "{screen}");
    // Not a question: navi was never asked.
    assert!(!home.log().contains("ARGS:"), "{}", home.log());
}

// NSH-55
#[test]
fn resume_takes_up_an_earlier_conversation() {
    let home = Home::new("resume");
    let screen = home.run(&["?/resume", "? hi", "exit"], &[]);
    assert!(screen.contains("No earlier conversation with navi to resume."), "{screen}");
    std::fs::write(
        home.0.join("sessions.json"),
        concat!(
            r#"{"name":"neosh-7-1","cwd":"/tmp/a","messages":4,"used":"x","ago":"5 min ago","last":"why is it slow"}"#, "\n",
            r#"{"name":"neosh-6-1","cwd":"/tmp/b","messages":9,"used":"x","ago":"2 h ago","last":"set up a venv"}"#, "\n",
        ),
    )
    .unwrap();
    let screen = home.run(&["?/resume", "2", "? and now", "exit"], &[]);
    assert!(screen.contains("1  5 min ago"), "{screen}");
    assert!(screen.contains("set up a venv"), "{screen}");
    assert!(screen.contains("· continuing (9 messages from /tmp/b)"), "{screen}");
    let log = home.log();
    assert!(log.contains("--session neosh-6-1 -p and now"), "{log}");
}

// NSH-54
#[test]
fn navi_mode_sends_every_line_until_esc() {
    let home = Home::new("mode");
    let screen = home.run(
        &["?", "what is here", "*.txt and it's |", "", "@type abc", "@esc", "", "?", "exit", "echo back-in-the-shell", "exit"],
        &[],
    );
    let log = home.log();
    assert!(log.contains("-p what is here"), "{log}");
    assert!(log.contains("-p *.txt and it's |"), "{log}");
    // The third: `?` right after `abc` failed asks why, then the mode begins.
    assert_eq!(log.matches("ARGS:").count(), 3, "{log}");
    assert!(screen.contains("? what is here"), "{screen}");
    // Esc kept what was typed, for the shell to run.
    assert!(screen.contains("abc: command not found"), "{screen}");
    // `exit` left the mode, not the shell.
    assert!(screen.contains("back-in-the-shell"), "{screen}");
    let history = std::fs::read_to_string(home.0.join(".neosh_history")).unwrap_or_default();
    assert!(history.contains("?what is here"), "{history}");
}

// NSH-56
#[test]
fn a_line_for_navi_is_not_highlighted_as_bash() {
    let home = Home::new("plain");
    let raw = home.run(&["echo \"shellside\"", "?what is \"quoted\" here", "?", "echo \"naviside\" $HOME", "exit", "exit"], &[("DRIVE_RAW", "1")]);
    // The shell's line is coloured (NSH-90: the string colour, in
    // xterm's 256 without COLORTERM); navi's are drawn as typed, its `?` in
    // navi's violet (NSH-91).
    assert!(raw.contains("ESC[38;5;180mshellside"), "{raw}");
    assert!(raw.contains("ESC[1;38;5;104m?"), "{raw}");
    assert!(raw.contains("what is \"quoted\" here"), "{raw}");
    assert!(raw.contains("echo \"naviside\" $HOME"), "{raw}");
    assert!(!raw.contains("mquoted") && !raw.contains("mnaviside"), "{raw}");
}

// NSH-92, NSH-93
#[test]
fn the_theme_follows_colorterm_neosh_theme_and_no_color() {
    let home = Home::new("theme");
    let typed = ["echo \"shellside\"", "exit"];
    let deep = home.run(&typed, &[("DRIVE_RAW", "1"), ("COLORTERM", "truecolor")]);
    assert!(deep.contains("ESC[38;2;215;173;127mshellside"), "{deep}");
    let ansi = home.run(&typed, &[("DRIVE_RAW", "1"), ("NEOSH_THEME", "ansi")]);
    assert!(ansi.contains("ESC[33mshellside"), "{ansi}");
    let plain = home.run(&typed, &[("DRIVE_RAW", "1"), ("NO_COLOR", "1"), ("COLORTERM", "truecolor")]);
    assert!(!plain.contains("mshellside") && !plain.contains("38;2;"), "{plain}");
}

// NSH-138: the space between words is drawn plain, never as a comment; on
// tmux's `screen` nothing is italic, which tmux would draw highlighted.
#[test]
fn spaces_are_plain_and_no_italics_where_the_terminal_has_none() {
    let home = Home::new("italics");
    let typed = ["echo a  b # note", "exit"];
    let xterm = home.run(&typed, &[("DRIVE_RAW", "1"), ("COLORTERM", "truecolor")]);
    assert!(xterm.contains("ESC[3;38;2;91;101;120m # note"), "a comment stays italic: {xterm}");
    assert!(xterm.contains("ESC[38;2;215;222;233m  ESC[0m"), "the spaces drawn as text: {xterm}");
    let screen = home.run(&typed, &[("DRIVE_RAW", "1"), ("COLORTERM", "truecolor"), ("TERM", "screen-256color")]);
    assert!(screen.contains("# note") && !screen.contains("ESC[3;") && !screen.contains("ESC[3m"), "{screen}");
}

// NSH-137: ls in colour by file type, and LS_COLORS in the palette, which
// follows a palette changed at the prompt; one of yours is kept.
#[test]
fn ls_shows_folders_in_colour() {
    let home = Home::new("lscolors");
    std::fs::create_dir_all(home.0.join("work/afolder")).unwrap();
    std::fs::write(home.0.join("work/afile"), "").unwrap();
    let raw = home.run(&["ls", "exit"], &[("DRIVE_RAW", "1")]);
    assert!(regex::Regex::new(r"ESC\[[0-9;]+mafolder").unwrap().is_match(&raw), "{raw}");
    let screen = home.run(&["echo \"[$LS_COLORS]\"", "NEOSH_THEME=dusk", "echo \"[$LS_COLORS]\"", "exit"], &[]);
    let colours: Vec<&str> = screen.lines().filter_map(|l| l.trim().strip_prefix("[di=")).collect();
    assert_eq!(colours.len(), 2, "{screen}");
    assert_ne!(colours[0], colours[1], "the palette's: {screen}");
    let yours = home.run(&["echo \"[$LS_COLORS] [$LSCOLORS]\"", "NEOSH_THEME=dusk", "echo \"[$LS_COLORS]\"", "exit"], &[("LS_COLORS", "di=35"), ("LSCOLORS", "exfxcxdxbxegedabagacad")]);
    assert!(yours.contains("[di=35] [exfxcxdxbxegedabagacad]") && !yours.contains("[di=1;"), "{yours}");
    let plain = home.run(&["echo \"[$LS_COLORS][$CLICOLOR]\"", "exit"], &[("NO_COLOR", "1")]);
    assert!(plain.contains("[][]"), "{plain}");
}

// NSH-56: brush could end a span inside a character and panic.
#[test]
fn a_line_with_wide_characters_is_highlighted_without_a_panic() {
    let home = Home::new("wide");
    let screen = home.run(&["echo 同志 \"x\"", "echo \"同志\" $HOME", "echo $(echo 志) ${HOME}志", "echo still-here", "exit"], &[]);
    assert!(!screen.contains("panicked"), "{screen}");
    assert!(screen.contains("同志 x"), "{screen}");
    assert!(screen.lines().any(|l| l.trim() == "still-here"), "{screen}");
}

// NSH-57
#[test]
fn in_navi_mode_the_offered_command_runs_in_the_shell() {
    let home = Home::new("offered");
    let screen = home.run(&["?", "suggest something", "", "?changed it", "@esc", "exit"], &[]);
    let log = home.log();
    // Enter on what navi offered ran it, and the mode went on.
    assert!(screen.lines().any(|l| l.trim() == "suggested-ran"), "{screen}");
    assert_eq!(log.matches("ARGS:").count(), 2, "{log}");
    assert!(log.contains("-p ?changed it") || log.contains("-p changed it"), "{log}");
}

// NSH-24
#[test]
fn history_expands_as_in_bash() {
    let home = Home::new("bang");
    let screen = home.run(&["echo one two", "echo !$", "!!", "^two^three", "!nope", "set +H", "echo !!", "history", "exit"], &[]);
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    // Printed, then run.
    assert!(lines.contains(&"echo two"), "{screen}");
    assert_eq!(lines.iter().filter(|l| **l == "two").count(), 2, "{screen}");
    assert!(lines.contains(&"echo three") && lines.contains(&"three"), "{screen}");
    assert!(screen.contains("neosh: !nope: event not found"), "{screen}");
    // Off with `set +H`.
    assert!(lines.contains(&"!!"), "{screen}");
    // History keeps what ran.
    assert!(lines.iter().any(|l| l.ends_with("echo two") && l.starts_with(char::is_numeric)), "{screen}");
    assert!(!lines.iter().any(|l| l.ends_with("echo !$") && l.starts_with(char::is_numeric)), "{screen}");
}

// NSH-125
#[test]
fn with_histverify_an_expanded_line_comes_back_to_edit_before_it_runs() {
    let home = Home::new("histverify");
    let screen = home.run(&["shopt -s histverify", "echo one two", "echo !$", "@type  more", "", "^two^three", "", "?", "about !echo", "", "@esc", "history", "exit"], &[]);
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    // Not printed nor run at once: back at the prompt, edited, then run.
    assert!(!lines.contains(&"two"), "{screen}");
    assert!(lines.contains(&"two more") && screen.contains("❯ echo two more"), "{screen}");
    assert!(lines.contains(&"three more"), "{screen}");
    // In navi mode the line comes back as a question still.
    assert!(home.log().contains("-p about echo three more"), "{}\n{screen}", home.log());
    // History keeps what ran, not the line with `!`.
    let history: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with(char::is_numeric)).collect();
    assert!(history.iter().any(|l| l.ends_with("echo two more")), "{screen}");
    assert!(!history.iter().any(|l| l.contains('!') || l.contains('^')), "{screen}");
}

// NSH-32
#[test]
fn history_modifiers_work_as_in_bash() {
    let home = Home::new("modifiers");
    let screen = home.run(&["echo /usr/lib/x.tar.gz", "ls -d !$:h", "!echo:s/x/y/:p", "\x1b[A", "echo !!:t:r", "exit"], &[]);
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    assert!(lines.contains(&"ls -d /usr/lib") && lines.contains(&"/usr/lib"), "{screen}");
    // `:p` prints, runs nothing, and ↑ finds it.
    assert!(lines.contains(&"echo /usr/lib/y.tar.gz"), "{screen}");
    assert_eq!(lines.iter().filter(|l| **l == "/usr/lib/y.tar.gz").count(), 1, "{screen}");
    assert!(lines.contains(&"echo y.tar") && lines.contains(&"y.tar"), "{screen}");
}

// NSH-33
#[test]
fn precmd_and_preexec_run_as_in_zsh_and_leave_the_status() {
    let home = Home::new("hooks").starship();
    let screen = home.run(
        &[
            "pc() { echo \"pc saw $?\"; return 0; }; pe() { echo \"pe: $1\"; return 3; }",
            "precmd_functions=(pc missing); preexec_functions=(pe)",
            "false",
            "echo status $?",
            "unset precmd_functions preexec_functions",
            "precmd() { PS1='hooked $ '; }",
            "exit",
        ],
        &[],
    );
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    assert!(lines.contains(&"pe: false") && lines.contains(&"pc saw 1"), "{screen}");
    // The status is the command's, for the prompt and for `$?`.
    assert!(regex::Regex::new("✘ 1 u@h\x1b8echo status").unwrap().is_match(&screen), "{screen}");
    assert!(lines.contains(&"status 1"), "{screen}");
    assert!(screen.contains("hooked $ exit"), "{screen}");
}

// NSH-26
#[test]
fn history_keeps_what_bash_would() {
    let home = Home::new("histctl");
    let screen = home.run(
        &["HISTCONTROL=ignoreboth", "echo a", "echo a", " echo secret", " ? secret question", "HISTIGNORE='ls*'", "ls -d /", "history", "exit"],
        &[],
    );
    // Not kept is still run, or asked.
    assert!(screen.lines().any(|l| l.trim() == "secret"), "{screen}");
    assert!(home.log().contains("-p secret question"), "{}", home.log());
    let saved = std::fs::read_to_string(home.0.join(".neosh_history")).unwrap();
    let lines: Vec<&str> = saved.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(lines, ["HISTCONTROL=ignoreboth", "echo a", "HISTIGNORE='ls*'", "history", "exit"], "{saved}");
}

// NSH-27
#[test]
fn history_is_as_long_as_histsize_and_histfilesize_say() {
    let home = Home::new("histsize");
    let earlier: String = (1..=20).map(|n| format!("echo {n}\n")).collect();
    std::fs::write(home.0.join(".neosh_history"), &earlier).unwrap();
    let screen = home.run(&["echo sizes $HISTSIZE $HISTFILESIZE", "exit"], &[]);
    // NSH-120: zsh setups' sizes, and ignoreboth.
    assert!(screen.lines().any(|l| l.trim() == "sizes 10000 10000"), "{screen}");
    std::fs::write(home.0.join(".neosh_history"), &earlier).unwrap();
    let screen = home.run(&["history | wc -l", "exit"], &[("HISTSIZE", "5"), ("HISTFILESIZE", "3")]);
    assert!(screen.lines().any(|l| l.trim() == "5"), "{screen}");
    let saved = std::fs::read_to_string(home.0.join(".neosh_history")).unwrap();
    assert_eq!(saved, "echo 20\nhistory | wc -l\nexit\n");
    std::fs::write(home.0.join(".neosh_history"), &earlier).unwrap();
    home.run(&["exit"], &[("HISTFILESIZE", "-1")]);
    assert_eq!(std::fs::read_to_string(home.0.join(".neosh_history")).unwrap().lines().count(), 21, "below zero keeps all");
}

// NSH-120
#[test]
fn history_ignores_a_repeat_and_a_spaced_line_by_default() {
    let home = Home::new("histdefaults");
    let screen = home.run(&["echo $HISTCONTROL", "echo a", "echo a", " echo secret", "exit"], &[]);
    assert!(screen.lines().any(|l| l.trim() == "ignoreboth"), "{screen}");
    let saved = std::fs::read_to_string(home.0.join(".neosh_history")).unwrap();
    assert_eq!(saved.lines().collect::<Vec<_>>(), ["echo $HISTCONTROL", "echo a", "exit"], "{saved}");
    // The environment's own wins.
    home.run(&["echo b", "echo b", "exit"], &[("HISTCONTROL", "")]);
    let saved = std::fs::read_to_string(home.0.join(".neosh_history")).unwrap();
    assert_eq!(saved.matches("echo b").count(), 2, "{saved}");
}

// NSH-121
#[test]
fn each_line_is_written_as_it_runs_and_shared_when_asked() {
    // Shared: ↑ from `true` finds the other session's line, run again.
    let home = Home::new("share");
    let (a, b) = std::thread::scope(|scope| {
        let b = scope.spawn(|| home.run(&["echo from-b", "@wait 5", "exit"], &[]));
        std::thread::sleep(std::time::Duration::from_millis(300));
        let a = home.run(&["@wait 3", "true", "\x1b[A\x1b[A", "exit"], &[("NEOSH_SHARE_HISTORY", "1")]);
        (a, b.join().unwrap())
    });
    assert!(a.lines().any(|l| l.trim() == "from-b") && a.contains("❯ echo from-b"), "{a}");
    assert!(b.lines().any(|l| l.trim() == "from-b"), "{b}");
    // Each line written once.
    let saved = std::fs::read_to_string(home.0.join(".neosh_history")).unwrap();
    assert_eq!(saved.matches("echo from-b").count(), 2, "{saved}");
    // By default: written as it runs, so killed sessions lose nothing, but
    // not read into another running session.
    let home = Home::new("share-off");
    let (a, _) = std::thread::scope(|scope| {
        let b = scope.spawn(|| home.run(&["echo from-b", "@wait 4", "exit"], &[]));
        std::thread::sleep(std::time::Duration::from_millis(300));
        let a = home.run(&["@wait 3", "true", "\x1b[A\x1b[A", "exit"], &[]);
        (a, b.join().unwrap())
    });
    assert!(!a.lines().any(|l| l.trim() == "from-b"), "{a}");
    // drive.py kills each session at the end; `exit` is written by brush, the rest as run.
    let saved = std::fs::read_to_string(home.0.join(".neosh_history")).unwrap();
    assert!(saved.contains("echo from-b\n") && saved.contains("true\n"), "{saved}");
    let home = Home::new("inc-append");
    home.run(&["echo kept", "@wait 1"], &[]);
    let saved = std::fs::read_to_string(home.0.join(".neosh_history")).unwrap_or_default();
    assert_eq!(saved, "echo kept\n", "killed without exit: {saved}");
}

// NSH-28
#[test]
fn a_line_for_navi_sets_the_status_as_a_command_does() {
    let home = Home::new("status").starship();
    let screen = home.run(
        &["false", "? why", "echo after-answer $?", "? you cannot answer", "echo after-failure $?", "false", "?", "@esc", "echo after-why $?", "true", "?", "@esc", "echo after-help $?", "exit"],
        &[],
    );
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    for want in ["after-answer 0", "after-failure 3", "after-why 0", "after-help 0"] {
        assert!(lines.contains(&want), "{want}: {screen}");
    }
    // The prompt after an answer shows no failure from before it.
    assert!(regex::Regex::new("✘ 1 u@h\x1b8\\? why").unwrap().is_match(&screen), "{screen}");
    assert!(screen.lines().any(|l| l.contains("\x1b8echo after-answer") && !l.contains('✘')), "{screen}");
    // With no navi to ask: 127, as a command not found.
    let screen = home.run(&["PATH=/usr/bin:/bin", "? anyone", "echo none $?", "exit"], &[]);
    assert!(screen.lines().any(|l| l.trim() == "none 127"), "{screen}");
}

// NSH-29, NSH-30, NSH-31, NSH-87
#[test]
fn autocd_cdspell_and_the_terminal_size_work_as_in_bash() {
    let home = Home::new("shopts");
    std::fs::create_dir_all(home.0.join("work/alpha/beta")).unwrap();
    let screen = home.run(
        &[
            "shopt -s cdspell",
            "alpha",
            "pwd",
            "..",
            "cd alpah/bta",
            "pwd",
            "echo dots ... .../x '...'",
            "...",
            "echo at $PWD",
            "shopt -u autocd",
            "echo off ...",
            "alpha",
            "echo size $COLUMNS $LINES",
            "history",
            "exit",
        ],
        &[],
    );
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    let work = std::fs::canonicalize(home.0.join("work")).unwrap();
    // On by default in an interactive neosh.
    assert!(lines.contains(&"cd -- alpha"), "{screen}");
    assert!(lines.contains(&format!("{}", work.join("alpha").display()).as_str()), "{screen}");
    assert!(lines.contains(&"cd -- .."), "{screen}");
    assert!(lines.contains(&"alpha/beta"), "cdspell says what it went to: {screen}");
    assert!(lines.contains(&format!("{}", work.join("alpha/beta").display()).as_str()), "{screen}");
    assert!(lines.contains(&"size 120 40"), "{screen}");
    assert!(lines.contains(&"dots ../.. ../../x ..."), "{screen}");
    assert!(lines.contains(&"cd -- ../.."), "{screen}");
    assert!(lines.contains(&format!("at {}", work.display()).as_str()), "{screen}");
    // Off, nothing is expanded or gone to.
    assert!(lines.contains(&"off ..."), "{screen}");
    assert!(screen.contains("alpha: command not found"), "{screen}");
    // History keeps the line as typed.
    let history: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with(char::is_numeric)).collect();
    for typed in [" ..", " ...", " echo dots ... .../x '...'"] {
        assert!(history.iter().any(|l| l.ends_with(typed)), "{typed}: {screen}");
    }
    assert!(!history.iter().any(|l| l.contains("cd --") || l.contains("../..")), "{screen}");
}

// NSH-122, NSH-123, NSH-124
#[test]
fn every_cd_pushes_the_directory_left_and_cd_minus_n_goes_back() {
    let home = Home::new("pushd");
    for d in ["a", "b", "c"] {
        std::fs::create_dir_all(home.0.join("work").join(d)).unwrap();
    }
    let screen = home.run(
        &["cd a", "cd ../b", "../c", "dirs -v", "cd -2", "pwd", "dirs -v", "cd -", "cd -9", "@type cd -\t", "", "", "pwd", "exit"],
        &[],
    );
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    let work = std::fs::canonicalize(home.0.join("work")).unwrap();
    let at = |d: &str| work.join(d).display().to_string();
    // Pushed once each, autocd too, the one now current left out, newest first.
    let first = lines.iter().position(|l| l.starts_with("0  ")).unwrap();
    assert_eq!(&lines[first..first + 4], [format!("0  {}", at("c")), format!("1  {}", at("b")), format!("2  {}", at("a")), format!("3  {}", work.display())], "{screen}");
    // `cd -2` is the second of `dirs -v`, taken out and gone to; the one left pushed.
    assert!(lines.contains(&at("a").as_str()), "{screen}");
    let second = lines.iter().rposition(|l| l.starts_with("0  ")).unwrap();
    assert_eq!(&lines[second..second + 4], [format!("0  {}", at("a")), format!("1  {}", at("c")), format!("2  {}", at("b")), format!("3  {}", work.display())], "{screen}");
    // `cd -` as in bash: printed.
    assert!(lines.contains(&at("c").as_str()), "{screen}");
    assert!(screen.contains("cd: -9: directory stack index out of range"), "{screen}");
    // Tab after `cd -`: the stack, numbered, each with its directory.
    assert!(regex::Regex::new(&format!(r"1\s+{}", regex::escape(&at("a")))).unwrap().is_match(&screen), "{screen}");
    assert!(regex::Regex::new(&format!(r"2\s+{}", regex::escape(&at("b")))).unwrap().is_match(&screen), "{screen}");
    // Chosen with Enter, it goes there.
    assert_eq!(lines.iter().filter(|l| **l == at("a")).count(), 2, "{screen}");
}

// NSH-126
#[test]
fn with_no_history_to_hint_the_hint_completes_the_word() {
    let home = Home::new("hint");
    std::fs::create_dir_all(home.0.join("work/Documents")).unwrap();
    std::fs::write(home.0.join("work/Documents/report.txt"), "the-report\n").unwrap();
    // → takes the hint, as it takes history's. Typed in two, as a person
    // types: a folder read late for one keystroke is there for the next.
    let screen = home.run(&["@type ls Doc", "@type u", "\x1b[C", "exit"], &[]);
    assert!(screen.lines().any(|l| l.trim() == "report.txt"), "{screen}");
    assert!(screen.contains("❯ ls Documents/"), "{screen}");
    // A command name (an alias here), and a file under ~/.
    let screen = home.run(&["alias zzhello='echo hi-there'", "@type zzh", "\x1b[C", "@type cat ~/work/Documents/re", "\x1b[C", "exit"], &[]);
    assert!(screen.lines().any(|l| l.trim() == "hi-there"), "{screen}");
    assert!(screen.lines().any(|l| l.trim() == "the-report"), "{screen}");
    // Off with NEOSH_SUGGEST=history.
    std::fs::remove_file(home.0.join(".neosh_history")).unwrap();
    let screen = home.run(&["@type ls Docu", "\x1b[C", "exit"], &[("NEOSH_SUGGEST", "history")]);
    assert!(screen.contains("ls: Docu: No such file or directory"), "{screen}");
}

// NSH-47
#[test]
fn a_first_start_offers_setup_and_never_means_never() {
    let home = Home::new("never");
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    let screen = home.run(&["n", "echo still-here", "exit"], &[]);
    // NSH-100: n answers at once; the question is left as one line.
    assert!(screen.contains("Set neosh up now? Never"), "{screen}");
    assert!(screen.contains("still-here"), "{screen}");
    let rc = std::fs::read_to_string(home.0.join(".neoshrc")).unwrap();
    assert!(rc.starts_with('#') && rc.contains("neosh --setup"), "{rc}");
    let screen = home.run(&["exit"], &[]);
    assert!(!screen.contains("Set neosh up now?"), "{screen}");
}

// NSH-47
#[test]
fn later_writes_nothing_and_asks_again() {
    let home = Home::new("later");
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    let screen = home.run(&["l", "exit"], &[]);
    assert!(screen.contains("offered next time"), "{screen}");
    assert!(!home.0.join(".neoshrc").exists());
}

/// A z already cloned (NSH-67), so taking it clones nothing.
fn stub_z(home: &Home) {
    let dir = home.0.join(".neosh/plugins/rupa/z");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("z.sh"), "z() { echo stub-z-here; }\n").unwrap();
}

// NSH-47, NSH-50, NSH-58, NSH-78, NSH-92: Enter all the way is a setup
// done, not one to offer again: the look, its colours, the model, plugins.
// NSH-104: the same as typed lines, with NEOSH_SETUP_PLAIN=1.
#[test]
fn setup_with_every_default_is_done_and_says_how_to_begin() {
    for plain in [false, true] {
        every_default(plain);
    }
}

fn every_default(plain: bool) {
    let home = Home::new(if plain { "defaults-plain" } else { "defaults" }).starship();
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    stub_z(&home);
    stub_fzf(&home.0.join("bin"));
    // Set up, neosh's own look, Ocean (written without asking), no login shell, the plugins.
    let env: &[(&str, &str)] = if plain { &[("NEOSH_SETUP_PLAIN", "1")] } else { &[] };
    let screen = home.run(&["", "", "", "", "", "z", "exit"], env);
    assert_eq!(home.log().matches("ARGS: setup").count(), 1, "{}", home.log());
    assert!(!screen.contains("Set it up now"), "{screen}");
    let at = |s: &str| screen.find(s).unwrap_or_else(|| panic!("{s} not in {screen}"));
    assert!(at("Step 1 of 5 · How the prompt looks") < at("Step 2 of 5 · Colours"), "{screen}");
    assert!(at("Step 2 of 5") < at("Step 3 of 5 · navi, which answers ?"), "{screen}");
    assert!(at("Step 3 of 5") < at("Step 4 of 5 · Your login shell"), "{screen}");
    // NSH-50, NSH-78: the look saved before navi's step; plugins last, added to it.
    assert!(at("Saved in ~/.neoshrc") < at("Step 3 of 5"), "{screen}");
    assert!(at("Step 4 of 5") < at("Step 5 of 5 · Suggested plugins"), "{screen}");
    assert!(at("Step 5 of 5") < at("· plugins=(z fzf) is in ~/.neoshrc.") && at("plugins=(z fzf) is in") < at("neosh is ready."), "{screen}");
    // NSH-113, NSH-134: z then fzf, each with what it does, then one question.
    assert!(at("  z    jump to folders") < at("  fzf  fuzzy finder") && at("  fzf  fuzzy finder") < at("Add them?"), "{screen}");
    assert!(!screen.contains("Add z?") && !screen.contains("Add fzf?"), "{screen}");
    // NSH-92: each palette shown, Ocean first.
    assert!(at(" 1  ocean") < at(" 9  retro") && at(" 9  retro") < at("10  ansi"), "{screen}");
    assert!(screen.contains("this terminal is none of them"), "{screen}");
    // NSH-112: each drawn by starship with its config.
    assert!(regex::Regex::new(r" 1  ocean +work  u@h").unwrap().is_match(&screen), "{screen}");
    assert!(home.starship_log().contains("retro-256-square.toml"), "{}", home.starship_log());
    // NSH-80: no, unless yes.
    assert!(screen.contains("Not changed."), "{screen}");
    if plain {
        assert!(screen.contains("Choose [1]: ") && screen.contains("Make neosh your login shell? [y/N]") && screen.contains("Add them? [Y/n]"), "{screen}");
    } else {
        // NSH-101: Yes  No on the question's line, then the answer.
        assert!(screen.contains("Make neosh your login shell?  Yes  No") && screen.contains("Make neosh your login shell? No\n"), "{screen}");
        assert!(screen.contains("Add them?  Yes  No") && screen.contains("Add them? Yes\n") && !screen.contains("Choose ["), "{screen}");
    }
    assert!(screen.contains("neosh is ready."), "{screen}");
    let rc = std::fs::read_to_string(home.0.join(".neoshrc")).unwrap();
    assert!(rc.contains("neosh's own look") && rc.contains("plugins=(z fzf)"), "{rc}");
    assert!(!rc.contains("NEOSH_THEME") && !rc.contains("NEOSH_PROMPT"), "{rc}");
    // z counts at once.
    assert!(screen.contains("\nstub-z-here"), "{screen}");
    assert!(!home.run(&["exit"], &[]).contains("Set neosh up now?"));
}

// NSH-100, NSH-101, NSH-103: the arrows choose: the third palette, and No
// to z; each question, once answered, is left as one dim line.
#[test]
fn setup_s_questions_are_chosen_with_the_arrow_keys() {
    let home = Home::new("arrows").starship();
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    // Set up, neosh's own look, Down Down Enter, write it, no login shell, Down Enter.
    let lines = ["", "", "\x1b[B\x1b[B", "", "", "\x1b[B", "exit"];
    let raw = home.run(&lines, &[("DRIVE_RAW", "1")]);
    let rc = std::fs::read_to_string(home.0.join(".neoshrc")).unwrap();
    assert!(rc.contains("NEOSH_THEME=glacier") && !rc.contains("plugins="), "{rc}");
    // Ocean chosen first, then glacier, highlighted in its own colour.
    assert!(raw.contains("ESC[1;38;5;73m❯ ESC[0mESC[1;38;5;73m 1  ocean"), "{raw}");
    assert!(raw.contains("ESC[1;38;5;110m❯ ESC[0mESC[1;38;5;110m 3  glacier"), "{raw}");
    // The title, ten rows and the hint go; the answer is left, after a blank line.
    assert!(raw.contains("ESC[2m↑↓ to move, Enter to choose, Esc to take the defaultESC[0m"), "{raw}");
    assert!(raw.contains("ESC[12AESC[J\nESC[2mWhich palette? glacierESC[0m"), "{raw}");
    assert!(raw.contains("ESC[1AESC[JESC[2mAdd them? NoESC[0m"), "{raw}");
    // The cursor is hidden while choosing, and back after.
    assert!(raw.contains("ESC[?25lESC[?7l") && raw.contains("ESC[?7hESC[?25h"), "{raw}");
}

// NSH-78, NSH-134: run again after a setup that named some plugins, yes is
// the default, and yes takes every plugin neosh knows.
#[test]
fn a_setup_run_again_adds_every_plugin_on_yes() {
    let home = Home::new("plugrerun").starship();
    stub_z(&home);
    stub_fzf(&home.0.join("bin"));
    std::fs::write(home.0.join(".neoshrc"), "# >>> neosh setup >>>\n# neosh's own look; `neosh --setup` changes it.\nplugins=(z)\n# <<< neosh setup <<<\n").unwrap();
    let me = std::path::Path::new(env!("CARGO_BIN_EXE_neosh")).canonicalize().unwrap().display().to_string();
    // neosh's own look, Ocean, no login shell, the plugins' default.
    let screen = home.run(&[&format!("{me} --setup"), "1", "", "", "", "exit", "exit"], &[]);
    assert!(screen.contains("Add them? Yes"), "{screen}");
    let rc = std::fs::read_to_string(home.0.join(".neoshrc")).unwrap();
    assert!(rc.contains("plugins=(z fzf)"), "{rc}");
}

// NSH-50, NSH-78: with nothing written, the plugins step says the line to add.
#[test]
fn with_nothing_written_the_plugins_step_says_the_line_to_add() {
    let home = Home::new("plugline").starship();
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    // Set up, neosh's own look, aurora, no to writing it, no login shell, the plugins.
    let screen = home.run(&["", "", "\x1b[B", "n", "", "", "exit"], &[]);
    assert!(screen.contains("Nothing written."), "{screen}");
    assert!(screen.contains("To load z and fzf, add this to ~/.neoshrc:\n  plugins=(z fzf)"), "{screen}");
    // NSH-113, NSH-132: no fzf and no Homebrew: its release, which cannot be fetched here, and how to try again.
    assert!(screen.contains("fzf was not installed: could not find its latest release. To try again: curl -fsSL https://raw.githubusercontent.com/jeanno-labs/neosh/main/install.sh | sh -s -- --deps fzf"), "{screen}");
    assert!(!home.0.join(".neoshrc").exists());
}

// NSH-77, NSH-110, NSH-132: starship not installable: how to try again, and neosh's own look.
#[test]
fn starship_that_cannot_be_installed_leaves_neosh_s_own_look() {
    let home = Home::new("nostarship");
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    // No Homebrew, and starship's installer cannot be fetched (Home's curl).
    // Set up, a preset, Ocean, no login shell, no plugins.
    let screen = home.run(&["y", "2", "", "", "n", "exit"], &[]);
    assert!(home.log().contains("CURL: -fsSL https://starship.rs/install.sh"), "{}", home.log());
    assert!(screen.contains("starship was not installed") && screen.contains("sh -s -- --deps starship"), "{screen}");
    assert!(screen.contains("neosh's own look for now"), "{screen}");
    let rc = std::fs::read_to_string(home.0.join(".neoshrc")).unwrap();
    assert!(rc.contains("neosh's own look"), "{rc}");
    // NSH-110: and the prompt is a line of text until it is.
    assert!(screen.contains("~/work ❯ exit"), "{screen}");
}

// NSH-77: starship, installed by Homebrew once chosen.
#[test]
fn choosing_starship_installs_it_with_brew() {
    let home = Home::new("brewstarship");
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    let starship = "#!/bin/sh\ncase \"$1\" in preset) [ \"$2\" = --list ] && echo pure-preset ;; prompt) [ \"$2\" = --right ] || printf 'starship-drawn> ' ;; init) echo \"PS1='starship-drawn> '\" ;; esac\n";
    let brew = format!("#!/bin/sh\necho \"BREW: $*\" >> \"$HOME/navi.log\"\nprintf '%s' '{}' > \"$(dirname \"$0\")/starship\"\nchmod +x \"$(dirname \"$0\")/starship\"\n", starship.replace('\'', "'\\''"));
    let path = home.0.join("bin/brew");
    std::fs::write(&path, brew).unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Set up, a preset (starship installed without asking), its own preset,
    // Ocean, write it, no login shell, no plugins.
    let screen = home.run(&["y", "2", "", "", "", "", "n", "echo done", "exit"], &[]);
    assert!(home.log().contains("BREW: install starship"), "{}", home.log());
    // NSH-96: and carapace, which Tab completes from.
    assert!(home.log().contains("BREW: install carapace"), "{}", home.log());
    let rc = std::fs::read_to_string(home.0.join(".neoshrc")).unwrap();
    // NSH-108: starship's own config, drawn by neosh.
    assert!(rc.contains("NEOSH_STARSHIP=yours"), "{rc}");
    assert!(!rc.contains("plugins="), "{rc}");
    assert!(regex::Regex::new("starship-drawn> .*echo done").unwrap().is_match(&screen), "{screen}");
}

/// NSH-127: no navi, and navi's installer, at a URL of its own, served by
/// a curl that fetches nothing else; it puts the stand-in navi in
/// `NAVI_BIN_DIR` and says how to try it, as navi's own does. git there,
/// and Node 22 unless `node` is false.
fn navi_to_install(home: &Home, node: bool) -> &'static [(&'static str, &'static str)] {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::rename(home.0.join("bin/navi"), home.0.join("navi-stand-in")).unwrap();
    let installer = "#!/bin/sh\necho \"NAVI INSTALLER: $NAVI_BIN_DIR\" >> \"$HOME/navi.log\"\nmkdir -p \"$NAVI_BIN_DIR\" && cp \"$HOME/navi-stand-in\" \"$NAVI_BIN_DIR/navi\"\necho 'Try it: navi -p \"what is in this folder\"'\n";
    std::fs::write(home.0.join("navi-installer.sh"), installer).unwrap();
    let curl = "#!/bin/sh\necho \"CURL: $*\" >> \"$HOME/navi.log\"\nout=; url=\nwhile [ $# -gt 0 ]; do case $1 in -o) out=$2; shift ;; -*) ;; *) url=$1 ;; esac; shift; done\n[ \"$url\" = https://navi.test/install.sh ] && [ -f \"$HOME/navi-installer.sh\" ] || exit 7\ncp \"$HOME/navi-installer.sh\" \"$out\"\n";
    let mut programs = vec![("curl", curl), ("git", "#!/bin/sh\necho 'git version 2.40.0'\n")];
    if node {
        programs.push(("node", "#!/bin/sh\necho 22.1.0\n"));
    }
    for (name, body) in programs {
        let path = home.0.join("bin").join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    &[("NEOSH_NAVI_INSTALLER", "https://navi.test/install.sh")]
}

// Set up, neosh's own look, Ocean, (navi's step,) no login shell, no plugins.
const TO_NAVI: [&str; 6] = ["", "", "", "", "n", "exit"];

// NSH-127: navi missing is installed by the installer, without asking,
// then its setup runs; the folder it went in is put on PATH.
#[test]
fn setup_installs_navi_then_runs_its_setup() {
    let home = Home::new("navinstall").starship();
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    let env = navi_to_install(&home, true);
    let screen = home.run(&TO_NAVI, env);
    let log = home.log();
    let bin = home.0.join(".local/bin");
    assert!(log.contains(&format!("NAVI INSTALLER: {}", bin.display())), "{log}");
    assert!(screen.contains("navi answers ? and is not installed; installing it…\n· navi's installer, into ~/.local/bin\n· navi is installed."), "{screen}");
    // navi's own hint is not shown; neosh's come at the end.
    assert!(!screen.contains("Try it"), "{screen}");
    assert!(log.find("NAVI INSTALLER").unwrap() < log.find("ARGS: setup").unwrap(), "{log}");
    assert!(screen.contains("Step 4 of 5 · Your login shell"), "{screen}");
    let rc = std::fs::read_to_string(home.0.join(".neoshrc")).unwrap();
    assert!(rc.contains(&format!("export PATH='{}':\"$PATH\"", bin.display())), "{rc}");
    assert!(screen.contains("· ~/.local/bin goes first on PATH in ~/.neoshrc, so navi is found."), "{screen}");
}

// NSH-127: no Node 22: Homebrew's first, then navi.
#[test]
fn setup_installs_node_before_navi() {
    use std::os::unix::fs::PermissionsExt as _;
    let home = Home::new("navinode").starship();
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    let env = navi_to_install(&home, false);
    let brew = "#!/bin/sh\necho \"BREW: $*\" >> \"$HOME/navi.log\"\n[ \"$*\" = 'install node' ] && printf '#!/bin/sh\\necho 22.1.0\\n' > \"$(dirname \"$0\")/node\" && chmod +x \"$(dirname \"$0\")/node\"\nexit 0\n";
    std::fs::write(home.0.join("bin/brew"), brew).unwrap();
    std::fs::set_permissions(home.0.join("bin/brew"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let screen = home.run(&TO_NAVI, env);
    let log = home.log();
    assert!(log.contains("BREW: install node") && log.find("BREW: install node") < log.find("NAVI INSTALLER"), "{log}");
    assert!(screen.contains("· node 22.1.0 is installed.") && screen.contains("· navi is installed."), "{screen}");
    assert!(log.contains("ARGS: setup"), "{log}");
}

// NSH-127: NEOSH_INSTALL_NAVI=no only says how.
#[test]
fn setup_with_navi_left_out_says_how_to_install_it() {
    let home = Home::new("navino").starship();
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    navi_to_install(&home, true);
    let screen = home.run(&TO_NAVI, &[("NEOSH_INSTALL_NAVI", "no"), ("NEOSH_NAVI_INSTALLER", "https://navi.test/install.sh")]);
    assert!(screen.contains("navi answers ? and is not installed. Install it, then run neosh --setup again:\n  curl -fsSL https://raw.githubusercontent.com/jeanno-labs/neosh/main/install.sh | sh -s -- --deps navi"), "{screen}");
    let log = home.log();
    assert!(!log.contains("NAVI INSTALLER") && !log.contains("ARGS: setup"), "{log}");
    assert!(screen.contains("Step 4 of 5 · Your login shell") && screen.contains("neosh is ready."), "{screen}");
}

// NSH-127: navi's installer failing is said, with how to try again; setup goes on.
#[test]
fn setup_goes_on_when_navi_cannot_be_installed() {
    let home = Home::new("navifail").starship();
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    navi_to_install(&home, true);
    std::fs::remove_file(home.0.join("navi-installer.sh")).unwrap();
    let screen = home.run(&TO_NAVI, &[("NEOSH_NAVI_INSTALLER", "https://navi.test/install.sh")]);
    assert!(screen.contains("· navi was not installed: could not download https://navi.test/install.sh. To try again: curl -fsSL https://raw.githubusercontent.com/jeanno-labs/neosh/main/install.sh | sh -s -- --deps navi"), "{screen}");
    assert!(!home.log().contains("ARGS: setup"), "{}", home.log());
    assert!(screen.contains("Step 4 of 5 · Your login shell") && screen.contains("neosh is ready."), "{screen}");
}

// NSH-131: over SSH the terminal is on another computer: its font and
// colours are set there, not asked here.
#[test]
fn over_ssh_the_font_and_colours_are_the_terminal_s_you_connect_from() {
    let home = Home::new("ssh").starship();
    std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
    // Set up, neosh's own look, Ocean, no login shell, no plugins.
    let screen = home.run(&["", "", "", "", "n", "exit"], &[("SSH_CONNECTION", "10.0.0.2 50000 10.0.0.3 22"), ("TERM_PROGRAM", "Apple_Terminal")]);
    assert!(screen.contains("· Square pills: round ones need a Nerd Font in the terminal you connect from"), "{screen}");
    assert!(screen.contains("· Set ocean's colours in the terminal you connect from"), "{screen}");
    assert!(!screen.contains("Use these colours in Terminal?"), "{screen}");
    assert!(screen.contains("neosh is ready."), "{screen}");
}

// NSH-34, NSH-36, NSH-37, NSH-39, NSH-41, NSH-42, NSH-43
#[test]
fn what_commands_print_is_kept_for_navi_and_gone_with_the_terminal() {
    let home = Home::new("record");
    let screen = home.run(
        &["printf '\\033[31mred\\033[0m\\nsecond\\n'", " echo private-one", "NEOSH_RECORD=off", "echo private-two", "NEOSH_RECORD=on", "echo token=abc123", "? what printed", "exit"],
        &[],
    );
    // The terminal saw it all, colours and all, and no marks.
    assert!(screen.contains("red") && screen.contains("private-one") && screen.contains("private-two"), "{screen}");
    assert!(!screen.contains("6973"), "{screen}");
    let log = home.log();
    let index = log.lines().find_map(|l| l.strip_prefix("INDEX: ")).filter(|i| !i.is_empty()).unwrap_or_else(|| panic!("{log}")).to_string();
    // Told where, never what.
    assert!(log.contains("~/work $ printf '\\033[31mred\\033[0m\\nsecond\\n' (ok, printed 2 lines: "), "{log}");
    assert!(!log.lines().any(|l| l == "second" || l.contains("STDIN")), "{log}");
    let rec = home.0.join("rec");
    let listed = std::fs::read_to_string(rec.join("index.txt")).unwrap();
    assert!(listed.contains("[exit 0, ") && listed.contains("2 lines] ~/work $ printf"), "{listed}");
    assert!(!listed.contains("private"), "{listed}");
    assert!(listed.contains("$ echo token=abc123"), "{listed}");
    let kept: Vec<String> = std::fs::read_dir(&rec).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".txt") && e.file_name() != "index.txt").map(|e| std::fs::read_to_string(e.path()).unwrap()).collect();
    assert!(kept.contains(&"red\nsecond\n".to_string()), "{kept:?}");
    assert!(kept.contains(&"token=[blanked]\n".to_string()), "{kept:?}");
    assert!(!kept.iter().any(|k| k.contains("private")), "{kept:?}");
    // NSH-42: the terminal closed, and the directory went with it.
    assert!(!std::path::Path::new(&index).exists(), "{index}");
}

// NSH-43
#[test]
fn with_recording_off_from_the_start_there_is_no_recorder() {
    let home = Home::new("norecord");
    home.run(&["echo hi", "? what printed", "exit"], &[("NEOSH_RECORD", "off")]);
    let log = home.log();
    assert!(log.contains("INDEX: \n") && log.contains("~/work $ echo hi (ok)"), "{log}");
}

// NSH-45
#[test]
fn a_failure_hints_at_asking_for_the_first_three() {
    let home = Home::new("hint");
    let screen = home.run(&["false", "true", "false", "sleep 5", "@wait 0.5", "\x03", "false", "false", "exit"], &[]);
    assert_eq!(screen.matches("? to ask why").count(), 3, "{screen}");
    let screen = home.run(&["NEOSH_HINT=off", "false", "exit"], &[]);
    assert!(!screen.contains("? to ask why"), "{screen}");
}

// NSH-62: ^Z sends navi away; the shell runs commands while it works on.
// Done, the next prompt says so in a line, navi having been told it is away
// (neoai CLI-49), and `?` shows the answer.
#[test]
fn navi_sent_away_works_on_while_the_shell_runs_commands() {
    let home = Home::new("away");
    let screen = home.run(&["? slow task", "@type \x1a", "echo meanwhile-ran", "@wait 6", "", "?", "exit"], &[]);
    assert!(screen.contains("navi works on in the background"), "{screen}");
    let ran = screen.find("meanwhile-ran\n").expect(&screen);
    let done = screen.find("navi is done with ?slow task: ? shows its answer").expect(&screen);
    assert!(ran < done, "{screen}");
    let hi = screen.find("navi says hi").expect(&screen);
    assert!(done < hi, "{screen}");
    assert!(home.log().contains("AWAY AT THE END"), "{}", home.log());
}

// NSH-62: an answer left unseen does not hold up the next question.
#[test]
fn a_new_question_goes_ahead_of_an_answer_left_unseen() {
    let home = Home::new("unseen");
    let screen = home.run(&["? slow task", "@type \x1a", "@wait 6", "", "? and next", "exit"], &[]);
    assert!(screen.contains("navi is done with ?slow task"), "{screen}");
    assert!(!screen.contains("navi is still on"), "{screen}");
    assert!(home.log().contains("-p and next"), "{}", home.log());
}

// NSH-62: `?` alone brings it back; another question waits for it.
#[test]
fn a_question_mark_alone_brings_navi_back() {
    let home = Home::new("back");
    let screen = home.run(&["? slow task", "@type \x1a", "? another", "?", "@wait 6", "exit"], &[]);
    assert!(screen.contains("navi is still on ?slow task"), "{screen}");
    assert!(screen.contains("navi says hi"), "{screen}");
    assert!(!screen.contains("navi is done with"), "{screen}");
    assert!(!home.log().contains("-p another"), "{}", home.log());
    // Back on the screen, it is no longer away.
    assert!(!home.log().contains("AWAY AT THE END"), "{}", home.log());
}

// NSH-62, neoai CLI-48: away, a question navi opens is said at the next prompt.
#[test]
fn navi_away_waiting_for_an_answer_says_so() {
    let home = Home::new("waits");
    let screen = home.run(&["? confirm it", "@type \x1a", "@wait 2", "", "?", "y", "@wait 1", "exit"], &[]);
    assert!(screen.contains("navi waits for your answer about ?confirm it"), "{screen}");
    assert!(screen.contains("got y"), "{screen}");
}

// NSH-62, neoai CLI-48: a question closed without you (a judge allowed it) is not said.
#[test]
fn a_question_closed_while_away_is_not_said() {
    let home = Home::new("judged");
    let screen = home.run(&["? judged call", "@type \x1a", "", "@wait 3", "", "exit"], &[]);
    assert!(screen.contains("navi works on in the background"), "{screen}");
    assert!(!screen.contains("waits for your answer"), "{screen}");
    assert!(screen.contains("navi is done with ?judged call: ? shows its answer"), "{screen}");
}

// NSH-66 to NSH-71
#[test]
fn plugins_load_from_the_rc_and_their_aliases_run_as_bash_runs_them() {
    let home = Home::new("plugins");
    let h = &home.0;
    std::fs::create_dir_all(h.join("myplug")).unwrap();
    std::fs::write(h.join("myplug/myplug.plugin.sh"), "hello_plugin() { echo plugin-says-hi; }\n").unwrap();
    // As rupa/z is made: a function, and an alias that sends its errors to the screen.
    let repo = h.join("src/z");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(repo.join("z.sh"), "_z() { echo \"went $*\" >&2; return 0; }\nalias z='_z 2>&1'\n").unwrap();
    let git = |args: &[&str]| {
        let ok = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "init.defaultBranch=main"]).args(args).current_dir(&repo).output().unwrap();
        assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "plugin"]);
    std::fs::write(h.join(".neoshrc"), format!("plugins=(~/myplug nosuch file://{})\n", repo.display())).unwrap();
    // Typed once the plugin is cloned and the prompt is up.
    let screen = home.run(&["@ready", "z alp beta", "echo st=$?", "z alp beta 2>/dev/null", "hello_plugin", "plugin list", "exit"], &[]);
    assert!(screen.contains("installing plugin src/z"), "{screen}");
    assert!(screen.contains("plugin nosuch: no such plugin"), "{screen}");
    assert!(screen.contains("went alp beta") && !screen.contains("went 2>&1"), "{screen}");
    assert!(screen.contains("st=0"), "{screen}");
    assert!(screen.contains("plugin-says-hi"), "{screen}");
    assert!(screen.contains("myplug.plugin.sh") && screen.contains("src/z/z.sh"), "{screen}");
    // Cloned once, where NSH-67 says.
    assert!(h.join(".neosh/plugins/src/z/z.sh").is_file());
}

// NSH-72
#[test]
fn a_prompt_with_bash_s_numbers_shows_them_and_the_shell_runs_on() {
    let home = Home::new("numbers");
    let screen = home.run(&["echo one", "echo two", "exit"], &[("PS1", "[\\#|\\!] \\$ ")]);
    assert!(!screen.contains("not yet implemented"), "{screen}");
    assert!(screen.contains("[1|1] $") && screen.contains("[3|3] $"), "{screen}");
    assert!(screen.contains("two"), "{screen}");
}

// NSH-80: yes adds neosh to /etc/shells by sudo and sets it by chsh; here
// both are stand-ins that only say what they were given.
#[test]
fn setup_makes_neosh_the_login_shell_on_yes() {
    let home = Home::new("loginshell").starship();
    use std::os::unix::fs::PermissionsExt as _;
    for (name, body) in [
        ("sudo", "#!/bin/sh\necho \"SUDO: $* <$(cat)>\" >> \"$HOME/navi.log\"\n"),
        ("chsh", "#!/bin/sh\necho \"CHSH: $*\" >> \"$HOME/navi.log\"\n"),
        ("launchctl", "#!/bin/sh\necho \"LAUNCHCTL: $*\" >> \"$HOME/navi.log\"\n"),
        ("tmux", "#!/bin/sh\necho \"TMUX: $*\" >> \"$HOME/navi.log\"\n"),
    ] {
        let path = home.0.join("bin").join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(home.0.join(".neoshrc"), "# >>> neosh setup >>>\n# neosh's own look; `neosh --setup` changes it.\n# <<< neosh setup <<<\n").unwrap();
    // neosh's own look, Ocean, yes to the login shell, then the plugins'
    // default, no: the earlier setup named none (NSH-78, NSH-134).
    let me = std::path::Path::new(env!("CARGO_BIN_EXE_neosh")).canonicalize().unwrap().display().to_string();
    let screen = home.run(&[&format!("{me} --setup"), "1", "", "y", "", "exit", "exit"], &[]);
    assert!(screen.contains("Add them? No"), "{screen}");
    assert!(!std::fs::read_to_string(home.0.join(".neoshrc")).unwrap().contains("plugins="));
    let log = home.log();
    assert!(log.contains(&format!("SUDO: tee -a /etc/shells <{me}>")), "{log}");
    assert!(log.contains(&format!("CHSH: -s {me}")), "{log}");
    assert!(screen.contains("neosh is your login shell."), "{screen}");
    // A running tmux server is told too.
    assert!(log.contains(&format!("TMUX: set-option -g default-shell {me}")), "{log}");
    assert!(screen.contains("New tmux windows start neosh too."), "{screen}");
    // On macOS, apps opened from now on are handed neosh as SHELL.
    if cfg!(target_os = "macos") {
        assert!(log.contains(&format!("LAUNCHCTL: setenv SHELL {me}")), "{log}");
        assert!(screen.contains("quit it (⌘Q) and open it again"), "{screen}");
    }
}

// NSH-82: macOS's /etc/bashrc prompt is not neosh's, and the startup files'
// status is not shown at the first prompt.
#[test]
fn the_system_s_prompt_and_startup_status_are_not_shown() {
    let home = Home::new("systemps1");
    std::fs::write(home.0.join(".neoshrc"), "PS1='\\h:\\W \\u\\$ '\n[ -r /no/such/bashrc_ghostty ] && . /no/such/bashrc_ghostty\n").unwrap();
    let screen = home.run(&["echo hi", "exit"], &[]);
    assert!(screen.contains("~/work ❯ echo hi"), "{screen}");
    // neosh's own prompt shows no failure from the startup files.
    let raw = home.run(&["exit"], &[("DRIVE_RAW", "1"), ("COLORTERM", "truecolor")]);
    assert!(raw.contains(&format!("ESC[1;38;2;{}m❯", "127;196;176")), "{raw}");
}

// NSH-1: a terminal starts neosh as a login shell; ~/.neoshrc still runs,
// after the profile.
#[test]
fn a_login_neosh_reads_the_profile_then_the_rc() {
    let home = Home::new("loginrc");
    std::fs::write(home.0.join(".profile"), "ORDER=profile\n").unwrap();
    std::fs::write(home.0.join(".neoshrc"), "ORDER=\"$ORDER,rc\"\nalias hi='echo from-the-rc'\n").unwrap();
    let screen = home.run_login(&["echo \"order=$ORDER\"", "hi", "exit"], &[]);
    assert!(screen.contains("\norder=profile,rc"), "{screen}");
    assert!(screen.contains("\nfrom-the-rc"), "{screen}");
}

// NSH-84: a starship look with icons gets a Nerd Font: installed when there
// is none, and set as Terminal's font when asked; Ghostty needs none.
#[test]
fn a_look_with_icons_gets_its_font() {
    use std::os::unix::fs::PermissionsExt as _;
    for app in ["Apple_Terminal", "ghostty"] {
        let home = Home::new(&format!("nerdfont-{app}"));
        std::fs::remove_file(home.0.join(".neoshrc")).unwrap();
        for (name, body) in [
            ("starship", "#!/bin/sh\ncase \"$1 $2\" in 'preset --list') printf 'gruvbox-rainbow\\nplain-text-symbols\\n' ;; 'preset gruvbox-rainbow') echo 'format = \"gr\"' ;; prompt*) echo '> ' ;; esac\n"),
            // A cask that puts the font where macOS keeps them.
            ("brew", "#!/bin/sh\necho \"BREW: $*\" >> \"$HOME/navi.log\"\ncase \"$*\" in *--cask*) mkdir -p \"$HOME/Library/Fonts\" && : > \"$HOME/Library/Fonts/JetBrainsMonoNerdFontMono-Regular.ttf\" ;; esac\n"),
            ("osascript", "#!/bin/sh\necho \"OSASCRIPT: $*\" >> \"$HOME/navi.log\"\n"),
            ("open", "#!/bin/sh\necho \"OPEN: $*\" >> \"$HOME/navi.log\"\n"),
        ] {
            let path = home.0.join("bin").join(name);
            std::fs::write(&path, body).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        // Set up, a preset, gruvbox-rainbow (taken at once, NSH-101), [Terminal: use
        // the font,] Ocean, Terminal's colours no (Ghostty's yes), write, no login shell, no plugins.
        let mut lines = vec!["y", "2", "1"];
        if app == "Apple_Terminal" {
            lines.extend(["", "", "n"]);
        } else {
            lines.extend(["", ""]);
        }
        lines.extend(["", "", "n", "exit"]);
        let screen = home.run(&lines, &[("TERM_PROGRAM", app)]);
        let log = home.log();
        if app == "ghostty" {
            assert!(screen.contains("Ghostty draws the icons itself"), "{screen}");
            assert!(!log.contains("BREW: install --cask") && !log.contains("OSASCRIPT:"), "{log}");
            // NSH-94: Ghostty's theme, written on yes, and how to use it.
            let theme = std::fs::read_to_string(home.0.join(".config/ghostty/themes/neosh")).unwrap();
            assert!(theme.contains("background = #0d1016\n") && theme.contains("palette = 6=#5a9fc0\n"), "{theme}");
            assert!(screen.contains("Use these colours in Ghostty? Yes") && screen.contains("theme = neosh"), "{screen}");
        } else {
            // NSH-94: said, asked, and on no nothing changed.
            assert!(screen.contains("Terminal gets a profile named neosh, in ocean's colours"), "{screen}");
            assert!(!log.contains("OPEN:"), "{log}");
            if screen.contains("none is installed") {
                assert!(log.contains("BREW: install --cask font-jetbrains-mono-nerd-font"), "{log}");
            }
            assert!(log.contains("OSASCRIPT: -e tell application \"Terminal\" to set font name of default settings to \"JetBrainsMonoNFM-Regular\""), "{log}");
            assert!(screen.contains("new windows show the icons"), "{screen}");
        }
        assert!(std::fs::read_to_string(home.0.join(".neoshrc")).unwrap().contains("NEOSH_STARSHIP=yours"));
    }
}

// NSH-88
#[test]
fn set_o_vi_edits_as_vi_and_esc_twice_leaves_navi_mode() {
    let home = Home::new("vi");
    std::fs::write(home.0.join(".neoshrc"), "set -o vi\n").unwrap();
    let screen = home.run(
        &["@type hello world", "@esc", "@type 0cwecho", "", "?", "@esc", "@esc", "echo back", "set -o emacs", "set -o | grep -E '^(vi|emacs) '", "exit"],
        &[],
    );
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    assert!(lines.contains(&"world"), "0cw changed the first word: {screen}");
    assert!(screen.contains("navi mode: each line goes to navi"), "{screen}");
    assert!(lines.contains(&"back"), "Esc in normal mode left navi mode: {screen}");
    assert_eq!(home.log(), "", "nothing went to navi");
    assert!(lines.iter().any(|l| l.split_whitespace().eq(["emacs", "on"])), "{screen}");
    assert!(lines.iter().any(|l| l.split_whitespace().eq(["vi", "off"])), "{screen}");

    // A bar to insert, a block in normal mode, the terminal's own while a command runs.
    let raw = home.run(&["@type x", "@esc", "", "exit"], &[("DRIVE_RAW", "1")]);
    for shape in ["ESC[6 q", "ESC[2 q", "ESC[0 q"] {
        assert!(raw.contains(shape), "{shape}: {raw}");
    }
    std::fs::write(home.0.join(".neoshrc"), "").unwrap();
    let raw = home.run(&["exit"], &[("DRIVE_RAW", "1")]);
    assert!(!raw.contains("ESC[6 q") && !raw.contains("ESC[2 q"), "emacs mode keeps the terminal's cursor: {raw}");
}

// NSH-89
#[test]
fn ctrl_e_edits_the_line_in_editor_in_vi_mode() {
    let home = Home::new("editor");
    // Stands in for an editor: the file it is given (last) ends up a command
    // that says what it held; its arguments are kept in editor-args.
    let editor = home.0.join("bin/edit-line");
    std::fs::write(&editor, "#!/bin/sh\necho \"$@\" > \"$HOME/editor-args\"\nfor f; do :; done\necho \"echo edited-$(cat \"$f\")\" > \"$f\"\n").unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Not exported, and found on the shell's PATH, as a command would be.
    std::fs::write(home.0.join(".neoshrc"), "set -o vi\nEDITOR='edit-line --flag'\n").unwrap();
    let screen = home.run(&["@type hello", "@type \u{5}", "", "exit"], &[]);
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    assert!(lines.contains(&"edited-hello"), "^E edits, Enter runs: {screen}");
    let args = std::fs::read_to_string(home.0.join("editor-args")).unwrap();
    assert!(args.starts_with("--flag ") && args.trim_end().ends_with(".sh"), "{args}");

    // In emacs mode ^E is the end of the line; bash's edit-and-execute-command runs at once.
    std::fs::write(home.0.join(".neoshrc"), "EDITOR=edit-line\n").unwrap();
    let screen = home.run(&["@type hello", "@type \u{1}echo \u{5}X", "", "bind '\"\\C-x\": edit-and-execute-command'", "@type hi", "@type \u{18}", "exit"], &[]);
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    assert!(lines.contains(&"helloX"), "{screen}");
    assert!(lines.contains(&"edited-hi"), "{screen}");
}

// NSH-98: Tab matches as zsh's matchers do: in any case, then inside the name.
#[test]
fn tab_matches_in_any_case_and_inside_names() {
    let home = Home::new("tabmatch");
    std::fs::create_dir_all(home.0.join("work/Downloads")).unwrap();
    std::fs::create_dir_all(home.0.join("work/Documents")).unwrap();
    std::fs::write(home.0.join("work/Notes.txt"), "the-notes\n").unwrap();
    let screen = home.run(&["@type cd dl\t", "", "pwd", "cd ..", "@type cat note\t", "", "exit"], &[]);
    assert!(screen.contains("/work/Downloads\n"), "{screen}");
    assert!(screen.contains("the-notes"), "{screen}");
}

// NSH-96, NSH-97, NSH-99: carapace's candidates, with what each is beside it;
// `NEOSH_COMPLETION=bash` leaves carapace out, `off` bash-completion too.
#[test]
fn carapace_describes_what_tab_offers() {
    let home = Home::new("carapace");
    let carapace = home.0.join("bin/carapace");
    std::fs::write(
        &carapace,
        "#!/bin/sh\ncase \"$1\" in --list) echo frob ;; *) echo '{\"values\":[{\"value\":\"alpha\",\"description\":\"the first one\"},{\"value\":\"beta\",\"description\":\"the second one\"}]}' ;; esac\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&carapace, std::fs::Permissions::from_mode(0o755)).unwrap();
    let screen = home.run(&["@type frob \t", "@esc", "", "exit"], &[]);
    assert!(screen.contains("alpha") && screen.contains("the first one") && screen.contains("the second one"), "{screen}");
    let screen = home.run(&["@type frob \t", "@esc", "", "exit"], &[("NEOSH_COMPLETION", "bash")]);
    assert!(!screen.contains("the first one"), "{screen}");
    let screen = home.run(&["echo \"bc=${BASH_COMPLETION_VERSINFO[0]:-none}\"", "exit"], &[("NEOSH_COMPLETION", "off")]);
    assert!(screen.contains("bc=none"), "{screen}");
}

/// NSH-113: what `fzf --bash` prints, cut down from fzf's
/// shell/key-bindings.bash (MIT): its widgets, and its bindings as written
/// for bash 4 and up, Alt-C a readline macro.
const FZF_BASH: &str = r##"__fzf_select__() {
  FZF_DEFAULT_OPTS="--walker=file,dir ${FZF_DEFAULT_OPTS-} -m" fzf "$@" | while read -r item; do printf '%q ' "$item"; done
}
fzf-file-widget() {
  local selected="$(__fzf_select__ "$@")"
  READLINE_LINE="${READLINE_LINE:0:READLINE_POINT}$selected${READLINE_LINE:READLINE_POINT}"
  READLINE_POINT=$((READLINE_POINT + ${#selected}))
}
__fzf_cd__() {
  local dir
  dir=$(FZF_DEFAULT_OPTS="--walker=dir ${FZF_DEFAULT_OPTS-} +m" fzf) && printf 'builtin cd -- %q' "$(builtin unset CDPATH && builtin cd -- "$dir" && builtin pwd)"
}
__fzf_history__() {
  local output
  output=$(builtin fc -lnr -2147483648 | FZF_DEFAULT_OPTS="--scheme=history ${FZF_DEFAULT_OPTS-}" fzf --query "$READLINE_LINE") || return
  READLINE_LINE=${output#*$'\t'}
  READLINE_POINT=0x7fffffff
}
bind -m emacs-standard '"\C-\e(": redraw-current-line'
bind -m vi-command '"\C-z": emacs-editing-mode'
bind -m vi-insert '"\C-z": emacs-editing-mode'
bind -m emacs-standard '"\C-z": vi-editing-mode'
bind -m emacs-standard -x '"\C-t": fzf-file-widget'
bind -m vi-command -x '"\C-t": fzf-file-widget'
bind -m vi-insert -x '"\C-t": fzf-file-widget'
bind -m emacs-standard -x '"\C-r": __fzf_history__'
bind -m vi-command -x '"\C-r": __fzf_history__'
bind -m vi-insert -x '"\C-r": __fzf_history__'
bind -m emacs-standard '"\ec": " \C-b\C-k \C-u`__fzf_cd__`\e\C-e\C-\e(\C-m\C-y\C-h\e \C-y\ey\C-x\C-x\C-d\C-y\ey\C-_"'
bind -m vi-command '"\ec": "\C-z\ec\C-z"'
bind -m vi-insert '"\ec": "\C-z\ec\C-z"'
"##;

/// A stand-in fzf: `--bash` as above; asked to choose, it logs how and
/// takes the latest line of history, the folder `sub`, or `picked.txt`.
fn stub_fzf(dir: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::write(dir.join("fzf-bash.sh"), FZF_BASH).unwrap();
    let fzf = "#!/bin/sh\n\
        [ \"$1\" = --bash ] && { cat \"$(dirname \"$0\")/fzf-bash.sh\"; exit 0; }\n\
        [ \"$1\" = --version ] && { echo '0.60.0 (stub)'; exit 0; }\n\
        echo \"FZF: $*|$FZF_DEFAULT_OPTS|$FZF_DEFAULT_COMMAND\" >> \"$HOME/fzf.log\"\n\
        case \"$FZF_DEFAULT_OPTS\" in\n\
        *scheme=history*) awk 'NR==1 { sub(/^[ \\t]+/, \"\"); printf \"1\\t%s\", $0 }' ;;\n\
        *walker=dir*) echo \"$HOME/work/sub\" ;;\n\
        *) echo picked.txt ;;\n\
        esac\n";
    std::fs::write(dir.join("fzf"), fzf).unwrap();
    std::fs::set_permissions(dir.join("fzf"), std::fs::Permissions::from_mode(0o755)).unwrap();
}

// NSH-113: ^R, ^T and Alt-C, in vi's insert mode and in emacs mode, loaded
// as a plugin or by the rc's own `eval "$(fzf --bash)"`.
#[test]
fn fzf_s_keys_search_history_paste_a_path_and_go_to_a_folder() {
    use std::os::unix::fs::PermissionsExt as _;
    for rc in ["plugins=(fzf)\nset -o vi\n", "plugins=(fzf)\n", "eval \"$(fzf --bash)\"\nset -o vi\n"] {
        let home = Home::new("fzf");
        stub_fzf(&home.0.join("bin"));
        std::fs::write(home.0.join("bin/rg"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(home.0.join("bin/rg"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::create_dir_all(home.0.join("work/sub")).unwrap();
        std::fs::write(home.0.join(".neoshrc"), rc).unwrap();
        let screen = home.run(&["echo first-one", "@type \x12", "", "@type ls \x14", "", "@type \x1bc", "pwd", "echo \"[$FZF_DEFAULT_COMMAND|$FZF_DEFAULT_OPTS]\"", "exit"], &[]);
        let lines: Vec<&str> = screen.lines().map(str::trim).collect();
        // ^R: the latest command, from history, run again.
        assert_eq!(lines.iter().filter(|l| **l == "first-one").count(), 2, "{rc}: {screen}");
        // ^T: the path chosen, pasted after what was typed.
        assert!(screen.contains("❯ ls picked.txt"), "{rc}: {screen}");
        // Alt-C: in the folder chosen, the prompt with it.
        assert!(lines.iter().any(|l| l.ends_with("/work/sub")) && screen.contains("~/work/sub ❯"), "{rc}: {screen}");
        let log = std::fs::read_to_string(home.0.join("fzf.log")).unwrap_or_default();
        assert_eq!(log.lines().count(), 3, "{rc}: {log}");
        if rc.starts_with("plugins") {
            // With rg there and nothing set, the owner's zsh defaults.
            assert!(lines.contains(&"[rg --files|-m --height 50% --border]"), "{rc}: {screen}");
            assert!(log.contains("|rg --files"), "exported: {log}");
        } else {
            assert!(lines.contains(&"[|]"), "{rc}: {screen}");
        }
    }
}

// NSH-113, NSH-132: fzf missing is installed by the installer (Homebrew
// here), or said how to try again.
#[test]
fn fzf_missing_is_installed_by_the_installer() {
    use std::os::unix::fs::PermissionsExt as _;
    let home = Home::new("fzfbrew");
    std::fs::write(home.0.join(".neoshrc"), "plugins=(fzf)\nFZF_DEFAULT_OPTS=mine\n").unwrap();
    // No Homebrew, and no network for its release.
    let screen = home.run(&["exit"], &[]);
    assert!(screen.contains("sh -s -- --deps fzf") && screen.contains("plugin fzf: fzf could not be installed; starting without it"), "{screen}");
    // A Homebrew that installs the stand-in beside itself.
    let cellar = home.0.join("cellar");
    std::fs::create_dir_all(&cellar).unwrap();
    stub_fzf(&cellar);
    let brew = format!("#!/bin/sh\necho \"BREW: $*\" >> \"$HOME/navi.log\"\ncp {0}/fzf {0}/fzf-bash.sh \"$(dirname \"$0\")/\"\n", cellar.display());
    std::fs::write(home.0.join("bin/brew"), brew).unwrap();
    std::fs::set_permissions(home.0.join("bin/brew"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let screen = home.run(&["plugin list", "echo \"[$FZF_DEFAULT_OPTS]\"", "exit"], &[]);
    assert!(home.log().contains("BREW: install fzf"), "{}", home.log());
    assert!(screen.contains("installing plugin fzf…") && screen.contains("fzf 0.60.0 is installed."), "{screen}");
    assert!(screen.contains(&format!("fzf  {}", home.0.join("bin/fzf").display())), "{screen}");
    // Set in the rc, it is kept; no rg, so no defaults.
    assert!(screen.contains("[mine]"), "{screen}");
}

// NSH-113, NSH-114: the real fzf, when installed: ^R at the first prompt
// finds the newest line and leaves the cursor at its end, `$?` stays, ^T
// pastes a path, Alt-C goes to a folder; in emacs and vi's insert mode.
#[test]
fn the_real_fzf_s_keys_work() {
    let Some(fzf) = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("fzf")).find(|f| f.is_file())) else {
        eprintln!("no fzf on PATH; skipped");
        return;
    };
    for rc in ["plugins=(fzf)\n", "plugins=(fzf)\nset -o vi\n"] {
        let home = Home::new("realfzf");
        std::os::unix::fs::symlink(&fzf, home.0.join("bin/fzf")).unwrap();
        std::fs::write(home.0.join(".neoshrc"), rc).unwrap();
        std::fs::write(home.0.join(".neosh_history"), "echo first-command\ngit status\necho unique-marker-42\n").unwrap();
        std::fs::create_dir_all(home.0.join("work/proj/alpha")).unwrap();
        std::fs::create_dir_all(home.0.join("work/proj/beta")).unwrap();
        std::fs::write(home.0.join("work/proj/alpha/target.txt"), "found-me\n").unwrap();
        let screen = home.run(&[
            "@type \x12", "@type unique", "", "@type  more", "",
            "false", "@type \x12", "@esc", "@wait 1", "echo \"st=$?\"",
            "@type cat \x14", "@type target", "", "",
            "@type \x1bc", "@type beta", "", "pwd",
            "exit",
        ], &[]);
        let lines: Vec<&str> = screen.lines().map(str::trim).collect();
        // ^R: the newest line, found, the cursor at its end; nothing echoed.
        assert!(lines.contains(&"unique-marker-42 more"), "{rc}: {screen}");
        assert!(!lines.contains(&"echo unique-marker-42"), "{rc}: {screen}");
        // A key's command leaves `$?` as it was.
        assert!(lines.contains(&"st=1"), "{rc}: {screen}");
        // ^T and Alt-C.
        assert!(lines.contains(&"found-me"), "{rc}: {screen}");
        assert!(lines.iter().any(|l| l.ends_with("/work/proj/beta")) && screen.contains("~/work/proj/beta ❯"), "{rc}: {screen}");
    }
}
