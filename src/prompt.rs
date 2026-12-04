//! The prompt's pieces neosh keeps (NSH-10, NSH-12, NSH-22): starship
//! draws it (NSH-105), and neosh draws a simple one without starship (NSH-110).

use brush_interactive::theme::{Paint, Role, Theme};
use std::path::{Path, PathBuf};

/// The PS1 neosh sets; while it is still the shell's, neosh draws the prompt itself.
pub const DEFAULT_PS1: &str = r"\w \$ ";

/// NSH-82: the prompt macOS's `/etc/bashrc` sets, which is not yours.
pub const SYSTEM_PS1: &str = r"\h:\W \u\$ ";

/// NSH-10: whether a PS1 is zsh's, as one exported by a zsh prompt (powerlevel10k,
/// oh-my-zsh): zsh's `%` escapes or its prompt functions, which bash cannot show.
pub fn is_zsh(ps1: &str) -> bool {
    if ["_p9k", "${(", "$+functions", "%{", "%F{", "%K{", "%B", "%b"].iter().any(|m| ps1.contains(m)) {
        return true;
    }
    let mut chars = ps1.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            if let Some(n) = chars.peek() {
                if "~nmMdcC/#?(jlTt*D@hiLx!".contains(*n) {
                    return true;
                }
            }
        }
    }
    false
}

/// NSH-110: the prompt with no starship to draw it: the directory, the
/// branch (`*` when files changed) and `❯` (`#` as root), on one line, in
/// the palette's colours; `❯` in the error's after a failure.
pub fn simple(theme: Theme, dir: &Path, home: Option<&Path>, branch: Option<&str>, changed: bool, status: i32, root: bool) -> String {
    let mut out = theme.paint(Role::Dir).paint(&tilde(dir, home));
    if let Some(b) = branch {
        let b = if changed { format!("{b} *") } else { b.to_string() };
        out = format!("{out} {}", theme.paint(Role::Branch).paint(&b));
    }
    let sign = if status == 0 { theme.paint(Role::Ok) } else { Paint { bold: theme != Theme::Plain, ..theme.paint(Role::Status) } };
    format!("{out} {} ", sign.paint(if root { "#" } else { "❯" }))
}

/// NSH-15: a duration worth showing, `12s`, `1m 4s` or `2h 5m`; none under 5 seconds.
pub fn long(took: std::time::Duration) -> Option<String> {
    let s = took.as_secs();
    match s {
        0..5 => None,
        5..60 => Some(format!("{s}s")),
        60..3600 => Some(format!("{}m {}s", s / 60, s % 60)),
        _ => Some(format!("{}h {}m", s / 3600, s % 3600 / 60)),
    }
}

/// The directory with `~` for home, also when `$HOME` is reached through a
/// symlink (as `/var` is `/private/var` on macOS) and the directory is not.
pub fn tilde(dir: &Path, home: Option<&Path>) -> String {
    let under = |h: &Path| dir.strip_prefix(h).ok().map(Path::to_path_buf);
    let rel = home.and_then(|h| under(h).or_else(|| std::fs::canonicalize(h).ok().and_then(|real| under(&real))));
    match rel.as_deref() {
        Some(rel) if rel.as_os_str().is_empty() => "~".to_string(),
        Some(rel) => format!("~/{}", rel.display()),
        None => dir.display().to_string(),
    }
}

/// NSH-12: the branch checked out in the repository holding `dir`, or the
/// short hash of a detached HEAD; read from `.git`, without running git.
pub fn branch(dir: &Path) -> Option<String> {
    let git = dir.ancestors().map(|d| d.join(".git")).find(|g| g.exists())?;
    // A worktree or submodule's `.git` is a file naming the real one.
    let git = if git.is_file() {
        let said = std::fs::read_to_string(&git).ok()?;
        let named = PathBuf::from(said.trim().strip_prefix("gitdir:")?.trim());
        if named.is_absolute() { named } else { git.parent()?.join(named) }
    } else {
        git
    };
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    match head.strip_prefix("ref:") {
        Some(r) => Some(r.trim().strip_prefix("refs/heads/").unwrap_or(r.trim()).to_string()),
        None if head.len() >= 7 && head.chars().all(|c| c.is_ascii_hexdigit()) => Some(head[..7].to_string()),
        None => None,
    }
}

/// NSH-22: whether files git tracks in the repository holding `dir` have
/// changes, staged or not; false when `git` cannot say within `wait`.
pub fn changed(git: &Path, dir: &Path, wait: std::time::Duration) -> bool {
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new(git)
        .args(["--no-optional-locks", "status", "--porcelain", "--untracked-files=no", "--ignore-submodules=dirty"])
        .current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let until = std::time::Instant::now() + wait;
    loop {
        match child.try_wait() {
            Ok(Some(done)) => {
                let mut said = Vec::new();
                let _ = std::io::Read::read_to_end(&mut child.stdout.take().unwrap(), &mut said);
                return done.success() && !said.is_empty();
            }
            Ok(None) if std::time::Instant::now() < until => std::thread::sleep(std::time::Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // NSH-10
    #[test]
    fn a_ps1_from_zsh_is_told_from_bash_s() {
        assert!(is_zsh("${${_p9k_on_expand()}}%F{blue}%~%f "));
        assert!(is_zsh("%n@%m %~ %# "));
        assert!(!is_zsh(r"\u@\h \w \$ "));
        assert!(!is_zsh(r"[\#] \$ "));
        assert!(!is_zsh("100% \\$ "));
    }

    // NSH-110
    #[test]
    fn without_starship_the_prompt_is_one_line_of_text() {
        let dir = Path::new("/home/u/proj");
        let home = Some(Path::new("/home/u"));
        assert_eq!(simple(Theme::Plain, dir, home, Some("main"), true, 1, false), "~/proj main * ❯ ");
        assert_eq!(simple(Theme::Plain, Path::new("/etc"), home, None, false, 0, true), "/etc # ");
        let aurora = Theme::Palette { palette: brush_interactive::theme::AURORA, true_color: true };
        let ok = simple(aurora, dir, home, Some("main"), false, 0, false);
        assert_eq!(ok, "\x1b[1;38;2;76;175;158m~/proj\x1b[0m \x1b[38;2;116;211;154mmain\x1b[0m \x1b[1;38;2;116;211;154m❯\x1b[0m ");
        assert!(simple(aurora, dir, home, None, false, 2, false).ends_with(" \x1b[1;38;2;211;116;133m❯\x1b[0m "));
    }

    // NSH-10
    #[test]
    fn home_is_tilde_through_a_symlink_too() {
        let top = std::env::temp_dir().join(format!("neosh-tilde-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir_all(top.join("real/proj")).unwrap();
        std::os::unix::fs::symlink(top.join("real"), top.join("link")).unwrap();
        let real = std::fs::canonicalize(top.join("real/proj")).unwrap();
        assert_eq!(tilde(&real, Some(&top.join("link"))), "~/proj");
        std::fs::remove_dir_all(&top).unwrap();
    }

    // NSH-15
    #[test]
    fn only_a_slow_command_s_time_is_shown() {
        let d = std::time::Duration::from_millis;
        assert_eq!(long(d(4999)), None);
        assert_eq!(long(d(5000)).as_deref(), Some("5s"));
        assert_eq!(long(d(59_900)).as_deref(), Some("59s"));
        assert_eq!(long(d(3_599_000)).as_deref(), Some("59m 59s"));
        assert_eq!(long(d(7_500_000)).as_deref(), Some("2h 5m"));
    }

    // NSH-12
    #[test]
    fn the_branch_is_read_from_git_s_files() {
        let top = std::env::temp_dir().join(format!("neosh-prompt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let deep = top.join("repo/src/a");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(top.join("repo/.git")).unwrap();
        assert_eq!(branch(&top), None);
        std::fs::write(top.join("repo/.git/HEAD"), "ref: refs/heads/feature/x\n").unwrap();
        assert_eq!(branch(&deep).as_deref(), Some("feature/x"));
        std::fs::write(top.join("repo/.git/HEAD"), "0796b0b1234567890abcdef0796b0b1234567890\n").unwrap();
        assert_eq!(branch(&deep).as_deref(), Some("0796b0b"));
        // A worktree: `.git` is a file pointing at the real one.
        std::fs::create_dir_all(top.join("wt")).unwrap();
        std::fs::create_dir_all(top.join("repo/.git/worktrees/wt")).unwrap();
        std::fs::write(top.join("repo/.git/worktrees/wt/HEAD"), "ref: refs/heads/other\n").unwrap();
        std::fs::write(top.join("wt/.git"), "gitdir: ../repo/.git/worktrees/wt\n").unwrap();
        assert_eq!(branch(&top.join("wt")).as_deref(), Some("other"));
        std::fs::remove_dir_all(&top).unwrap();
    }

    // NSH-22
    #[test]
    fn changes_to_tracked_files_are_asked_of_git() {
        let top = std::env::temp_dir().join(format!("neosh-changed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir_all(&top).unwrap();
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git").args(args).current_dir(&top)
                .env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1")
                .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap();
            assert!(ok.success(), "git {args:?}");
        };
        let wait = std::time::Duration::from_secs(5);
        let real = Path::new("git");
        git(&["init", "-q"]);
        std::fs::write(top.join("a"), "one\n").unwrap();
        git(&["add", "a"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "a"]);
        assert!(!changed(real, &top, wait), "a fresh commit is no change");
        std::fs::write(top.join("new"), "untracked\n").unwrap();
        assert!(!changed(real, &top, wait), "an untracked file is no change");
        std::fs::write(top.join("a"), "two\n").unwrap();
        assert!(changed(real, &top, wait), "an edit is");
        git(&["add", "a"]);
        assert!(changed(real, &top, wait), "a staged edit is too");
        assert!(!changed(&top.join("no-git"), &top, wait), "no git: no mark");
        // A git that does not answer in time holds nothing up.
        let slow = top.join("slow-git");
        std::fs::write(&slow, "#!/bin/sh\nsleep 5\necho ' M a'\n").unwrap();
        std::fs::set_permissions(&slow, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let at = std::time::Instant::now();
        assert!(!changed(&slow, &top, std::time::Duration::from_millis(200)));
        assert!(at.elapsed() < std::time::Duration::from_secs(2), "{:?}", at.elapsed());
        std::fs::remove_dir_all(&top).unwrap();
    }
}
