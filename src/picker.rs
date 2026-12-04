//! NSH-100 to NSH-104: setup's questions as pickers: the options listed, the
//! one chosen highlighted, moved with the arrow keys and taken with Enter.

use brush_interactive::theme::{Paint, Theme};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::io::{IsTerminal as _, Write as _};
use std::sync::Mutex;
use std::time::Duration;

/// NSH-104: questions are typed lines, as before the pickers, when stdin or
/// stdout is no terminal, `TERM=dumb` or `NEOSH_SETUP_PLAIN=1`.
pub fn plain() -> bool {
    !std::io::stdin().is_terminal()
        || !std::io::stdout().is_terminal()
        || std::env::var("TERM").is_ok_and(|t| t == "dumb")
        || std::env::var("NEOSH_SETUP_PLAIN").is_ok_and(|v| v == "1")
}

/// A key, as a picker reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Enter,
    Esc,
    Space,
    Char(char),
    Interrupt,
    /// The terminal changed size.
    Resized,
    Other,
}

fn key_of(e: KeyEvent) -> Key {
    let ctrl = e.modifiers.contains(KeyModifiers::CONTROL);
    match e.code {
        KeyCode::Char('c') if ctrl => Key::Interrupt,
        KeyCode::Char('p') if ctrl => Key::Up,
        KeyCode::Char('n') if ctrl => Key::Down,
        _ if ctrl => Key::Other,
        KeyCode::Up | KeyCode::Left | KeyCode::BackTab => Key::Up,
        KeyCode::Down | KeyCode::Right | KeyCode::Tab => Key::Down,
        KeyCode::Enter => Key::Enter,
        KeyCode::Esc => Key::Esc,
        KeyCode::Char(' ') => Key::Space,
        KeyCode::Char(c) => Key::Char(c.to_ascii_lowercase()),
        _ => Key::Other,
    }
}

/// What a key does to a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Draw,
    Nothing,
    /// A row taken; `at_once` when by a digit or letter, not Enter.
    Pick { row: usize, at_once: bool },
    /// NSH-102: a row switched on or off.
    Switch(usize),
    /// NSH-102: done switching.
    Done,
    Interrupt,
}

/// NSH-100, NSH-101: a question's state: which row is chosen, and a number being typed.
#[derive(Debug)]
pub struct Menu {
    pub len: usize,
    pub selected: usize,
    default: usize,
    /// The first row's number, when rows are picked by number.
    first: Option<usize>,
    shortcuts: Vec<(char, usize)>,
    /// NSH-102: rows switched on and off, not one picked.
    many: bool,
    typed: String,
    /// NSH-102: the key before was a number, so Enter, space or a comma ends it.
    after_number: bool,
}

impl Menu {
    pub fn new(len: usize, default: usize) -> Self {
        Menu { len, selected: default, default, first: None, shortcuts: Vec::new(), many: false, typed: String::new(), after_number: false }
    }

    /// Rows picked by number too, the first numbered `first`.
    pub fn numbered(mut self, first: usize) -> Self {
        self.first = Some(first);
        self
    }

    /// Letters that pick a row at once.
    pub fn shortcuts(mut self, keys: &[(char, usize)]) -> Self {
        self.shortcuts = keys.to_vec();
        self
    }

    pub fn many(mut self) -> Self {
        self.many = true;
        self
    }

    pub fn key(&mut self, key: Key) -> Act {
        let after = std::mem::take(&mut self.after_number);
        let shortcut = |c: char| self.shortcuts.iter().find(|(s, _)| *s == c).map(|(_, row)| *row);
        match key {
            Key::Interrupt => Act::Interrupt,
            Key::Resized => {
                self.after_number = after;
                Act::Draw
            }
            Key::Char(c) if c.is_ascii_digit() && self.first.is_some() => self.digit(c),
            Key::Char(c) if shortcut(c).is_some() => {
                self.typed.clear();
                Act::Pick { row: shortcut(c).unwrap_or(self.default), at_once: true }
            }
            Key::Up | Key::Char('k') => {
                self.typed.clear();
                self.selected = (self.selected + self.len - 1) % self.len;
                Act::Draw
            }
            Key::Down | Key::Char('j') => {
                self.typed.clear();
                self.selected = (self.selected + 1) % self.len;
                Act::Draw
            }
            Key::Enter if self.many => match () {
                () if !self.typed.is_empty() => {
                    self.typed.clear();
                    Act::Switch(self.selected)
                }
                // The Enter that ended a number, as "2 6⏎" was typed before.
                () if after => Act::Nothing,
                () => Act::Done,
            },
            Key::Enter => Act::Pick { row: self.selected, at_once: false },
            Key::Space | Key::Char(',') if self.many => {
                if !self.typed.is_empty() {
                    self.typed.clear();
                    self.after_number = true;
                    Act::Switch(self.selected)
                } else if after {
                    self.after_number = true;
                    Act::Nothing
                } else if key == Key::Space {
                    Act::Switch(self.selected)
                } else {
                    Act::Nothing
                }
            }
            Key::Esc if self.many => Act::Done,
            Key::Esc => Act::Pick { row: self.default, at_once: false },
            _ => {
                self.typed.clear();
                Act::Nothing
            }
        }
    }

    /// NSH-101: a digit chooses its row, taken at once when no longer number is a row.
    fn digit(&mut self, c: char) -> Act {
        let first = self.first.unwrap_or(1);
        let last = first + self.len - 1;
        let valid = |n: usize| (first..=last).contains(&n);
        self.typed.push(c);
        let mut n = self.typed.parse().unwrap_or(usize::MAX);
        if !valid(n) {
            self.typed = c.to_string();
            n = c.to_digit(10).map_or(usize::MAX, |d| d as usize);
            if !valid(n) {
                self.typed.clear();
                return Act::Nothing;
            }
        }
        self.selected = n - first;
        if self.typed.starts_with('0') || n * 10 > last {
            self.typed.clear();
            if self.many {
                self.after_number = true;
                return Act::Switch(self.selected);
            }
            return Act::Pick { row: self.selected, at_once: true };
        }
        Act::Draw
    }
}

/// A row: its label, highlighted when chosen; what follows it, as drawn;
/// the answer said once it is taken; and, for a palette, its own highlight.
#[derive(Clone, Default)]
pub struct Row {
    pub label: String,
    pub extra: String,
    pub answer: String,
    pub paint: Option<Paint>,
}

/// What a question shows: its rows, and lines below them (a preview).
pub struct View {
    pub rows: Vec<Row>,
    pub footer: Vec<String>,
}

/// NSH-100: how the chosen row is drawn: bold in the palette's selection
/// colour; reversed with the terminal's 16 colours, bold too with none.
pub fn selection(theme: Theme) -> Paint {
    match theme {
        Theme::Palette { palette, .. } => Paint { bold: true, fg: Some(theme.color(palette.select)), ..Paint::default() },
        Theme::Ansi => Paint { reverse: true, ..Paint::default() },
        Theme::Plain => Paint { bold: true, reverse: true, ..Paint::default() },
    }
}

fn dim(s: &str) -> String {
    if std::env::var_os("NO_COLOR").is_some() { s.to_string() } else { format!("\x1b[2m{s}\x1b[0m") }
}

/// A key read while draining, kept for the next question.
static PENDING: Mutex<Option<Key>> = Mutex::new(None);

/// NSH-103: the terminal in raw mode, the cursor hidden and lines not
/// wrapped, until dropped (also on a panic).
struct Raw;

impl Raw {
    fn on() -> Option<Raw> {
        crossterm::terminal::enable_raw_mode().ok()?;
        out("\x1b[?25l\x1b[?7l");
        Some(Raw)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        out("\x1b[?7h\x1b[?25h");
        let _ = crossterm::terminal::disable_raw_mode();
    }
}

fn out(s: &str) {
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(s.as_bytes());
    let _ = stdout.flush();
}

fn read_key() -> Key {
    if let Some(key) = PENDING.lock().ok().and_then(|mut p| p.take()) {
        return key;
    }
    loop {
        match event::read() {
            Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => return key_of(k),
            Ok(Event::Resize(..)) => return Key::Resized,
            Ok(_) => {}
            Err(_) => return Key::Esc,
        }
    }
}

/// NSH-101: after a row taken at once, an Enter typed with it ("2⏎", as
/// before the pickers) is its own, not the next question's.
fn drain() {
    if event::poll(Duration::from_millis(250)).unwrap_or(false)
        && let Ok(Event::Key(k)) = event::read()
        && key_of(k) != Key::Enter
        && let Ok(mut p) = PENDING.lock()
    {
        *p = Some(key_of(k));
    }
}

/// A question asked: the row taken (none when done switching), and how many lines it drew.
pub struct Asked {
    pub row: Option<usize>,
    drawn: usize,
    inline: bool,
}

/// NSH-100: asks `title` until a row is taken (or, NSH-102, switching is
/// done); `view` draws it, told first of a row to switch. ^C ends setup as
/// it did before: neosh is interrupted.
pub fn ask(title: &str, mut menu: Menu, inline: bool, view: &mut dyn FnMut(Option<usize>, &Menu) -> View) -> Asked {
    let Some(raw) = Raw::on() else { return Asked { row: Some(menu.default), drawn: 0, inline } };
    let mut drawn = 0;
    let mut top = 0;
    let mut switch = None;
    let row = 'ask: loop {
        let shown = view(switch, &menu);
        let height = crossterm::terminal::size().map_or(24, |(_, h)| usize::from(h));
        let lines = if inline { line(title, &shown, &menu) } else { list(title, &shown, &menu, &mut top, height) };
        switch = None;
        let up = if drawn > 0 { format!("\r\x1b[{drawn}A\x1b[J") } else { String::new() };
        out(&format!("{up}{}\r\n", lines.join("\r\n")));
        drawn = lines.len();
        loop {
            match menu.key(read_key()) {
                Act::Nothing => {}
                Act::Draw => break,
                Act::Switch(row) => {
                    switch = Some(row);
                    break;
                }
                Act::Pick { row, at_once } => {
                    if at_once {
                        drain();
                    }
                    break 'ask Some(row);
                }
                Act::Done => break 'ask None,
                Act::Interrupt => {
                    drop(raw);
                    println!();
                    // SAFETY: SIGINT back to its default, then raised, as ^C did before.
                    unsafe {
                        libc::signal(libc::SIGINT, libc::SIG_DFL);
                        libc::raise(libc::SIGINT);
                    }
                    std::process::exit(130);
                }
            }
        }
    };
    drop(raw);
    Asked { row, drawn, inline }
}

/// NSH-103: the question, once answered, as one dim line in place of its
/// list, a blank line before it; a yes or no question's stays on its line.
pub fn collapse(asked: &Asked, title: &str, answer: &str) {
    let up = if asked.drawn > 0 { format!("\r\x1b[{}A\x1b[J", asked.drawn) } else { String::new() };
    let gap = if asked.inline { "" } else { "\n" };
    out(&format!("{up}{gap}{}\n", dim(&format!("{title} {answer}"))));
}

/// NSH-100: the title, the rows that fit, the chosen one marked `❯`, what
/// is below them, and a dim hint last.
fn list(title: &str, view: &View, menu: &Menu, top: &mut usize, height: usize) -> Vec<String> {
    let footer: Vec<String> = view.footer.iter().flat_map(|f| f.split('\n').map(String::from)).collect();
    let len = view.rows.len();
    // NSH-103: a list taller than the terminal scrolls, a line saying what is cut each side.
    let fits = if len + 3 + footer.len() <= height { len } else { height.saturating_sub(5 + footer.len()).max(3).min(len) };
    if menu.selected < *top {
        *top = menu.selected;
    } else if menu.selected >= *top + fits {
        *top = menu.selected + 1 - fits;
    }
    let mut lines = vec![title.to_string()];
    if *top > 0 {
        lines.push(format!("  {}", dim(&format!("↑ {} more", *top))));
    }
    let width = view.rows.iter().map(|r| r.label.chars().count()).max().unwrap_or(0);
    let theme = Theme::of_process();
    for (i, row) in view.rows.iter().enumerate().skip(*top).take(fits) {
        let label = format!("{:<width$}", row.label);
        let extra = if row.extra.is_empty() { String::new() } else { format!(" {}", row.extra) };
        if i == menu.selected {
            let paint = if theme == Theme::Plain { selection(theme) } else { row.paint.unwrap_or_else(|| selection(theme)) };
            let mark = Paint { reverse: false, bg: None, ..paint };
            lines.push(format!("{}{}{extra}", mark.paint("❯ "), paint.paint(&label)));
        } else {
            lines.push(format!("  {label}{extra}"));
        }
    }
    if *top + fits < len {
        lines.push(format!("  {}", dim(&format!("↓ {} more", len - *top - fits))));
    }
    lines.extend(footer);
    let hint = if menu.many { "↑↓ to move, Space to switch, Enter or Esc to finish" } else { "↑↓ to move, Enter to choose, Esc to take the default" };
    lines.push(format!("  {}", dim(hint)));
    lines
}

/// NSH-101: a yes or no question on its line: `Yes  No`, the chosen one highlighted.
fn line(title: &str, view: &View, menu: &Menu) -> Vec<String> {
    let paint = selection(Theme::of_process());
    let options: Vec<String> = view.rows.iter().enumerate().map(|(i, r)| if i == menu.selected { paint.paint(&r.label) } else { dim(&r.label) }).collect();
    vec![format!("{title}  {}", options.join("  "))]
}

/// NSH-100: one of `rows`, as `menu` says; `footer` is shown below for the row chosen.
pub fn choose(title: &str, rows: &[Row], menu: Menu, footer: &mut dyn FnMut(usize) -> Vec<String>) -> usize {
    let asked = ask(title, menu, false, &mut |_, menu| View { rows: rows.to_vec(), footer: footer(menu.selected) });
    let row = asked.row.unwrap_or(0);
    collapse(&asked, title, rows.get(row).map_or("", |r| r.answer.as_str()));
    row
}

/// NSH-101: yes or no, `default` chosen at first; y and n answer at once.
pub fn yes_no(question: &str, default: bool) -> bool {
    let menu = Menu::new(2, usize::from(!default)).shortcuts(&[('y', 0), ('n', 1)]);
    let asked = ask(question, menu, true, &mut |_, _| View {
        rows: ["Yes", "No"].iter().map(|l| Row { label: (*l).to_string(), ..Row::default() }).collect(),
        footer: Vec::new(),
    });
    let yes = asked.row == Some(0);
    collapse(&asked, question, if yes { "Yes" } else { "No" });
    yes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(menu: &mut Menu, keys: &[Key]) -> Vec<Act> {
        keys.iter().map(|k| menu.key(*k)).collect()
    }

    // NSH-100
    #[test]
    fn arrows_move_and_wrap_and_enter_takes() {
        let mut m = Menu::new(3, 0);
        assert_eq!(keys(&mut m, &[Key::Down, Key::Down]), [Act::Draw, Act::Draw]);
        assert_eq!(m.selected, 2);
        m.key(Key::Down);
        assert_eq!(m.selected, 0);
        m.key(Key::Up);
        assert_eq!(m.selected, 2);
        m.key(Key::Char('k'));
        m.key(Key::Char('j'));
        assert_eq!(m.key(Key::Enter), Act::Pick { row: 2, at_once: false });
        // Esc keeps the default.
        assert_eq!(Menu::new(3, 1).key(Key::Esc), Act::Pick { row: 1, at_once: false });
        assert_eq!(Menu::new(3, 1).key(Key::Interrupt), Act::Interrupt);
    }

    // NSH-101
    #[test]
    fn a_number_takes_its_row_at_once_unless_a_longer_one_could_follow() {
        let mut m = Menu::new(3, 0).numbered(1);
        assert_eq!(m.key(Key::Char('2')), Act::Pick { row: 1, at_once: true });
        let mut m = Menu::new(10, 0).numbered(1);
        assert_eq!(m.key(Key::Char('1')), Act::Draw);
        assert_eq!(m.selected, 0);
        assert_eq!(m.key(Key::Char('0')), Act::Pick { row: 9, at_once: true });
        let mut m = Menu::new(10, 0).numbered(1);
        m.key(Key::Char('1'));
        assert_eq!(m.key(Key::Enter), Act::Pick { row: 0, at_once: false });
        // A number that is no row starts again at its last digit.
        let mut m = Menu::new(10, 0).numbered(1);
        m.key(Key::Char('1'));
        assert_eq!(m.key(Key::Char('5')), Act::Pick { row: 4, at_once: true });
        assert_eq!(Menu::new(3, 0).numbered(1).key(Key::Char('7')), Act::Nothing);
        // Numbered from 0, as starship's presets.
        assert_eq!(Menu::new(3, 2).numbered(0).key(Key::Char('0')), Act::Pick { row: 0, at_once: true });
        // Unnumbered, digits do nothing.
        assert_eq!(Menu::new(3, 0).key(Key::Char('2')), Act::Nothing);
    }

    // NSH-100, NSH-101
    #[test]
    fn letters_answer_at_once() {
        let mut m = Menu::new(3, 0).shortcuts(&[('y', 0), ('l', 1), ('n', 2)]);
        assert_eq!(m.key(Key::Char('l')), Act::Pick { row: 1, at_once: true });
        assert_eq!(m.key(Key::Char('n')), Act::Pick { row: 2, at_once: true });
        assert_eq!(m.key(Key::Char('x')), Act::Nothing);
        // y/N: No first, arrows toggle.
        let mut m = Menu::new(2, 1).shortcuts(&[('y', 0), ('n', 1)]);
        m.key(Key::Down);
        assert_eq!(m.key(Key::Enter), Act::Pick { row: 0, at_once: false });
    }

    // NSH-103
    #[test]
    fn a_long_list_scrolls_within_the_terminal() {
        let rows = (1..=10).map(|i| Row { label: format!("row{i}"), ..Row::default() }).collect();
        let view = View { rows, footer: vec!["below".into()] };
        let mut menu = Menu::new(10, 0);
        let mut top = 0;
        let shown = |lines: &[String]| lines.iter().filter(|l| l.contains("row")).count();
        let all = list("t", &view, &menu, &mut top, 40);
        assert_eq!((shown(&all), all.len()), (10, 13));
        assert!(all[0] == "t" && all[12].contains("Esc to take the default") && all[11] == "below", "{all:?}");
        // 8 lines: the title, three rows, what is cut, the footer, the hint.
        let lines = list("t", &view, &menu, &mut top, 8);
        assert_eq!(shown(&lines), 3);
        assert!(lines[4].contains("↓ 7 more") && !lines.iter().any(|l| l.contains('↑') && l.contains("more")), "{lines:?}");
        menu.key(Key::Up);
        let lines = list("t", &view, &menu, &mut top, 8);
        assert_eq!(top, 7);
        assert!(lines[1].contains("↑ 7 more") && lines.iter().any(|l| l.contains("row10") && l.contains('❯')), "{lines:?}");
        assert!(lines.len() <= 8 && !lines.iter().any(|l| l.contains("more") && l.contains("↓ ")), "{lines:?}");
    }

    // NSH-102
    #[test]
    fn parts_switch_by_space_or_number_and_enter_ends() {
        let mut m = Menu::new(9, 0).numbered(1).many();
        m.key(Key::Down);
        assert_eq!(m.key(Key::Space), Act::Switch(1));
        // "2 6 7⏎" switches three parts; the Enter ends the numbers, the next is done.
        let typed = [Key::Char('2'), Key::Space, Key::Char('6'), Key::Char(','), Key::Char('7'), Key::Enter];
        assert_eq!(keys(&mut m, &typed), [Act::Switch(1), Act::Nothing, Act::Switch(5), Act::Nothing, Act::Switch(6), Act::Nothing]);
        assert_eq!(m.key(Key::Enter), Act::Done);
        assert_eq!(m.key(Key::Esc), Act::Done);
        // A number that could go on is ended by Enter.
        let mut m = Menu::new(12, 0).numbered(1).many();
        assert_eq!(keys(&mut m, &[Key::Char('1'), Key::Enter, Key::Enter]), [Act::Draw, Act::Switch(0), Act::Done]);
    }
}
