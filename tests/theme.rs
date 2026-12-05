//! The theme (NSH-90 to NSH-92): nine palettes every part reads from.

use brush_interactive::theme::{AURORA, DEFAULT, Color, PALETTES, Paint, Palette, Rgb, Role, Theme, shared};

fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| vars.iter().find(|(k, _)| *k == name).map(|(_, v)| (*v).to_string())
}

fn palette(name: &str, true_color: bool) -> Theme {
    Theme::Palette { palette: Palette::named(name).unwrap(), true_color }
}

// NSH-90, NSH-92
#[test]
fn the_environment_chooses_the_theme() {
    assert_eq!(Theme::from_env(env(&[])), palette("ocean", false));
    assert_eq!(Theme::from_env(env(&[("COLORTERM", "truecolor")])), palette("ocean", true));
    assert_eq!(Theme::from_env(env(&[("COLORTERM", "24bit")])), palette("ocean", true));
    assert_eq!(Theme::from_env(env(&[("COLORTERM", "yes")])), palette("ocean", false));
    assert_eq!(Theme::from_env(env(&[("NEOSH_THEME", "ansi"), ("COLORTERM", "truecolor")])), Theme::Ansi);
    assert_eq!(Theme::from_env(env(&[("NEOSH_THEME", "Dusk")])), palette("dusk", false));
    assert_eq!(Theme::from_env(env(&[("NEOSH_THEME", "neon")])), palette("ocean", false), "unknown: Ocean");
    assert_eq!(Theme::from_env(env(&[("NO_COLOR", ""), ("NEOSH_THEME", "ansi")])), Theme::Plain);
}

// NSH-90
#[test]
fn nine_palettes_ocean_first() {
    let names: Vec<&str> = PALETTES.iter().map(|p| p.name).collect();
    assert_eq!(names, ["ocean", "aurora", "glacier", "sage", "desert", "dusk", "sakura", "lavender", "retro"]);
    assert_eq!(DEFAULT.name, "ocean");
    let dusk = Palette::named("dusk").unwrap();
    assert_eq!((dusk.dir.hex(), dusk.branch.hex(), dusk.user.hex(), dusk.time.hex()), ("#c98fa6".into(), "#d8c08f".into(), "#a58bc4".into(), "#d9a38a".into()));
    assert_eq!((dusk.ok.hex(), dusk.navi.hex(), dusk.select.hex()), ("#b5c98f".into(), "#a58bc4".into(), "#c98fa6".into()));
    let lavender = Palette::named("lavender").unwrap();
    assert_eq!(lavender.select.hex(), "#b591c9");
    assert_eq!(shared::BACKGROUND.hex(), "#0d1016");
    assert_eq!(shared::TOOK.hex(), "#3a4152");
}

// NSH-90
#[test]
fn without_24_bit_colour_the_nearest_of_xterm_s_256() {
    assert_eq!(Rgb(0, 0, 0).xterm256(), 16);
    assert_eq!(Rgb(255, 255, 255).xterm256(), 231);
    assert_eq!(Rgb(0x80, 0x80, 0x80).xterm256(), 244, "a grey is one of the greys");
    assert_eq!(AURORA.dir.xterm256(), 73);
    assert_eq!(AURORA.navi.xterm256(), 104);
    assert_eq!(shared::BACKGROUND.xterm256(), 233);
    let deep = palette("aurora", false);
    assert_eq!(deep.color(AURORA.ok), Color::Fixed(114));
    assert_eq!(palette("aurora", true).color(AURORA.ok), Color::Rgb(AURORA.ok));
}

// NSH-90
#[test]
fn each_part_is_drawn_from_the_palette() {
    let t = palette("aurora", true);
    let fg = |role| t.paint(role).fg;
    let c = |rgb| Some(Color::Rgb(rgb));
    assert_eq!(fg(Role::Command), c(AURORA.ok));
    assert_eq!(fg(Role::Text), c(shared::FOREGROUND));
    assert_eq!(fg(Role::Quoted), c(shared::STRING));
    assert_eq!(fg(Role::Option), c(shared::FLAG));
    assert_eq!(fg(Role::NotFound), c(shared::ERROR));
    assert_eq!(fg(Role::MenuDirectory), c(AURORA.dir));
    assert_eq!(fg(Role::MenuDescription), c(shared::DIM));
    assert_eq!(t.paint(Role::Hint), Paint { fg: c(shared::DIM), italic: true, ..Paint::default() });
    let selected = t.paint(Role::MenuSelected);
    assert_eq!((selected.fg, selected.bg, selected.bold), (c(shared::BACKGROUND), c(AURORA.select), true));
    assert_eq!(selected.sgr(), "1;38;2;13;16;22;48;2;76;175;158");
    // Each palette its own.
    let sakura = palette("sakura", true);
    assert_eq!(sakura.paint(Role::Navi).fg, c(Rgb(0xe3, 0xa1, 0xb5)));
    assert_eq!(sakura.paint(Role::Ok), Paint { fg: c(Rgb(0xa8, 0xd4, 0xb0)), bold: true, ..Paint::default() });
    assert_eq!(sakura.pill(Role::Dir), Some(Paint { fg: c(shared::BACKGROUND), bg: c(Rgb(0xa7, 0x9f, 0xd6)), bold: true, ..Paint::default() }));
    assert_eq!(sakura.pill(Role::Took).unwrap().fg, c(shared::FOREGROUND));
    // NSH-92: the terminal's own 16, named, as before.
    assert_eq!(Theme::Ansi.paint(Role::Quoted).paint("x"), "\x1b[33mx\x1b[0m");
    assert_eq!(Theme::Ansi.paint(Role::Comment).sgr(), "90");
    assert_eq!(Theme::Ansi.paint(Role::MenuSelected).sgr(), "1;7;34");
    // NO_COLOR: no colour at all; the menu's choice and the hint still told apart.
    assert!([Role::Dir, Role::Command, Role::Navi, Role::Quoted].iter().all(|r| Theme::Plain.paint(*r).sgr().is_empty()));
    assert_eq!(Theme::Plain.paint(Role::MenuSelected).sgr(), "1;7");
    // NSH-138: italic only where the terminal has italics (not tmux's `screen`).
    assert_eq!(Theme::Plain.paint(Role::Hint).sgr(), if brush_interactive::theme::italics() { "2;3" } else { "2" });
    assert_eq!(Theme::Plain.pill(Role::Dir), None);
}

// NSH-94
#[test]
fn a_palette_s_sixteen_for_the_terminal() {
    let all = AURORA.ansi16();
    assert_eq!(all[0], shared::DARK);
    assert_eq!((all[1], all[2], all[3], all[4], all[5], all[6], all[7]), (shared::ERROR, AURORA.ok, shared::STRING, AURORA.time, AURORA.navi, AURORA.dir, shared::FOREGROUND));
    assert_eq!(all[8], shared::DIM);
    assert_eq!(all[10].hex(), "#90dcae", "a fifth of the way to white");
    assert_eq!(all[15].hex(), "#dfe5ed");
    assert_eq!(Rgb(255, 255, 255).lighter(), Rgb(255, 255, 255));
}

// NSH-91
#[test]
fn navi_s_marks_are_in_its_colour_in_a_quiet_note() {
    let t = palette("aurora", true);
    let violet = "\x1b[1;38;2;152;116;211m";
    let dim = "\x1b[38;2;91;101;120m";
    assert_eq!(t.note("? to ask why"), format!("{violet}?\x1b[0m{dim} to ask why\x1b[0m"));
    assert_eq!(
        t.note("· navi is done with ?ls: ? shows it"),
        format!("{violet}·\x1b[0m{dim} navi is done with \x1b[0m{violet}?\x1b[0m{dim}ls: \x1b[0m{violet}?\x1b[0m{dim} shows it\x1b[0m")
    );
    // A `?` inside a word is not navi's.
    assert_eq!(t.note("what?"), format!("{dim}what?\x1b[0m"));
    assert_eq!(Theme::Plain.note("? to ask why"), "? to ask why");
    // Each palette's navi colour.
    assert!(palette("retro", true).note("? x").starts_with("\x1b[1;38;2;196;105;79m?"));
}

// NSH-138
#[test]
fn italics_are_left_out_where_the_terminal_draws_none() {
    use brush_interactive::theme::italics_for;
    assert!(italics_for(Some("xterm-256color")) && italics_for(Some("tmux-256color")) && italics_for(None));
    assert!(!italics_for(Some("screen-256color")) && !italics_for(Some("screen")) && !italics_for(Some("linux")));
}
