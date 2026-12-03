//! The theme (NSH-90 to NSH-93), one palette every part reads from.

use brush_interactive::theme::{Color, Paint, Rgb, Role, Theme, aurora};

fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| vars.iter().find(|(k, _)| *k == name).map(|(_, v)| (*v).to_string())
}

// NSH-92, NSH-93
#[test]
fn the_environment_chooses_the_theme() {
    assert_eq!(Theme::from_env(env(&[])), Theme::Aurora { true_color: false });
    assert_eq!(Theme::from_env(env(&[("COLORTERM", "truecolor")])), Theme::Aurora { true_color: true });
    assert_eq!(Theme::from_env(env(&[("COLORTERM", "24bit")])), Theme::Aurora { true_color: true });
    assert_eq!(Theme::from_env(env(&[("COLORTERM", "yes")])), Theme::Aurora { true_color: false });
    assert_eq!(Theme::from_env(env(&[("NEOSH_THEME", "ansi"), ("COLORTERM", "truecolor")])), Theme::Ansi);
    assert_eq!(Theme::from_env(env(&[("NEOSH_THEME", "aurora")])), Theme::Aurora { true_color: false });
    assert_eq!(Theme::from_env(env(&[("NO_COLOR", ""), ("NEOSH_THEME", "ansi")])), Theme::Plain);
}

// NSH-92
#[test]
fn without_24_bit_colour_the_nearest_of_xterm_s_256() {
    assert_eq!(Rgb(0, 0, 0).xterm256(), 16);
    assert_eq!(Rgb(255, 255, 255).xterm256(), 231);
    assert_eq!(Rgb(0x80, 0x80, 0x80).xterm256(), 244, "a grey is one of the greys");
    assert_eq!(aurora::TEAL.xterm256(), 73);
    assert_eq!(aurora::VIOLET.xterm256(), 104);
    assert_eq!(aurora::BACKGROUND.xterm256(), 233);
    let deep = Theme::Aurora { true_color: false };
    assert_eq!(deep.color(aurora::GREEN), Color::Fixed(114));
    assert_eq!(Theme::Aurora { true_color: true }.color(aurora::GREEN), Color::Rgb(aurora::GREEN));
}

// NSH-90
#[test]
fn each_part_is_drawn_from_the_palette() {
    let t = Theme::Aurora { true_color: true };
    let fg = |role| t.paint(role).fg;
    let c = |rgb| Some(Color::Rgb(rgb));
    assert_eq!(fg(Role::Command), c(aurora::GREEN));
    assert_eq!(fg(Role::Text), c(aurora::FOREGROUND));
    assert_eq!(fg(Role::Quoted), c(aurora::STRING));
    assert_eq!(fg(Role::Option), c(aurora::FLAG));
    assert_eq!(fg(Role::NotFound), c(aurora::ERROR));
    assert_eq!(fg(Role::MenuDirectory), c(aurora::TEAL));
    assert_eq!(fg(Role::MenuDescription), c(aurora::DIM));
    assert_eq!(t.paint(Role::Hint), Paint { fg: c(aurora::DIM), italic: true, ..Paint::default() });
    let selected = t.paint(Role::MenuSelected);
    assert_eq!((selected.fg, selected.bg, selected.bold), (c(aurora::BACKGROUND), c(aurora::TEAL), true));
    assert_eq!(selected.sgr(), "1;38;2;11;14;20;48;2;76;175;158");
    // NSH-93: the terminal's own 16, named, as before.
    assert_eq!(Theme::Ansi.paint(Role::Quoted).paint("x"), "\x1b[33mx\x1b[0m");
    assert_eq!(Theme::Ansi.paint(Role::Comment).sgr(), "90");
    assert_eq!(Theme::Ansi.paint(Role::MenuSelected).sgr(), "1;7;34");
    // NO_COLOR: no colour at all; the menu's choice and the hint still told apart.
    assert!([Role::Dir, Role::Command, Role::Navi, Role::Quoted].iter().all(|r| Theme::Plain.paint(*r).sgr().is_empty()));
    assert_eq!(Theme::Plain.paint(Role::MenuSelected).sgr(), "1;7");
    assert_eq!(Theme::Plain.paint(Role::Hint).sgr(), "2;3");
}

// NSH-91
#[test]
fn navi_s_marks_are_violet_in_a_quiet_note() {
    let t = Theme::Aurora { true_color: true };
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
}
