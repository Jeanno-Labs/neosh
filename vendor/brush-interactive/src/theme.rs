//! neosh: its colours, in one place (NSH-90 to NSH-93). Aurora is neosh's own
//! palette, drawn in 24-bit colour where `COLORTERM` says the terminal can,
//! else in the nearest of xterm's 256; `NEOSH_THEME=ansi` draws with the
//! terminal's own 16 instead, and `NO_COLOR` with none.

/// A 24-bit colour, `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// `#rrggbb`.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// NSH-92: the nearest of xterm's 256 colours: one of its 6×6×6 cube or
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

    fn distance(self, other: Self) -> i32 {
        let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
        d(self.0, other.0) + d(self.1, other.1) + d(self.2, other.2)
    }
}

/// NSH-90: Aurora, neosh's signature palette: muted, on a dark blue-black.
pub mod aurora {
    use super::Rgb;

    /// The background, in the terminal profiles setup writes (NSH-94).
    pub const BACKGROUND: Rgb = Rgb(0x0b, 0x0e, 0x14);
    /// Text: arguments, completions.
    pub const FOREGROUND: Rgb = Rgb(0xd7, 0xde, 0xe9);
    /// What is said quietly: the time, comments, descriptions, hints.
    pub const DIM: Rgb = Rgb(0x5b, 0x65, 0x78);
    /// A command that is there; user and host.
    pub const GREEN: Rgb = Rgb(0x74, 0xd3, 0x9a);
    /// The directory, directories in the completion menu, its selection.
    pub const TEAL: Rgb = Rgb(0x4c, 0xaf, 0x9e);
    /// The git branch.
    pub const BLUE: Rgb = Rgb(0x5c, 0x92, 0xcc);
    /// NSH-91: navi's colour, the signature.
    pub const VIOLET: Rgb = Rgb(0x98, 0x74, 0xd3);
    /// The time a command took, `$name`.
    pub const YELLOW: Rgb = Rgb(0xd3, 0xc4, 0x75);
    /// Quoted strings.
    pub const STRING: Rgb = Rgb(0xd7, 0xad, 0x7f);
    /// Flags and options (`-l`, `--all`).
    pub const FLAG: Rgb = Rgb(0x97, 0xd0, 0xdd);
    /// A failed status, a command that is not there.
    pub const ERROR: Rgb = Rgb(0xd3, 0x74, 0x85);
    /// A dark segment (starship's docker and conda), the terminal's black.
    pub const DARK: Rgb = Rgb(0x1c, 0x22, 0x30);
    /// The darkest segment (starship's time).
    pub const DARKER: Rgb = Rgb(0x15, 0x1a, 0x23);
    /// Selected text, in the terminal profiles.
    pub const SELECTION: Rgb = Rgb(0x26, 0x30, 0x45);
    /// NSH-94: the terminal's 16 colours in setup's profiles: black, red,
    /// green, yellow, blue, magenta, cyan, white, then their bright ones, a
    /// fifth of the way to white. Magenta is navi's violet, cyan the teal.
    pub const ANSI: [Rgb; 16] = [
        DARK,
        ERROR,
        GREEN,
        YELLOW,
        BLUE,
        VIOLET,
        TEAL,
        FOREGROUND,
        DIM,
        Rgb(0xdc, 0x90, 0x9d),
        Rgb(0x90, 0xdc, 0xae),
        Rgb(0xdc, 0xd0, 0x91),
        Rgb(0x7d, 0xa8, 0xd6),
        Rgb(0xad, 0x90, 0xdc),
        Rgb(0x70, 0xbf, 0xb1),
        Rgb(0xdf, 0xe5, 0xed),
    ];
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

impl Paint {
    /// The SGR parameters, `1;38;2;61;242;255`; empty for none.
    pub fn sgr(&self) -> String {
        let mut codes: Vec<String> = [(self.bold, "1"), (self.dim, "2"), (self.italic, "3"), (self.underline, "4"), (self.reverse, "7")]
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
    /// The prompt's time a command took.
    Took,
    /// The prompt's failed status.
    Status,
    /// The prompt's clock.
    Time,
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

/// NSH-90, NSH-92, NSH-93: which colours neosh draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// Aurora (NSH-90), 24-bit when `true_color`, else xterm's 256.
    Aurora {
        /// Whether the terminal takes 24-bit colour.
        true_color: bool,
    },
    /// NSH-93: the terminal's own 16 colours, `NEOSH_THEME=ansi`.
    Ansi,
    /// `NO_COLOR`: none.
    Plain,
}

impl Theme {
    /// NSH-92, NSH-93: the theme the environment asks for: `NO_COLOR` none,
    /// `NEOSH_THEME=ansi` the terminal's 16, else Aurora, in 24-bit when
    /// `COLORTERM` is `truecolor` or `24bit`.
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        if var("NO_COLOR").is_some() {
            return Self::Plain;
        }
        if var("NEOSH_THEME").is_some_and(|t| t.trim().eq_ignore_ascii_case("ansi")) {
            return Self::Ansi;
        }
        let true_color = var("COLORTERM").is_some_and(|c| {
            let c = c.trim().to_ascii_lowercase();
            c == "truecolor" || c == "24bit"
        });
        Self::Aurora { true_color }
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

    /// NSH-92: a Aurora colour at the depth the terminal takes.
    pub fn color(self, rgb: Rgb) -> Color {
        match self {
            Self::Aurora { true_color: false } => Color::Fixed(rgb.xterm256()),
            _ => Color::Rgb(rgb),
        }
    }

    /// How `role` is drawn.
    pub fn paint(self, role: Role) -> Paint {
        match self {
            Self::Aurora { .. } => self.aurora(role),
            Self::Ansi => ansi(role),
            Self::Plain => match role {
                // Told apart without colour.
                Role::Hint => Paint { dim: true, italic: true, ..Paint::default() },
                Role::MenuSelected => Paint { bold: true, reverse: true, ..Paint::default() },
                _ => Paint::default(),
            },
        }
    }

    fn aurora(self, role: Role) -> Paint {
        use aurora::{BLUE, DIM, ERROR, FLAG, FOREGROUND, GREEN, STRING, TEAL, VIOLET, YELLOW};
        let fg = |c: Rgb| Paint { fg: Some(self.color(c)), ..Paint::default() };
        let bold = |c: Rgb| Paint { bold: true, ..fg(c) };
        match role {
            Role::User => fg(GREEN),
            Role::Dir => bold(TEAL),
            Role::Branch => fg(BLUE),
            Role::Took | Role::Parameter => fg(YELLOW),
            Role::Status => fg(ERROR),
            Role::Time | Role::Assignment | Role::MenuDescription | Role::Note => fg(DIM),
            Role::Text | Role::MenuText => fg(FOREGROUND),
            Role::Comment | Role::Hint => Paint { italic: true, ..fg(DIM) },
            Role::Arithmetic | Role::Substitution | Role::Option => fg(FLAG),
            Role::Quoted => fg(STRING),
            Role::Operator | Role::Typing => bold(FOREGROUND),
            Role::Function | Role::Builtin | Role::Alias | Role::Command => bold(GREEN),
            Role::Keyword => Paint { italic: true, ..bold(GREEN) },
            Role::NotFound => bold(ERROR),
            Role::Navi => bold(VIOLET),
            Role::MenuSelected => Paint { bg: Some(self.color(TEAL)), ..bold(aurora::BACKGROUND) },
            Role::MenuDirectory => fg(TEAL),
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

/// NSH-93: roughly neosh's look before Aurora, in the terminal's own 16.
fn ansi(role: Role) -> Paint {
    let c = |n: u8| Paint { fg: Some(Color::Ansi(n)), ..Paint::default() };
    let bold = |n: u8| Paint { bold: true, ..c(n) };
    match role {
        Role::User | Role::MenuDirectory => c(2),
        Role::Dir => bold(4),
        Role::Branch => c(5),
        Role::Took | Role::Quoted => c(3),
        Role::Status => c(1),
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
