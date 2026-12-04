//! neosh: the grey hint after the cursor, as zsh-autosuggestions' strategy
//! `(history completion)` (NSH-126): the newest history line starting with
//! what is typed, else what neosh's own quick completer (`set_suggest`)
//! gives for the last word. brush's completion engine is never asked, so
//! no bash-completion function runs as you type.

use nu_ansi_term::Style;
use reedline::{History, SearchQuery};

use crate::refs;

/// neosh: the rest of the line's last word its quick completer gives, or
/// `None` when it gave up (out of time). It is given the shell, a
/// `brush_core::Shell<SE>`, to downcast.
pub type Suggest = fn(&str, &mut dyn std::any::Any) -> Option<String>;

static SUGGEST: std::sync::OnceLock<Suggest> = std::sync::OnceLock::new();

/// neosh: sets the completer `Suggest` describes, once.
pub fn set_suggest(suggest: Suggest) {
    let _ = SUGGEST.set(suggest);
}

pub(crate) struct ReedlineHinter<SE: brush_core::ShellExtensions> {
    pub shell: refs::ShellRef<SE>,
    pub style: Option<Style>,
    current: String,
}

impl<SE: brush_core::ShellExtensions> ReedlineHinter<SE> {
    pub(crate) fn new(shell: refs::ShellRef<SE>, style: Option<Style>) -> Self {
        Self { shell, style, current: String::new() }
    }
}

/// What `NEOSH_SUGGEST` asks for: history then completion (the default),
/// `history` alone, or `off`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strategy {
    /// History, then completion.
    Both,
    /// History alone.
    History,
    /// No hint.
    Off,
}

/// The strategy `NEOSH_SUGGEST` names.
pub fn strategy(value: Option<&str>) -> Strategy {
    match value.map(str::trim) {
        Some("off" | "none") => Strategy::Off,
        Some("history") => Strategy::History,
        _ => Strategy::Both,
    }
}

/// The hint Tab's candidates give for `typed`: the rest of the only one
/// starting with it, else the rest of their common start; nothing when that
/// adds no more than a space.
pub fn from_candidates(typed: &str, candidates: &[String]) -> String {
    let fitting: Vec<&str> = candidates.iter().map(String::as_str).filter(|c| c.starts_with(typed)).collect();
    let Some(first) = fitting.first() else { return String::new() };
    if fitting.len() != candidates.len() {
        return String::new();
    }
    let mut common = first.len();
    for c in &fitting[1..] {
        common = first.char_indices().zip(c.chars()).take_while(|((_, a), b)| a == b).last().map_or(0, |((i, a), _)| i + a.len_utf8()).min(common);
    }
    let rest = first.get(typed.len()..common).unwrap_or("");
    if rest.trim().is_empty() { String::new() } else { rest.to_string() }
}

impl<SE: brush_core::ShellExtensions + 'static> ReedlineHinter<SE> {
    /// NSH-126: the quick completer's hint for the line, never waiting for the shell.
    fn completed(&mut self, line: &str) -> String {
        let (Some(suggest), Ok(mut shell)) = (SUGGEST.get(), self.shell.try_lock()) else {
            return String::new();
        };
        if super::validator::for_navi(line, &mut *shell) {
            return String::new();
        }
        // `None`: given up, no hint now.
        suggest(line, &mut *shell).unwrap_or_default()
    }
}

impl<SE: brush_core::ShellExtensions + 'static> reedline::Hinter for ReedlineHinter<SE> {
    fn handle(&mut self, line: &str, pos: usize, history: &dyn History, use_ansi_coloring: bool, _cwd: &str) -> String {
        let strategy = match self.shell.try_lock() {
            Ok(s) => strategy(s.env_str("NEOSH_SUGGEST").as_deref()),
            Err(_) => Strategy::History,
        };
        self.current = String::new();
        if strategy != Strategy::Off && !line.is_empty() {
            self.current = history
                .search(SearchQuery::last_with_prefix(line.to_string(), history.session()))
                .ok()
                .and_then(|found| found.first().map(|e| e.command_line.get(line.len()..).unwrap_or_default().to_string()))
                .unwrap_or_default();
            // Then completion, at the line's end, where a word is being typed.
            if self.current.is_empty() && strategy == Strategy::Both && pos == line.len() && !line.trim().is_empty() {
                self.current = self.completed(line);
            }
        }
        match self.style.filter(|_| use_ansi_coloring && !self.current.is_empty()) {
            Some(style) => style.paint(&self.current).to_string(),
            None => self.current.clone(),
        }
    }

    fn complete_hint(&self) -> String {
        self.current.clone()
    }

    fn next_hint_token(&self) -> String {
        // As reedline's: the first word, with the spaces before it.
        let lead = self.current.len() - self.current.trim_start().len();
        let word = self.current[lead..].find(char::is_whitespace).map_or(self.current.len(), |i| lead + i);
        self.current[..word].to_string()
    }
}
