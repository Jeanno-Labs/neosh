//! NSH-105 to NSH-112: starship draws neosh's prompt. neosh runs it itself,
//! as `starship init bash` would from bash, and hands what it prints to the
//! line editor: the left, the right, and the `❯` a line run is left with.
//! neosh's own look is a starship config neosh writes for each palette.

use brush_interactive::theme::{Color, Paint, Role, Theme};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// NSH-93: how the pills are drawn.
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

    fn name(self) -> &'static str {
        match self {
            Self::Round => "round",
            Self::Square => "square",
            Self::Text => "text",
        }
    }
}

/// NSH-93: Nerd Font's round caps and powerline arrows.
const CAP_START: char = '\u{e0b6}';
const CAP_END: char = '\u{e0b4}';
const ARROW_RIGHT: char = '\u{e0b0}';
const ARROW_LEFT: char = '\u{e0b2}';

/// NSH-106: an escape that changes nothing (normal intensity), so git's
/// changes mark `*` once however many kinds there are.
const NOTHING: &str = "\x1b\\[22m";

/// NSH-106: the profile neosh's config draws the right side with, by
/// whether the last command failed and took 5 seconds or more.
pub fn profile(status: i32, took: Option<Duration>) -> &'static str {
    let slow = took.is_some_and(|t| t >= Duration::from_secs(5));
    match (status != 0, slow) {
        (false, false) => "right",
        (true, false) => "right-failed",
        (false, true) => "right-slow",
        (true, true) => "right-failed-slow",
    }
}

/// A colour as starship's config writes it.
fn color(c: Color) -> String {
    const NAMES: [&str; 8] = ["black", "red", "green", "yellow", "blue", "purple", "cyan", "white"];
    match c {
        Color::Rgb(rgb) => rgb.hex(),
        Color::Fixed(n) => n.to_string(),
        Color::Ansi(n) if n >= 8 => format!("bright-{}", NAMES[usize::from(n % 8)]),
        Color::Ansi(n) => NAMES[usize::from(n % 8)].to_string(),
    }
}

/// A paint as a starship style, `bold fg:#0d1016 bg:#5a9fc0`.
fn style(p: Paint) -> String {
    let mut words: Vec<String> = [(p.bold, "bold"), (p.dim, "dimmed"), (p.italic, "italic"), (p.underline, "underline"), (p.reverse, "inverted")]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, w)| (*w).to_string())
        .collect();
    words.extend(p.fg.map(|c| format!("fg:{}", color(c))));
    words.extend(p.bg.map(|c| format!("bg:{}", color(c))));
    words.join(" ")
}

/// `text` in `style`, as a starship format string; bare with no style.
fn styled(text: &str, style: &str) -> String {
    if style.is_empty() { text.to_string() } else { format!("[{text}]({style})") }
}

/// A TOML string.
fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// NSH-106: neosh's prompt as a starship config: on the first line the
/// directory and branch (`*` when tracked files changed), on the right a
/// failed status, the time a slow command took, user@host and the time,
/// and `❯` below; pills in the palette's colours, round or square, or
/// coloured text (plain with `NO_COLOR`).
pub fn config(theme: Theme, look: Style) -> String {
    let plain = theme == Theme::Plain;
    let look = if plain { Style::Text } else { look };
    let pills = look != Style::Text;
    let round = look == Style::Round;
    // Each part's style, and the colour behind it.
    let part = |role: Role| -> (String, String) {
        if pills {
            let p = theme.pill(role).unwrap_or_default();
            (style(p), p.bg.map(color).unwrap_or_default())
        } else if plain {
            (String::new(), String::new())
        } else {
            (style(theme.paint(role)), String::new())
        }
    };
    let (dir, dir_bg) = part(Role::Dir);
    let (branch, branch_bg) = part(Role::Branch);
    let (status, status_bg) = part(Role::Status);
    let (took, took_bg) = part(Role::Took);
    let (user, user_bg) = part(Role::User);
    let (time, time_bg) = part(Role::Time);
    let pad = if pills { " " } else { "" };
    let fg = |bg: &str| format!("fg:{bg}");
    let join = |glyph: char, fg: &str, bg: &str| format!("[{glyph}](fg:{fg} bg:{bg})");
    // The left: the directory, then the branch when in a repository.
    let (dir_end, dir_join, branch_end) = if round {
        (styled(&CAP_END.to_string(), &fg(&dir_bg)), join(ARROW_RIGHT, &dir_bg, &branch_bg), styled(&CAP_END.to_string(), &fg(&branch_bg)))
    } else {
        Default::default()
    };
    let start = if round { styled(&CAP_START.to_string(), &fg(&dir_bg)) } else { String::new() };
    let branch_pad = if pills { styled(" ", &format!("bg:{branch_bg}")) } else { String::new() };
    let format = format!("{start}$directory($git_branch$git_commit$git_status{branch_pad}{branch_end})\n$character");
    // The right: a chain of the parts there are.
    let user_at = "$username$hostname";
    let chain = |parts: &[(&str, &str)]| -> String {
        if !round {
            return parts.iter().map(|(vars, _)| *vars).collect();
        }
        let mut out = styled(&CAP_START.to_string(), &fg(parts[0].1));
        for (i, (vars, bg)) in parts.iter().enumerate() {
            if i > 0 {
                out.push_str(&join(ARROW_LEFT, bg, parts[i - 1].1));
            }
            out.push_str(vars);
        }
        out + &styled(&CAP_END.to_string(), &fg(parts[parts.len() - 1].1))
    };
    let (s, d, u, t) = (("$status", status_bg.as_str()), ("$cmd_duration", took_bg.as_str()), (user_at, user_bg.as_str()), ("$time", time_bg.as_str()));
    let profiles = [("right", chain(&[u, t])), ("right-failed", chain(&[s, u, t])), ("right-slow", chain(&[d, u, t])), ("right-failed-slow", chain(&[s, d, u, t]))];
    let right_format = if round { format!("$status$cmd_duration{}", profiles[0].1) } else { profiles[3].1.clone() };
    // `❯` in the ok colour, the error's after a failure; `❮` in vi's normal mode.
    let ok = if plain { String::new() } else { style(theme.paint(Role::Ok)) };
    let failed = if plain { String::new() } else { style(Paint { bold: true, ..theme.paint(Role::Status) }) };
    let sep = if pills { "" } else { " " };
    let name = match theme {
        Theme::Palette { palette, true_color } => format!("the {} palette{}", palette.name, if true_color { "" } else { " in 256 colours" }),
        Theme::Ansi => "the terminal's own colours".to_string(),
        Theme::Plain => "no colours".to_string(),
    };
    let mut out = format!(
        "# neosh's prompt for starship: {name}, {}.\n\
         # neosh writes this file, and writes it again when it changes. To make\n\
         # the prompt your own, copy it to ~/.config/starship.toml and choose\n\
         # \"your starship config\" in neosh --setup (NEOSH_STARSHIP=yours).\n\
         # neosh draws the right side with one of the profiles below, by whether\n\
         # the last command failed and took 5 seconds or more.\n\n",
        look.name()
    );
    let mut set = |table: &str, pairs: &[(&str, String)]| {
        if !table.is_empty() {
            out.push_str(&format!("\n[{table}]\n"));
        }
        for (key, value) in pairs {
            out.push_str(&format!("{key} = {value}\n"));
        }
    };
    set("", &[("add_newline", "false".into()), ("format", quoted(&format)), ("right_format", quoted(&right_format))]);
    set("profiles", &profiles.iter().map(|(n, f)| (*n, quoted(f))).collect::<Vec<_>>());
    let module = |text: String, style: &str| quoted(&styled(&text, style));
    set(
        "directory",
        &[
            ("format", quoted(&format!("{}{dir_end}", styled(&format!("{pad}$path{pad}"), "$style")))),
            ("repo_root_format", quoted(&format!("{}{dir_join}", styled(&format!("{pad}$before_root_path$repo_root$path{pad}"), "$style")))),
            ("style", quoted(&dir)),
            ("repo_root_style", quoted(&dir)),
            ("before_repo_root_style", quoted(&dir)),
            ("truncation_length", "0".into()),
            ("truncate_to_repo", "false".into()),
            ("read_only", quoted("")),
        ],
    );
    set("git_branch", &[("format", module(" $branch".into(), "$style")), ("style", quoted(&branch)), ("only_attached", "true".into())]);
    set("git_commit", &[("format", module(" $hash".into(), "$style")), ("style", quoted(&branch))]);
    set(
        "git_status",
        &[
            ("format", quoted(&format!("({})", styled(" *$modified$staged$renamed$deleted", "$style")))),
            ("style", quoted(&branch)),
            ("modified", quoted(NOTHING)),
            ("staged", quoted(NOTHING)),
            ("renamed", quoted(NOTHING)),
            ("deleted", quoted(NOTHING)),
            ("ignore_submodules", "true".into()),
        ],
    );
    set("status", &[("disabled", "false".into()), ("format", quoted(&format!("{}{sep}", styled(&format!("{pad}✘ $status{pad}"), "$style")))), ("style", quoted(&status))]);
    set(
        "cmd_duration",
        &[("min_time", "5000".into()), ("format", quoted(&format!("{}{sep}", styled(&format!("{pad}⏱ $duration{pad}"), "$style")))), ("style", quoted(&took))],
    );
    set(
        "username",
        &[("show_always", "true".into()), ("format", module(format!("{pad}$user@"), "$style")), ("style_user", quoted(&user)), ("style_root", quoted(&user))],
    );
    set(
        "hostname",
        &[("ssh_only", "false".into()), ("format", quoted(&format!("{}{sep}", styled(&format!("$hostname{pad}"), "$style")))), ("style", quoted(&user))],
    );
    set("time", &[("disabled", "false".into()), ("time_format", quoted("%I:%M:%S %p")), ("format", module(format!("{pad}$time{pad}"), "$style")), ("style", quoted(&time))]);
    set("character", &[("success_symbol", quoted(&styled("❯", &ok))), ("error_symbol", quoted(&styled("❯", &failed))), ("vimcmd_symbol", quoted(&styled("❮", &ok)))]);
    out
}

/// NSH-106: the config's file name for `theme` drawn so.
pub fn file_name(theme: Theme, look: Style) -> String {
    match theme {
        Theme::Plain => "plain.toml".to_string(),
        Theme::Ansi => format!("ansi-{}.toml", look.name()),
        Theme::Palette { palette, true_color } => format!("{}{}-{}.toml", palette.name, if true_color { "" } else { "-256" }, look.name()),
    }
}

/// NSH-106: where neosh keeps its configs: `~/.config/neosh/starship`.
pub fn dir(home: &Path, xdg: Option<&Path>) -> PathBuf {
    xdg.map_or_else(|| home.join(".config"), Path::to_path_buf).join("neosh/starship")
}

/// NSH-106: neosh's config for `theme` drawn so, written in `dir` unless
/// it is there as it should be; checked once per neosh.
pub fn ensure(dir: &Path, theme: Theme, look: Style) -> std::io::Result<PathBuf> {
    static WRITTEN: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    let path = dir.join(file_name(theme, look));
    let mut written = WRITTEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if written.contains(&path) {
        return Ok(path);
    }
    let text = config(theme, look);
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        std::fs::create_dir_all(dir)?;
        // Another neosh may be reading it: written whole, then put in place.
        let part = path.with_extension(format!("toml.{}", std::process::id()));
        std::fs::write(&part, &text)?;
        std::fs::rename(&part, &path)?;
    }
    written.push(path.clone());
    Ok(path)
}

/// NSH-105: what starship is asked to draw.
pub struct Ask<'a> {
    pub bin: &'a Path,
    /// neosh's config; `None` for the one starship finds itself (yours).
    pub config: Option<&'a Path>,
    pub dir: &'a Path,
    /// The shell's exported variables.
    pub env: Vec<(String, String)>,
    pub status: i32,
    pub pipestatus: Vec<i32>,
    pub took: Option<Duration>,
    pub jobs: usize,
    pub width: u16,
    /// NSH-88: vi mode, for the `❯` of its normal mode.
    pub vi: bool,
}

/// NSH-105: the prompt starship drew.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    pub left: String,
    pub right: String,
    /// `starship module character`: what a line run is left with.
    pub transient: String,
    /// The left in vi's normal mode, when its `❯` can be told apart.
    pub normal: Option<String>,
}

/// NSH-105: a number starship keeps its session's logs by, one per neosh.
fn session_key() -> &'static str {
    static KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    KEY.get_or_init(|| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        format!("{:016}", (now ^ (u128::from(std::process::id()) << 40)) % 10_u128.pow(16))
    })
}

/// NSH-105: starship's prompt for each ask, run at once, each process
/// given `wait` to answer; `None` for one that did not.
pub fn draw_all(asks: &[Ask], wait: Duration) -> Vec<Option<Drawn>> {
    let run = |ask: &Ask, shell: &str, args: &[String]| -> Option<Child> {
        let mut command = Command::new(ask.bin);
        command.args(args).env_clear().envs(ask.env.iter().map(|(k, v)| (k, v)));
        command.env("STARSHIP_SHELL", shell).env("STARSHIP_SESSION_KEY", session_key()).env("PWD", ask.dir).current_dir(ask.dir);
        if let Some(config) = ask.config {
            command.env("STARSHIP_CONFIG", config);
        }
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()
    };
    let started: Vec<[Option<Child>; 4]> = asks
        .iter()
        .map(|ask| {
            let pipestatus: Vec<String> = ask.pipestatus.iter().map(i32::to_string).collect();
            let mut args = vec![format!("--terminal-width={}", ask.width), format!("--status={}", ask.status), format!("--jobs={}", ask.jobs)];
            if !pipestatus.is_empty() {
                args.push(format!("--pipestatus={}", pipestatus.join(" ")));
            }
            if let Some(took) = ask.took {
                args.push(format!("--cmd-duration={}", took.as_millis()));
            }
            if let Some((_, level)) = ask.env.iter().find(|(k, _)| k == "SHLVL") {
                args.push(format!("--shlvl={level}"));
            }
            let with = |first: &[&str]| first.iter().map(|s| (*s).to_string()).chain(args.iter().cloned()).collect::<Vec<_>>();
            let right = match ask.config {
                Some(_) => with(&["prompt", "--profile", profile(ask.status, ask.took)]),
                None => with(&["prompt", "--right"]),
            };
            let status = format!("--status={}", ask.status);
            [
                run(ask, "bash", &with(&["prompt"])),
                run(ask, "bash", &right),
                run(ask, "bash", &["module".into(), "character".into(), status.clone()]),
                // Starship tells vi's normal mode for zsh, not bash.
                ask.vi.then(|| run(ask, "zsh", &["module".into(), "character".into(), status, "--keymap=vicmd".into()])).flatten(),
            ]
        })
        .collect();
    let until = Instant::now() + wait;
    started
        .into_iter()
        .map(|children| {
            let [left, right, transient, normal] = children.map(|c| c.and_then(|c| finish(c, until)));
            let (left, right, transient) = (left?, right?, transient?);
            let normal = normal.and_then(|n| left.strip_suffix(transient.as_str()).map(|head| format!("{head}{n}")));
            Some(Drawn { left, right, transient, normal })
        })
        .collect()
}

/// NSH-105: one prompt.
pub fn draw(ask: &Ask, wait: Duration) -> Option<Drawn> {
    draw_all(std::slice::from_ref(ask), wait).pop().flatten()
}

/// What a starship process printed, as the terminal is to show it; `None`
/// when it failed or did not finish by `until` (then it is stopped).
fn finish(mut child: Child, until: Instant) -> Option<String> {
    loop {
        match child.try_wait() {
            Ok(Some(done)) => {
                let mut said = Vec::new();
                std::io::Read::read_to_end(&mut child.stdout.take()?, &mut said).ok()?;
                return done.success().then(|| unescape(&String::from_utf8_lossy(&said)));
            }
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(1)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// NSH-105: starship's output for bash as it is shown: without the `\[`
/// and `\]` around escapes, and `\\`, `\$` and `` \` `` as themselves.
pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[' | ']') => {}
            Some(n @ ('\\' | '$' | '`')) => out.push(n),
            Some(n) => {
                out.push('\\');
                out.push(n);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// NSH-108: what `starship init bash` sets up, done in neosh instead: its
/// hooks do nothing, `PROMPT_COMMAND` is what it was before, and its timer
/// is taken out of `PS0`.
pub const UNDO_INIT: &str = "starship_precmd() { :; }; starship_preexec() { :; }; starship_preexec_all() { :; }
if [[ \"${PROMPT_COMMAND-}\" == starship_precmd ]]; then PROMPT_COMMAND=\"${STARSHIP_PROMPT_COMMAND-}\"; fi";

/// NSH-108: the timer `starship init bash` puts in `PS0`.
pub const PS0_TIMER: &str = "${STARSHIP_START_TIME:$((STARSHIP_START_TIME=\"$(starship_preexec_ps0)\",STARSHIP_PREEXEC_READY=0,0)):0}";

/// NSH-109: whether a `PS1` is starship's, set by the rc (`$(starship prompt)`).
pub fn is_starship_ps1(ps1: &str) -> bool {
    ps1.contains("starship prompt") || ps1.contains("::STARSHIP::")
}

/// Text without its colours.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use brush_interactive::theme::{AURORA, DEFAULT};

    const OCEAN: Theme = Theme::Palette { palette: DEFAULT, true_color: true };

    // NSH-105
    #[test]
    fn starship_s_bash_escapes_are_taken_out() {
        assert_eq!(unescape("\\[\x1b[1;32m\\]a\\$b\\`c\\\\d\\[\x1b[0m\\] "), "\x1b[1;32ma$b`c\\d\x1b[0m ");
        assert_eq!(unescape("50\\% \\n"), "50\\% \\n");
        assert_eq!(strip_ansi("\x1b[1;38;2;1;2;3m❯\x1b[0m "), "❯ ");
    }

    // NSH-106
    #[test]
    fn the_right_is_drawn_by_failure_and_time_taken() {
        let s = Duration::from_secs;
        assert_eq!(profile(0, None), "right");
        assert_eq!(profile(1, Some(s(4))), "right-failed");
        assert_eq!(profile(0, Some(s(5))), "right-slow");
        assert_eq!(profile(130, Some(s(64))), "right-failed-slow");
    }

    // NSH-106
    #[test]
    fn neosh_s_config_is_its_pills_in_the_palette_s_colours() {
        let round = config(Theme::Palette { palette: AURORA, true_color: true }, Style::Round);
        let (dir, branch, user, time, err, dark) = ("#4caf9e", "#74d39a", "#9874d3", "#5c92cc", "#d37485", "#0d1016");
        assert!(round.contains(&format!("format = \"[\u{e0b6}](fg:{dir})$directory($git_branch$git_commit$git_status[ ](bg:{branch})[\u{e0b4}](fg:{branch}))\\n$character\"")), "{round}");
        assert!(round.contains(&format!("repo_root_format = \"[ $before_root_path$repo_root$path ]($style)[\u{e0b0}](fg:{dir} bg:{branch})\"")), "{round}");
        assert!(round.contains(&format!("format = \"[ $path ]($style)[\u{e0b4}](fg:{dir})\"")), "{round}");
        assert!(round.contains(&format!("style = \"bold fg:{dark} bg:{dir}\"")), "{round}");
        assert!(
            round.contains(&format!(
                "right-failed = \"[\u{e0b6}](fg:{err})$status[\u{e0b2}](fg:{user} bg:{err})$username$hostname[\u{e0b2}](fg:{time} bg:{user})$time[\u{e0b4}](fg:{time})\""
            )),
            "{round}"
        );
        assert!(round.contains("right-failed-slow = \"[\u{e0b6}](fg:#d37485)$status[\u{e0b2}](fg:#3a4152 bg:#d37485)$cmd_duration[\u{e0b2}](fg:#9874d3 bg:#3a4152)"), "{round}");
        assert!(round.contains("modified = \"\\u001b\\\\[22m\""), "{round}");
        assert!(round.contains("time_format = \"%I:%M:%S %p\""), "{round}");
        assert!(round.contains(&format!("success_symbol = \"[❯](bold fg:{branch})\"")) && round.contains(&format!("error_symbol = \"[❯](bold fg:{err})\"")), "{round}");
        // Square: no caps or arrows.
        let square = config(OCEAN, Style::Square);
        assert!(!square.contains('\u{e0b6}') && !square.contains('\u{e0b0}'), "{square}");
        assert!(square.contains("right-failed-slow = \"$status$cmd_duration$username$hostname$time\""), "{square}");
        // 256 colours, the terminal's own, and none.
        let deep = config(Theme::Palette { palette: DEFAULT, true_color: false }, Style::Square);
        assert!(deep.contains(&format!("bg:{}\"", DEFAULT.dir.xterm256())) && !deep.contains("bg:#"), "{deep}");
        let ansi = config(Theme::Ansi, Style::Square);
        assert!(ansi.contains("style = \"bold fg:black bg:blue\""), "{ansi}");
        let plain = config(Theme::Plain, Style::Round);
        assert!(plain.contains("success_symbol = \"❯\"") && plain.contains("format = \"[$path]($style)\"") && !plain.contains("fg:"), "{plain}");
        assert_eq!(file_name(OCEAN, Style::Round), "ocean-round.toml");
        assert_eq!(file_name(Theme::Palette { palette: DEFAULT, true_color: false }, Style::Square), "ocean-256-square.toml");
        assert_eq!(file_name(Theme::Plain, Style::Round), "plain.toml");
    }

    // NSH-93
    #[test]
    fn the_style_is_round_where_a_nerd_font_is_known() {
        assert_eq!(Style::from_setting(None, true), Style::Round);
        assert_eq!(Style::from_setting(None, false), Style::Square);
        assert_eq!(Style::from_setting(Some("Round"), false), Style::Round);
        assert_eq!(Style::from_setting(Some("text"), true), Style::Text);
        assert_eq!(Style::from_setting(Some("nope"), false), Style::Square);
    }

    // NSH-106
    #[test]
    fn the_config_is_written_once_and_kept() {
        let top = std::env::temp_dir().join(format!("neosh-starship-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let path = ensure(&top, OCEAN, Style::Square).unwrap();
        assert_eq!(path, top.join("ocean-square.toml"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), config(OCEAN, Style::Square));
        assert_eq!(std::fs::read_dir(&top).unwrap().count(), 1, "no part left");
        std::fs::remove_dir_all(&top).unwrap();
    }

    // NSH-105, NSH-106: the real starship, where it is installed, reads each
    // config without a word and draws its pills.
    #[test]
    fn the_real_starship_draws_neosh_s_configs() {
        let Some(bin) = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("starship")).find(|b| b.is_file())) else {
            eprintln!("starship is not installed; not checked");
            return;
        };
        let top = std::env::temp_dir().join(format!("neosh-real-starship-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir_all(top.join("cache")).unwrap();
        let ansi = Theme::Ansi;
        for (theme, look) in [(OCEAN, Style::Round), (OCEAN, Style::Square), (ansi, Style::Square), (Theme::Plain, Style::Text)] {
            let config = ensure(&top, theme, look).unwrap();
            for profile in ["", "right", "right-failed", "right-slow", "right-failed-slow"] {
                let mut command = Command::new(&bin);
                command.args(["prompt", "--status=1", "--cmd-duration=6000"]);
                if !profile.is_empty() {
                    command.args(["--profile", profile]);
                }
                let out = command.env("STARSHIP_CONFIG", &config).env("STARSHIP_SHELL", "bash").env("STARSHIP_LOG", "warn").env("STARSHIP_CACHE", top.join("cache")).current_dir(&top).output().unwrap();
                assert!(out.status.success() && out.stderr.is_empty(), "{} {profile}: {}", file_name(theme, look), String::from_utf8_lossy(&out.stderr));
            }
        }
        let ask = Ask { bin: &bin, config: Some(&ensure(&top, OCEAN, Style::Round).unwrap()), dir: &top, env: Vec::new(), status: 1, pipestatus: vec![1], took: Some(Duration::from_secs(6)), jobs: 0, width: 200, vi: true };
        let drawn = draw(&ask, Duration::from_secs(5)).unwrap();
        assert!(drawn.left.contains(CAP_START) && drawn.left.contains(CAP_END) && drawn.left.ends_with("\x1b[0m "), "{drawn:?}");
        assert!(!drawn.left.contains("\\["), "unescaped: {drawn:?}");
        let right = strip_ansi(&drawn.right);
        assert!(right.contains("✘ 1") && right.contains("6s") && right.contains(ARROW_LEFT), "{right}");
        assert_eq!(strip_ansi(&drawn.transient), "❯ ");
        assert_eq!(drawn.normal.as_deref().map(strip_ansi).as_deref().and_then(|n| n.rsplit('\n').next()), Some("❮ "), "{drawn:?}");
        std::fs::remove_dir_all(&top).unwrap();
    }
}
