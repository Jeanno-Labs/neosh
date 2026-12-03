//! neosh's own prompt (NSH-10, NSH-12, NSH-93): the directory and git
//! branch on the left; a failed status, the time taken, user@host and the
//! time on the right; `❯` below.

use brush_interactive::theme::{Color, Paint, Rgb, Role, Theme};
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

/// NSH-73: the parts of neosh's own prompt `NEOSH_PROMPT` can name, with
/// what each is, in setup's order (NSH-74).
pub const PARTS: &[(&str, &str)] = &[
    ("dir", "the directory"),
    ("folder", "only the directory's last folder"),
    ("branch", "the git branch, * when files changed"),
    ("status", "a failed command's status"),
    ("took", "how long a slow command took"),
    ("user", "your user name"),
    ("host", "this computer's name"),
    ("time", "the time"),
    ("newline", "❯ on a line of its own"),
];

/// NSH-93: what parts in `NEOSH_PROMPT` after it are drawn on the right.
pub const RIGHT: &str = "|";

/// NSH-73, NSH-93: what neosh's own prompt shows with no `NEOSH_PROMPT`.
pub const DEFAULT_PARTS: &str = "dir branch newline | status took user host time";

/// NSH-73: the parts a `NEOSH_PROMPT` names, in their order, with `|`
/// (NSH-93) between the left's and the right's; and the words in it that
/// are not parts.
pub fn shown(spec: Option<&str>) -> (Vec<&'static str>, Vec<String>) {
    let spec = spec.unwrap_or(DEFAULT_PARTS).replace(RIGHT, " | ");
    let mut show: Vec<&'static str> = Vec::new();
    let mut unknown = Vec::new();
    for word in spec.split_whitespace() {
        match PARTS.iter().map(|(p, _)| *p).chain([RIGHT]).find(|p| *p == word) {
            Some(part) if !show.contains(&part) => show.push(part),
            Some(_) => {}
            None => unknown.push(word.to_string()),
        }
    }
    (show, unknown)
}

/// NSH-76, NSH-90: what each part is in the theme.
pub const ROLES: &[(&str, Role)] = &[
    ("user", Role::User),
    ("host", Role::User),
    ("dir", Role::Dir),
    ("folder", Role::Dir),
    ("branch", Role::Branch),
    ("took", Role::Took),
    ("status", Role::Status),
    ("time", Role::Time),
];

/// NSH-76: a colour or style: a name (`red`, `bright-red`), a number up to
/// 255, `#rrggbb` (at the theme's depth, NSH-90), or `bold`, `dim`,
/// `italic`, `underline`; added to `paint`.
fn style(word: &str, theme: Theme, paint: &mut Paint) -> Result<(), ()> {
    const NAMES: [&str; 8] = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];
    let named = |n: &str| NAMES.iter().position(|c| *c == n).and_then(|i| u8::try_from(i).ok());
    match word {
        "bold" => paint.bold = true,
        "dim" => paint.dim = true,
        "italic" => paint.italic = true,
        "underline" => paint.underline = true,
        "default" => paint.fg = None,
        _ => {
            paint.fg = Some(if let Some(i) = word.strip_prefix("bright-").and_then(named) {
                Color::Ansi(i + 8)
            } else if let Some(i) = named(word) {
                Color::Ansi(i)
            } else if let Ok(n) = word.parse::<u8>() {
                if n < 8 { Color::Ansi(n) } else { Color::Fixed(n) }
            } else {
                let hex = word.strip_prefix('#').filter(|h| h.len() == 6).ok_or(())?;
                let n = u32::from_str_radix(hex, 16).map_err(|_| ())?;
                let [_, r, g, b] = n.to_be_bytes();
                theme.color(Rgb(r, g, b))
            });
        }
    }
    Ok(())
}

/// NSH-76: each part's colour `NEOSH_PROMPT_COLORS` gives, `None` for the
/// theme's (`none` alone: no colours, as `Paint::default()` for each); and
/// the words in it that are not right.
pub fn colors(spec: Option<&str>, theme: Theme) -> (Vec<(&'static str, Option<Paint>)>, Vec<String>) {
    let mut out: Vec<(&'static str, Option<Paint>)> = ROLES.iter().map(|(p, _)| (*p, None)).collect();
    let mut wrong = Vec::new();
    let spec = spec.unwrap_or("").trim();
    if spec == "none" {
        return (out.into_iter().map(|(p, _)| (p, Some(Paint::default()))).collect(), wrong);
    }
    for word in spec.split_whitespace() {
        let Some((part, styles)) = word.split_once('=') else {
            wrong.push(word.to_string());
            continue;
        };
        let mut paint = Paint::default();
        let ok = styles == "none" || styles.split(',').all(|s| style(s, theme, &mut paint).is_ok());
        match out.iter_mut().find(|(p, _)| *p == part) {
            Some(slot) if ok => slot.1 = Some(paint),
            _ => wrong.push(word.to_string()),
        }
    }
    (out, wrong)
}

/// NSH-93: the time now, `03:02:41 PM`, in the local time zone.
pub fn clock() -> String {
    // SAFETY: time and localtime_r fill the values given.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return String::new();
        }
        let hour = match tm.tm_hour % 12 {
            0 => 12,
            h => h,
        };
        format!("{hour:02}:{:02}:{:02} {}", tm.tm_min, tm.tm_sec, if tm.tm_hour < 12 { "AM" } else { "PM" })
    }
}

/// NSH-93: how the parts are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Joined pills, round at the ends, with a Nerd Font's arrows between.
    Round,
    /// Joined blocks of colour, for a font without them.
    Square,
    /// Coloured text.
    Text,
}

impl Style {
    /// NSH-93: `NEOSH_PROMPT_STYLE`, `round`, `square` or `text`; else
    /// `round` in Ghostty, which draws a Nerd Font's symbols itself, and
    /// `square` elsewhere.
    pub fn from_setting(setting: Option<&str>, ghostty: bool) -> Self {
        match setting.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("round") => Self::Round,
            Some("square") => Self::Square,
            Some("text") => Self::Text,
            _ if ghostty => Self::Round,
            _ => Self::Square,
        }
    }
}

/// What the prompt shows.
pub struct Parts<'a> {
    /// NSH-73: which parts, from `shown`.
    pub show: &'a [&'a str],
    pub user: &'a str,
    pub host: &'a str,
    pub clock: &'a str,
    /// NSH-76: each part's colour, from `colors`.
    pub colors: &'a [(&'static str, Option<Paint>)],
    /// NSH-90: the theme; `Theme::Plain` for none.
    pub theme: Theme,
    /// NSH-93
    pub style: Style,
    /// NSH-93: the terminal's columns, to leave out what does not fit on the right.
    pub width: Option<usize>,
    pub dir: &'a Path,
    pub home: Option<&'a Path>,
    pub branch: Option<String>,
    /// Whether tracked files have changes (NSH-22).
    pub changed: bool,
    pub status: u8,
    /// How long the last command took, when long enough to show (NSH-15).
    pub took: Option<std::time::Duration>,
    pub root: bool,
}

/// NSH-93: the prompt drawn: its left, ending where you type; its right, on
/// its first line; and the left a line run is left with (transient).
#[derive(Debug, PartialEq, Eq)]
pub struct Prompt {
    pub left: String,
    pub right: String,
    pub transient: String,
}

impl Prompt {
    /// As the terminal shows it, `width` columns wide: the right at the end
    /// of the first line (for setup's previews).
    pub fn shown(&self, width: usize) -> String {
        if self.right.is_empty() {
            return self.left.clone();
        }
        let (first, rest) = self.left.split_once('\n').map_or((self.left.as_str(), None), |(f, r)| (f, Some(r)));
        let gap = width.saturating_sub(columns(first) + columns(&self.right)).max(1);
        let line = format!("{first}{}{}", " ".repeat(gap), self.right);
        rest.map_or(line.clone(), |r| format!("{line}\n{r}"))
    }
}

/// The columns `text` takes, its colours left out.
pub fn columns(text: &str) -> usize {
    let mut n = 0;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            n += 1;
        }
    }
    n
}

/// NSH-93: Nerd Font's round caps and powerline arrows.
const CAP_START: char = '\u{e0b6}';
const CAP_END: char = '\u{e0b4}';
const ARROW_RIGHT: char = '\u{e0b0}';
const ARROW_LEFT: char = '\u{e0b2}';

/// NSH-12, NSH-73, NSH-93: the prompt, of the parts `show` names: those
/// before `|` on the left, those after on the right, then `❯` (`#` as root),
/// on its own line with `newline`, after a failure in the error's colour.
pub fn render(p: &Parts) -> Prompt {
    let given = |part: &str| p.colors.iter().find(|(n, _)| *n == part).and_then(|(_, c)| *c);
    let plain = p.theme == Theme::Plain || (!p.colors.is_empty() && p.colors.iter().all(|(_, c)| *c == Some(Paint::default())));
    let style = if plain { Style::Text } else { p.style };
    let (left, right) = match p.show.iter().position(|w| *w == RIGHT) {
        Some(at) => (&p.show[..at], &p.show[at + 1..]),
        None => (p.show, &[][..]),
    };
    let segments = |side: &[&str]| -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        for part in side {
            let text = match *part {
                "user" | "host" => {
                    // No user name known: the host alone.
                    let both = side.contains(&"user") && side.contains(&"host") && !p.user.is_empty();
                    if *part == "user" && p.user.is_empty() {
                        continue;
                    }
                    match (*part, both) {
                        ("host", true) => continue,
                        ("user", true) => format!("{}@{}", p.user, p.host),
                        ("user", false) => p.user.to_string(),
                        _ => p.host.to_string(),
                    }
                }
                "folder" => {
                    let full = tilde(p.dir, p.home);
                    if full == "~" || full == "/" { full } else { full.rsplit('/').next().unwrap_or_default().to_string() }
                }
                "dir" => tilde(p.dir, p.home),
                "branch" => match &p.branch {
                    Some(b) if p.changed => format!("{b} *"),
                    Some(b) => b.clone(),
                    None => continue,
                },
                "took" => match p.took.and_then(long) {
                    Some(t) => format!("⏱ {t}"),
                    None => continue,
                },
                "status" if p.status != 0 => format!("✘ {}", p.status),
                "time" if !p.clock.is_empty() => p.clock.to_string(),
                _ => continue,
            };
            let name = ROLES.iter().find(|(n, _)| n == part).map_or("dir", |(n, _)| *n);
            out.push((name, text));
        }
        out
    };
    let role = |name: &str| ROLES.iter().find(|(n, _)| *n == name).map_or(Role::Dir, |(_, r)| *r);
    // A part as text: in its colour, a directory's last folder bold.
    let text = |name: &'static str, t: &str| -> String {
        let paint = if plain { given(name).unwrap_or_default() } else { given(name).unwrap_or_else(|| p.theme.paint(role(name))) };
        if let Some(at) = t.rfind('/').filter(|at| name == "dir" && given(name).is_none() && !plain && at + 1 < t.len()) {
            let lead = Paint { bold: false, ..paint };
            return format!("{}{}", lead.paint(&t[..=at]), paint.paint(&t[at + 1..]));
        }
        paint.paint(t)
    };
    // A part as a pill: its colour behind dark text; a colour given is the pill's.
    let pill = |name: &'static str| -> Paint {
        let theirs = p.theme.pill(role(name)).unwrap_or_default();
        match given(name) {
            Some(g) => Paint { bg: g.fg, fg: g.fg.and(theirs.fg), bold: g.bold, ..Paint::default() },
            None => theirs,
        }
    };
    let chain = |segs: &[(&'static str, String)], arrow: char, rightward: bool| -> String {
        if segs.is_empty() {
            return String::new();
        }
        if style == Style::Text {
            return segs.iter().map(|(n, t)| text(n, t)).collect::<Vec<_>>().join(" ");
        }
        let paints: Vec<Paint> = segs.iter().map(|(n, _)| pill(n)).collect();
        let mut out = String::new();
        let round = style == Style::Round;
        if round {
            out.push_str(&Paint { fg: paints[0].bg, ..Paint::default() }.paint(&CAP_START.to_string()));
        }
        for (i, (_, t)) in segs.iter().enumerate() {
            if i > 0 && round {
                let (before, after) = (paints[i - 1].bg, paints[i].bg);
                let joint = if rightward { Paint { fg: before, bg: after, ..Paint::default() } } else { Paint { fg: after, bg: before, ..Paint::default() } };
                out.push_str(&joint.paint(&arrow.to_string()));
            }
            out.push_str(&paints[i].paint(&format!(" {t} ")));
        }
        if round {
            out.push_str(&Paint { fg: paints[segs.len() - 1].bg, ..Paint::default() }.paint(&CAP_END.to_string()));
        }
        out
    };
    let line = chain(&segments(left), ARROW_RIGHT, true);
    // What does not fit beside the left is left out: user@host first, then
    // the time, the time taken, and the status last.
    let mut on_right = segments(right);
    let mut drawn = chain(&on_right, ARROW_LEFT, false);
    if let Some(width) = p.width {
        for name in ["user", "host", "time", "took", "status"] {
            if drawn.is_empty() || columns(&line) + 1 + columns(&drawn) <= width {
                break;
            }
            on_right.retain(|(n, _)| *n != name);
            drawn = chain(&on_right, ARROW_LEFT, false);
        }
        if !drawn.is_empty() && columns(&line) + 1 + columns(&drawn) > width {
            drawn.clear();
        }
    }
    let mark = if p.root { "#" } else { "❯" };
    let sign = if plain {
        format!("{mark} ")
    } else {
        let paint = if p.status == 0 { p.theme.paint(Role::Ok) } else { Paint { bold: true, ..p.theme.paint(Role::Status) } };
        format!("{} ", paint.paint(mark))
    };
    let left = match (line.is_empty(), p.show.contains(&"newline")) {
        (true, _) => sign.clone(),
        (false, true) => format!("{line}\n{sign}"),
        (false, false) => format!("{line} {sign}"),
    };
    // A line run keeps only the prompt's last line, as powerlevel10k's transient prompt.
    let transient = left.rsplit('\n').next().unwrap_or_default().to_string();
    Prompt { transient, left, right: drawn }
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

    const DEFAULT: &[&str] = &["dir", "branch", "newline", "|", "status", "took", "user", "host", "time"];

    fn parts(dir: &Path) -> Parts<'_> {
        Parts {
            show: DEFAULT,
            user: "u",
            host: "box",
            clock: "03:02:41 PM",
            colors: &[],
            theme: Theme::Plain,
            style: Style::Text,
            width: None,
            dir,
            home: Some(Path::new("/home/u")),
            branch: None,
            changed: false,
            status: 0,
            took: None,
            root: false,
        }
    }

    fn left(p: &Parts) -> String {
        render(p).left
    }

    const AURORA: Theme = Theme::Palette { palette: brush_interactive::theme::AURORA, true_color: true };

    // NSH-76
    #[test]
    fn each_part_s_colour_can_be_chosen() {
        let (c, wrong) = colors(Some("dir=green branch=bright-yellow,bold time=#ff8800 status=none nope=red took=sparkle"), Theme::Ansi);
        let given = |part: &str| c.iter().find(|(p, _)| *p == part).unwrap().1;
        let fg = |c: Color| Some(Paint { fg: Some(c), ..Paint::default() });
        assert_eq!(given("dir"), fg(Color::Ansi(2)));
        assert_eq!(given("branch"), Some(Paint { fg: Some(Color::Ansi(11)), bold: true, ..Paint::default() }));
        assert_eq!(given("time"), fg(Color::Rgb(Rgb(255, 136, 0))));
        assert_eq!(given("status"), Some(Paint::default()));
        assert_eq!(given("user"), None, "the rest keep the theme's");
        assert_eq!(wrong, ["nope=red", "took=sparkle"]);
        assert!(colors(Some("none"), AURORA).0.iter().all(|(_, c)| *c == Some(Paint::default())));
        // NSH-90: a #rrggbb at the theme's depth.
        let deep = Theme::Palette { palette: brush_interactive::theme::AURORA, true_color: false };
        assert_eq!(colors(Some("time=#ff8800 user=200"), deep).0[7].1, fg(Color::Fixed(208)));
        assert_eq!(colors(Some("user=200"), deep).0[0].1, fg(Color::Fixed(200)));
        let dir = Path::new("/home/u/proj");
        let p = Parts { show: &["dir", "branch", "status"], theme: Theme::Ansi, colors: &c, branch: Some("main".into()), status: 1, ..parts(dir) };
        assert_eq!(left(&p), "\x1b[32m~/proj\x1b[0m \x1b[1;93mmain\x1b[0m ✘ 1 \x1b[1;31m❯\x1b[0m ");
        // `none` alone: no colours, and no pills.
        let none = colors(Some("none"), AURORA).0;
        assert_eq!(left(&Parts { theme: AURORA, style: Style::Round, colors: &none, show: &["dir"], ..parts(dir) }), "~/proj ❯ ");
    }

    // NSH-73, NSH-93
    #[test]
    fn the_prompt_shows_the_parts_named_where_named() {
        assert_eq!(shown(None).0, DEFAULT);
        let (show, unknown) = shown(Some("time branch user host folder nope newline"));
        assert_eq!(show, ["time", "branch", "user", "host", "folder", "newline"]);
        assert_eq!(unknown, ["nope"]);
        assert_eq!(shown(Some("dir|time")).0, ["dir", "|", "time"]);
        assert_eq!(shown(Some("dir dir | | time")).0, ["dir", "|", "time"]);
        let dir = Path::new("/home/u/proj/neosh");
        let p = Parts { show: &show, branch: Some("main".into()), status: 1, ..parts(dir) };
        assert_eq!(left(&p), "03:02:41 PM main u@box neosh\n❯ ");
        assert_eq!(left(&Parts { show: &["host", "dir"], ..parts(dir) }), "box ~/proj/neosh ❯ ");
        assert_eq!(left(&Parts { show: &["folder"], ..parts(Path::new("/home/u")) }), "~ ❯ ");
        assert_eq!(render(&Parts { show: &[], status: 1, ..parts(dir) }), Prompt { left: "❯ ".into(), right: String::new(), transient: "❯ ".into() });
        assert_eq!(render(&Parts { user: "", ..parts(dir) }).right, "box 03:02:41 PM");
        let right = render(&Parts { show: &["dir", "|", "user", "time"], ..parts(dir) });
        assert_eq!((right.left.as_str(), right.right.as_str()), ("~/proj/neosh ❯ ", "u 03:02:41 PM"));
    }

    // NSH-10, NSH-12, NSH-15, NSH-93
    #[test]
    fn the_prompt_shows_where_which_branch_and_a_failure() {
        let dir = Path::new("/home/u/proj");
        assert_eq!(render(&parts(dir)), Prompt { left: "~/proj\n❯ ".into(), right: "u@box 03:02:41 PM".into(), transient: "❯ ".into() });
        let failed = render(&Parts { branch: Some("main".into()), changed: true, status: 1, took: Some(std::time::Duration::from_secs(64)), ..parts(dir) });
        assert_eq!((failed.left.as_str(), failed.right.as_str()), ("~/proj main *\n❯ ", "✘ 1 ⏱ 1m 4s u@box 03:02:41 PM"));
        assert_eq!(left(&Parts { root: true, ..parts(Path::new("/etc")) }), "/etc\n# ");
        assert_eq!(left(&parts(Path::new("/home/u"))), "~\n❯ ");
        // On one line, a line run keeps it all.
        let one = render(&Parts { show: &["dir", "branch"], branch: Some("main".into()), ..parts(dir) });
        assert_eq!((one.left.as_str(), one.transient.as_str()), ("~/proj main ❯ ", "~/proj main ❯ "));
        // ❯ in the ok colour, after a failure in the error's.
        let ok = left(&Parts { show: &["dir"], theme: AURORA, ..parts(dir) });
        assert!(ok.ends_with(" \x1b[1;38;2;116;211;154m❯\x1b[0m "), "{ok:?}");
        let red = render(&Parts { status: 2, theme: AURORA, ..parts(dir) });
        assert!(red.left.ends_with("\n\x1b[1;38;2;211;116;133m❯\x1b[0m "), "{red:?}");
        assert!(red.right.starts_with("\x1b[38;2;211;116;133m✘ 2\x1b[0m"), "{red:?}");
        assert_eq!(red.transient, "\x1b[1;38;2;211;116;133m❯\x1b[0m ");
        // As text: the directory's last folder bold, the time taken dim.
        let text = render(&Parts { theme: AURORA, took: Some(std::time::Duration::from_secs(12)), ..parts(dir) });
        assert!(text.left.starts_with("\x1b[38;2;76;175;158m~/\x1b[0m\x1b[1;38;2;76;175;158mproj\x1b[0m\n"), "{text:?}");
        assert!(text.right.starts_with("\x1b[38;2;91;101;120m⏱ 12s\x1b[0m \x1b[38;2;152;116;211mu@box\x1b[0m \x1b[38;2;92;146;204m03:02:41 PM\x1b[0m"), "{text:?}");
    }

    // NSH-93
    #[test]
    fn pills_are_joined_in_a_chain_on_each_side() {
        let dir = Path::new("/home/u/proj");
        let p = Parts { theme: AURORA, style: Style::Round, branch: Some("main".into()), status: 1, ..parts(dir) };
        let drawn = render(&p);
        let (dir_c, branch_c, user_c, time_c, err_c, dark) = ("76;175;158", "116;211;154", "152;116;211", "92;146;204", "211;116;133", "13;16;22");
        assert_eq!(
            drawn.left,
            format!(
                "\x1b[38;2;{dir_c}m\u{e0b6}\x1b[0m\x1b[1;38;2;{dark};48;2;{dir_c}m ~/proj \x1b[0m\x1b[38;2;{dir_c};48;2;{branch_c}m\u{e0b0}\x1b[0m\x1b[38;2;{dark};48;2;{branch_c}m main \x1b[0m\x1b[38;2;{branch_c}m\u{e0b4}\x1b[0m\n\x1b[1;38;2;{err_c}m❯\x1b[0m "
            )
        );
        assert_eq!(
            drawn.right,
            format!(
                "\x1b[38;2;{err_c}m\u{e0b6}\x1b[0m\x1b[38;2;{dark};48;2;{err_c}m ✘ 1 \x1b[0m\x1b[38;2;{user_c};48;2;{err_c}m\u{e0b2}\x1b[0m\x1b[38;2;{dark};48;2;{user_c}m u@box \x1b[0m\x1b[38;2;{time_c};48;2;{user_c}m\u{e0b2}\x1b[0m\x1b[38;2;{dark};48;2;{time_c}m 03:02:41 PM \x1b[0m\x1b[38;2;{time_c}m\u{e0b4}\x1b[0m"
            )
        );
        // The time taken: light on grey.
        let slow = render(&Parts { took: Some(std::time::Duration::from_secs(12)), ..p });
        assert!(slow.right.contains("\x1b[38;2;215;222;233;48;2;58;65;82m ⏱ 12s \x1b[0m"), "{slow:?}");
        // Without a Nerd Font: blocks, side by side, with no caps or arrows.
        let square = render(&Parts { style: Style::Square, show: &["dir", "branch"], branch: Some("main".into()), ..parts(dir) });
        assert_eq!(square.left, "~/proj main ❯ ", "no colour, no pills");
        let square = render(&Parts { theme: AURORA, style: Style::Square, show: &["dir", "branch"], branch: Some("main".into()), ..parts(dir) });
        assert_eq!(
            square.left,
            format!("\x1b[1;38;2;{dark};48;2;{dir_c}m ~/proj \x1b[0m\x1b[38;2;{dark};48;2;{branch_c}m main \x1b[0m \x1b[1;38;2;{branch_c}m❯\x1b[0m ")
        );
        // NSH-76: a colour given is the pill's.
        let (c, _) = colors(Some("dir=#ff8800"), AURORA);
        let given = left(&Parts { theme: AURORA, style: Style::Square, colors: &c, show: &["dir"], ..parts(dir) });
        assert!(given.starts_with(&format!("\x1b[38;2;{dark};48;2;255;136;0m ~/proj \x1b[0m")), "{given:?}");
        // NSH-92: the terminal's own 16.
        let ansi = left(&Parts { theme: Theme::Ansi, style: Style::Square, show: &["dir"], ..parts(dir) });
        assert_eq!(ansi, "\x1b[1;30;44m ~/proj \x1b[0m \x1b[1;32m❯\x1b[0m ");
    }

    // NSH-93
    #[test]
    fn what_does_not_fit_on_the_right_is_left_out() {
        let dir = Path::new("/home/u/proj");
        let at = |width| render(&Parts { width: Some(width), status: 1, took: Some(std::time::Duration::from_secs(12)), ..parts(dir) }).right;
        assert_eq!(at(40), "✘ 1 ⏱ 12s u@box 03:02:41 PM");
        assert_eq!(at(30), "✘ 1 ⏱ 12s 03:02:41 PM");
        assert_eq!(at(20), "✘ 1 ⏱ 12s");
        assert_eq!(at(12), "✘ 1");
        assert_eq!(at(9), "");
        assert_eq!(columns("\x1b[1;38;2;1;2;3m\u{e0b6} ✘ 1 \x1b[0m"), 6);
        let p = Prompt { left: "a\n❯ ".into(), right: "r".into(), transient: "❯ ".into() };
        assert_eq!(p.shown(10), "a        r\n❯ ");
    }

    // NSH-93
    #[test]
    fn the_style_is_round_where_a_nerd_font_is_known() {
        assert_eq!(Style::from_setting(None, true), Style::Round);
        assert_eq!(Style::from_setting(None, false), Style::Square);
        assert_eq!(Style::from_setting(Some("Round"), false), Style::Round);
        assert_eq!(Style::from_setting(Some("text"), true), Style::Text);
        assert_eq!(Style::from_setting(Some("square"), true), Style::Square);
        assert_eq!(Style::from_setting(Some("nope"), false), Style::Square);
        let now = clock();
        assert!(now.len() == 11 && (now.ends_with(" AM") || now.ends_with(" PM")), "{now}");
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
