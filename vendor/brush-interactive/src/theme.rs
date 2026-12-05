//! neosh: its colours, in one place (NSH-90 to NSH-92). Nine muted palettes,
//! Ocean the default, chosen with `NEOSH_THEME=<name>`; drawn in 24-bit
//! colour where `COLORTERM` says the terminal can, else in the nearest of
//! xterm's 256. `NEOSH_THEME=ansi` draws with the terminal's own 16 instead,
//! and `NO_COLOR` with none.

/// A 24-bit colour, `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// `#rrggbb`.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// NSH-90: the nearest of xterm's 256 colours: one of its 6×6×6 cube or
    /// its greys, never the 16 a terminal sets itself.
    pub fn xterm256(self) -> u8 {
        const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
        let near = |v: u8| {
            (0..6)
                .min_by_key(|&i: &usize| (i32::from(LEVELS[i]) - i32::from(v)).abs())
                .unwrap_or(0)
        };
        let (r, g, b) = (near(self.0), near(self.1), near(self.2));
        let cube = Self(LEVELS[r], LEVELS[g], LEVELS[b]);
        let mean = (u32::from(self.0) + u32::from(self.1) + u32::from(self.2)) / 3;
        let step = (mean.saturating_sub(3) / 10).min(23);
        let level = u8::try_from(8 + 10 * step).unwrap_or(238);
        let grey = Self(level, level, level);
        let cube_index = u8::try_from(16 + 36 * r + 6 * g + b).unwrap_or(231);
        let grey_index = u8::try_from(232 + step).unwrap_or(255);
        if self.distance(grey) < self.distance(cube) {
            grey_index
        } else {
            cube_index
        }
    }

    /// A fifth of the way to white: a terminal's bright colour (NSH-94).
    pub fn lighter(self) -> Self {
        let up = |v: u8| v + u8::try_from((u16::from(255 - v) + 2) / 5).unwrap_or(0);
        Self(up(self.0), up(self.1), up(self.2))
    }

    fn distance(self, other: Self) -> i32 {
        let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
        d(self.0, other.0) + d(self.1, other.1) + d(self.2, other.2)
    }
}

/// NSH-90: the colours every palette shares.
pub mod shared {
    use super::Rgb;

    /// The background, in the terminal profiles setup writes (NSH-94); the
    /// text on the prompt's pills; the menu's chosen candidate.
    pub const BACKGROUND: Rgb = Rgb(0x0d, 0x10, 0x16);
    /// Text: arguments, completions; the time-taken pill's text.
    pub const FOREGROUND: Rgb = Rgb(0xd7, 0xde, 0xe9);
    /// What is said quietly: comments, descriptions, hints, notes.
    pub const DIM: Rgb = Rgb(0x5b, 0x65, 0x78);
    /// Quoted strings.
    pub const STRING: Rgb = Rgb(0xd7, 0xad, 0x7f);
    /// Flags and options (`-l`, `--all`), `$( … )`.
    pub const FLAG: Rgb = Rgb(0x97, 0xd0, 0xdd);
    /// A failed status, `❯` after a failure, a command that is not there.
    pub const ERROR: Rgb = Rgb(0xd3, 0x74, 0x85);
    /// The time-taken pill.
    pub const TOOK: Rgb = Rgb(0x3a, 0x41, 0x52);
    /// The terminal's black, in the profiles.
    pub const DARK: Rgb = Rgb(0x1c, 0x22, 0x30);
    /// Selected text, in the profiles.
    pub const SELECTION: Rgb = Rgb(0x26, 0x30, 0x45);
}

/// NSH-90: a palette: the colours that tell one from another.
#[derive(Debug, PartialEq, Eq)]
pub struct Palette {
    /// Its name, for `NEOSH_THEME`.
    pub name: &'static str,
    /// The directory, and directories in the completion menu.
    pub dir: Rgb,
    /// The git branch.
    pub branch: Rgb,
    /// `user@host`.
    pub user: Rgb,
    /// The time.
    pub time: Rgb,
    /// `❯` after a success, a command that is there.
    pub ok: Rgb,
    /// NSH-91: navi's accent.
    pub navi: Rgb,
    /// The completion menu's chosen candidate.
    pub select: Rgb,
}

const fn palette(name: &'static str, c: [u32; 7]) -> Palette {
    const fn rgb(n: u32) -> Rgb {
        let [_, r, g, b] = n.to_be_bytes();
        Rgb(r, g, b)
    }
    Palette { name, dir: rgb(c[0]), branch: rgb(c[1]), user: rgb(c[2]), time: rgb(c[3]), ok: rgb(c[4]), navi: rgb(c[5]), select: rgb(c[6]) }
}

/// NSH-90: the nine palettes, Ocean first and the default: directory,
/// branch, user@host, time, ok, navi, menu selection.
pub const PALETTES: [Palette; 9] = [
    palette("ocean", [0x5a9fc0, 0x6fb7b0, 0x9a8fd0, 0x6c87c4, 0x7fc4b0, 0x9a8fd0, 0x5a9fc0]),
    palette("aurora", [0x4caf9e, 0x74d39a, 0x9874d3, 0x5c92cc, 0x74d39a, 0x9874d3, 0x4caf9e]),
    palette("glacier", [0x84a9cf, 0xa3c4dc, 0xd6a0b0, 0x6b8fc2, 0xa3c4dc, 0xd6a0b0, 0x84a9cf]),
    palette("sage", [0x7a9e7e, 0xa3a86b, 0xc49a6c, 0x8fb39a, 0x9cc4a6, 0xc49a6c, 0x7a9e7e]),
    palette("desert", [0xd39c5f, 0x9fae86, 0xc97b63, 0xcdb77e, 0x9fae86, 0xc97b63, 0xd39c5f]),
    palette("dusk", [0xc98fa6, 0xd8c08f, 0xa58bc4, 0xd9a38a, 0xb5c98f, 0xa58bc4, 0xc98fa6]),
    palette("sakura", [0xa79fd6, 0x8fb0d9, 0xe3a1b5, 0xc99bc9, 0xa8d4b0, 0xe3a1b5, 0xa79fd6]),
    palette("lavender", [0x9c8fd1, 0xc99bb8, 0xd6a9a9, 0xb591c9, 0x9fd1b5, 0xc99bb8, 0xb591c9]),
    palette("retro", [0xd79a55, 0x7c9c86, 0xc4694f, 0xc7b46a, 0xa9c08a, 0xc4694f, 0xd79a55]),
];

/// NSH-90: Ocean, the default.
pub const DEFAULT: &Palette = &PALETTES[0];

/// NSH-90: Aurora.
pub const AURORA: &Palette = &PALETTES[1];

impl Palette {
    /// NSH-92: the palette named so, in any case.
    pub fn named(name: &str) -> Option<&'static Self> {
        PALETTES.iter().find(|p| p.name.eq_ignore_ascii_case(name.trim()))
    }

    /// NSH-94: the terminal's 16 colours in setup's profiles: black, red,
    /// green, yellow, blue, magenta, cyan, white, then their bright ones, a
    /// fifth of the way to white (bright black is the dim grey). Green is
    /// the ok colour, magenta navi's, cyan the directory's, blue the time's.
    pub fn ansi16(&self) -> [Rgb; 16] {
        use shared::{DARK, DIM, ERROR, FOREGROUND, STRING};
        let base = [DARK, ERROR, self.ok, STRING, self.time, self.navi, self.dir, FOREGROUND];
        let mut all = [DIM; 16];
        for (i, c) in base.iter().enumerate() {
            all[i] = *c;
            if i > 0 {
                all[i + 8] = c.lighter();
            }
        }
        all
    }
}
/// A colour as the terminal is told it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    /// 24-bit.
    Rgb(Rgb),
    /// One of xterm's 256.
    Fixed(u8),
    /// One of the terminal's own 16, 0 to 15.
    Ansi(u8),
}

impl Color {
    fn sgr(self, fg: bool) -> String {
        match self {
            Self::Rgb(Rgb(r, g, b)) => format!("{};2;{r};{g};{b}", if fg { 38 } else { 48 }),
            Self::Fixed(n) => format!("{};5;{n}", if fg { 38 } else { 48 }),
            Self::Ansi(n) => {
                let n = u16::from(n.min(15));
                let base = match (fg, n < 8) {
                    (true, true) => 30,
                    (true, false) => 82,
                    (false, true) => 40,
                    (false, false) => 92,
                };
                (base + n).to_string()
            }
        }
    }
}

/// How a piece of text is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Paint {
    /// The text's colour.
    pub fg: Option<Color>,
    /// The colour behind it.
    pub bg: Option<Color>,
    /// Bold.
    pub bold: bool,
    /// Faint.
    pub dim: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Colours swapped.
    pub reverse: bool,
}

/// NSH-138: whether a terminal of this `TERM` draws italics. `screen` (tmux's
/// default) and the Linux console have none, and tmux draws them reversed:
/// highlighted.
pub fn italics_for(term: Option<&str>) -> bool {
    !term.is_some_and(|t| t.starts_with("screen") || t == "linux")
}

/// NSH-138: whether this terminal draws italics, by the `TERM` neosh started with.
pub fn italics() -> bool {
    static ITALICS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ITALICS.get_or_init(|| italics_for(std::env::var("TERM").ok().as_deref()))
}

impl Paint {
    /// The SGR parameters, `1;38;2;61;242;255`; empty for none.
    pub fn sgr(&self) -> String {
        let mut codes: Vec<String> = [(self.bold, "1"), (self.dim, "2"), (self.italic && italics(), "3"), (self.underline, "4"), (self.reverse, "7")]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, c)| (*c).to_string())
            .collect();
        codes.extend(self.fg.map(|c| c.sgr(true)));
        codes.extend(self.bg.map(|c| c.sgr(false)));
        codes.join(";")
    }

    /// `text` drawn so, and everything reset after it.
    pub fn paint(&self, text: &str) -> String {
        match self.sgr() {
            s if s.is_empty() => text.to_owned(),
            s => format!("\x1b[{s}m{text}\x1b[0m"),
        }
    }
}

/// What is drawn, each given its paint by the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The prompt's user and host.
    User,
    /// The prompt's directory.
    Dir,
    /// The prompt's git branch.
    Branch,
    /// The prompt's time a slow command took.
    Took,
    /// The prompt's failed status.
    Status,
    /// The prompt's clock.
    Time,
    /// NSH-93: the prompt's `❯` after a success.
    Ok,
    /// Text on the line: an argument.
    Text,
    /// A comment.
    Comment,
    /// `$(( … ))`.
    Arithmetic,
    /// `$name`, `${…}`, `~`.
    Parameter,
    /// `$( … )`.
    Substitution,
    /// Quoted text.
    Quoted,
    /// `|`, `&&`, `;`.
    Operator,
    /// `name=value`.
    Assignment,
    /// A flag or option, `-l`.
    Option,
    /// A function defined.
    Function,
    /// A keyword, `if`.
    Keyword,
    /// A builtin.
    Builtin,
    /// An alias.
    Alias,
    /// A program on `PATH`.
    Command,
    /// A command that is not there.
    NotFound,
    /// A command still being typed.
    Typing,
    /// History's suggestion after the cursor.
    Hint,
    /// NSH-91: navi's mark, the `?` that asks it.
    Navi,
    /// NSH-91: what neosh says about navi, around its marks.
    Note,
    /// A candidate in the completion menu.
    MenuText,
    /// The candidate chosen.
    MenuSelected,
    /// A candidate's description.
    MenuDescription,
    /// A directory among the candidates.
    MenuDirectory,
}


/// NSH-90, NSH-92: which colours neosh draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// A palette, in 24-bit when `true_color`, else xterm's 256.
    Palette {
        /// Which.
        palette: &'static Palette,
        /// Whether the terminal takes 24-bit colour.
        true_color: bool,
    },
    /// NSH-92: the terminal's own 16 colours, `NEOSH_THEME=ansi`.
    Ansi,
    /// `NO_COLOR`: none.
    Plain,
}

impl Theme {
    /// NSH-90, NSH-92: the theme the environment asks for: `NO_COLOR` none,
    /// `NEOSH_THEME=ansi` the terminal's 16, else the palette `NEOSH_THEME`
    /// names (Ocean when unset or unknown), in 24-bit when `COLORTERM` is
    /// `truecolor` or `24bit`.
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        if var("NO_COLOR").is_some() {
            return Self::Plain;
        }
        let named = var("NEOSH_THEME").unwrap_or_default();
        if named.trim().eq_ignore_ascii_case("ansi") {
            return Self::Ansi;
        }
        let true_color = var("COLORTERM").is_some_and(|c| {
            let c = c.trim().to_ascii_lowercase();
            c == "truecolor" || c == "24bit"
        });
        Self::Palette { palette: Palette::named(&named).unwrap_or(DEFAULT), true_color }
    }

    /// The theme the shell's variables ask for, read each time so setting
    /// one at the prompt counts at once.
    pub fn of_shell<SE: brush_core::ShellExtensions>(shell: &brush_core::Shell<SE>) -> Self {
        Self::from_env(|name| shell.env_str(name).map(|v| v.into_owned()))
    }

    /// The theme the process's environment asks for.
    pub fn of_process() -> Self {
        Self::from_env(|name| std::env::var(name).ok())
    }

    /// NSH-90: a colour at the depth the terminal takes.
    pub fn color(self, rgb: Rgb) -> Color {
        match self {
            Self::Palette { true_color: false, .. } => Color::Fixed(rgb.xterm256()),
            _ => Color::Rgb(rgb),
        }
    }

    /// How `role` is drawn.
    pub fn paint(self, role: Role) -> Paint {
        match self {
            Self::Palette { palette, .. } => self.palette(palette, role),
            Self::Ansi => ansi(role),
            Self::Plain => match role {
                // Told apart without colour.
                Role::Hint => Paint { dim: true, italic: true, ..Paint::default() },
                Role::MenuSelected => Paint { bold: true, reverse: true, ..Paint::default() },
                _ => Paint::default(),
            },
        }
    }

    /// NSH-93: a part of the prompt as a pill: its colour behind dark text
    /// (the time taken's light on grey, the directory bold). None without colour.
    pub fn pill(self, role: Role) -> Option<Paint> {
        let (bg, fg, bold) = match self {
            Self::Plain => return None,
            Self::Ansi => {
                let (bg, fg) = match role {
                    Role::User => (2, 0),
                    Role::Branch => (5, 0),
                    Role::Took => (8, 7),
                    Role::Status => (1, 0),
                    Role::Time => (6, 0),
                    _ => (4, 0),
                };
                (Color::Ansi(bg), Color::Ansi(fg), role == Role::Dir)
            }
            Self::Palette { palette: p, .. } => {
                let (bg, fg) = match role {
                    Role::User => (p.user, shared::BACKGROUND),
                    Role::Branch => (p.branch, shared::BACKGROUND),
                    Role::Took => (shared::TOOK, shared::FOREGROUND),
                    Role::Status => (shared::ERROR, shared::BACKGROUND),
                    Role::Time => (p.time, shared::BACKGROUND),
                    _ => (p.dir, shared::BACKGROUND),
                };
                (self.color(bg), self.color(fg), role == Role::Dir)
            }
        };
        Some(Paint { fg: Some(fg), bg: Some(bg), bold, ..Paint::default() })
    }

    fn palette(self, p: &Palette, role: Role) -> Paint {
        use shared::{BACKGROUND, DIM, ERROR, FLAG, FOREGROUND, STRING};
        let fg = |c: Rgb| Paint { fg: Some(self.color(c)), ..Paint::default() };
        let bold = |c: Rgb| Paint { bold: true, ..fg(c) };
        match role {
            Role::User => fg(p.user),
            Role::Dir => bold(p.dir),
            Role::Branch => fg(p.branch),
            Role::Time | Role::Parameter => fg(p.time),
            Role::Ok => bold(p.ok),
            Role::Status | Role::NotFound => fg(ERROR),
            Role::Took | Role::Assignment | Role::MenuDescription | Role::Note => fg(DIM),
            Role::Text | Role::MenuText => fg(FOREGROUND),
            Role::Comment | Role::Hint => Paint { italic: true, ..fg(DIM) },
            Role::Arithmetic | Role::Substitution | Role::Option => fg(FLAG),
            Role::Quoted => fg(STRING),
            Role::Operator | Role::Typing => bold(FOREGROUND),
            Role::Function | Role::Builtin | Role::Alias | Role::Command => fg(p.ok),
            Role::Keyword => Paint { italic: true, ..fg(p.ok) },
            Role::Navi => bold(p.navi),
            Role::MenuSelected => Paint { bg: Some(self.color(p.select)), ..bold(BACKGROUND) },
            Role::MenuDirectory => fg(p.dir),
        }
    }

    /// NSH-91: a note of neosh's about navi (`· navi is done with ?x`, `? to
    /// ask why`): quiet, its leading `·` and each `?` that asks navi in navi's colour.
    pub fn note(self, text: &str) -> String {
        let (quiet, mark) = (self.paint(Role::Note), self.paint(Role::Navi));
        let mut out = String::new();
        let mut run = String::new();
        let mut before = None;
        for (i, c) in text.char_indices() {
            let marks = (c == '·' && i == 0) || (c == '?' && before.is_none_or(char::is_whitespace));
            if marks {
                if !run.is_empty() {
                    out.push_str(&quiet.paint(&std::mem::take(&mut run)));
                }
                out.push_str(&mark.paint(&c.to_string()));
            } else {
                run.push(c);
            }
            before = Some(c);
        }
        if !run.is_empty() {
            out.push_str(&quiet.paint(&run));
        }
        out
    }
}

/// NSH-92: roughly neosh's look before its palettes, in the terminal's own 16.
fn ansi(role: Role) -> Paint {
    let c = |n: u8| Paint { fg: Some(Color::Ansi(n)), ..Paint::default() };
    let bold = |n: u8| Paint { bold: true, ..c(n) };
    match role {
        Role::User | Role::MenuDirectory => c(2),
        Role::Dir => bold(4),
        Role::Branch => c(5),
        Role::Took | Role::Quoted => c(3),
        Role::Status => c(1),
        Role::Ok => bold(2),
        Role::Time | Role::Note | Role::MenuDescription => Paint { dim: true, ..Paint::default() },
        Role::Text => c(7),
        Role::Comment => c(8),
        Role::Arithmetic | Role::Substitution => c(12),
        Role::Parameter => c(13),
        Role::Operator | Role::Option => Paint { italic: true, ..c(7) },
        Role::Assignment => Paint { dim: true, ..c(15) },
        Role::Function => bold(3),
        Role::Keyword => Paint { italic: true, ..bold(11) },
        Role::Builtin | Role::Command => bold(2),
        Role::Alias => bold(6),
        Role::NotFound => bold(1),
        Role::Typing => bold(7),
        Role::Hint => Paint { italic: true, ..c(8) },
        Role::Navi => bold(13),
        Role::MenuText => Paint::default(),
        Role::MenuSelected => Paint { bold: true, reverse: true, ..c(4) },
    }
}
