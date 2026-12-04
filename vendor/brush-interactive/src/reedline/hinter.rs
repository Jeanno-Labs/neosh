//! neosh: the grey hint after the cursor, as zsh-autosuggestions' strategy
//! `(history completion)` (NSH-126): the newest history line starting with
//! what is typed, else what Tab would complete the word to, when that is one
//! thing (or a longer common start). Only brush's own completion is asked
//! (bash-completion and files, never carapace), and a command whose
//! completion takes longer than `BUDGET` is not asked again this session.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use nu_ansi_term::Style;
use reedline::{History, SearchQuery};

use crate::{completion, refs};

/// How long a completion may take for its command to be asked again.
pub const BUDGET: Duration = Duration::from_millis(25);

pub(crate) struct ReedlineHinter<SE: brush_core::ShellExtensions> {
    pub shell: refs::ShellRef<SE>,
    pub style: Option<Style>,
    current: String,
    /// The completion hints found, by directory and line.
    found: HashMap<(String, String), String>,
    /// Commands whose completion was too slow to hint with.
    slow: HashSet<String>,
}

impl<SE: brush_core::ShellExtensions> ReedlineHinter<SE> {
    pub(crate) fn new(shell: refs::ShellRef<SE>, style: Option<Style>) -> Self {
        Self { shell, style, current: String::new(), found: HashMap::new(), slow: HashSet::new() }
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
    /// NSH-126: what Tab would complete the word at the end of `line` to.
    fn completed(&mut self, line: &str, cwd: &str) -> String {
        let key = (cwd.to_string(), line.to_string());
        if let Some(hint) = self.found.get(&key) {
            return hint.clone();
        }
        let command = line.split_whitespace().next().filter(|_| line.contains(char::is_whitespace)).unwrap_or("").to_string();
        if self.slow.contains(&command) {
            return String::new();
        }
        let mut shell = tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(self.shell.lock()));
        if super::validator::for_navi(line, &mut *shell) {
            return String::new();
        }
        let started = Instant::now();
        let completions = tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(completion::complete_async(&mut shell, line, line.len())));
        drop(shell);
        if started.elapsed() > BUDGET {
            self.slow.insert(command);
        }
        let start = completions.insertion_index;
        let typed = line.get(start..start + completions.delete_count).unwrap_or("");
        let hint = if start + completions.delete_count == line.len() { from_candidates(typed, &completions.candidates) } else { String::new() };
        if self.found.len() > 256 {
            self.found.clear();
        }
        self.found.insert(key, hint.clone());
        hint
    }
}

impl<SE: brush_core::ShellExtensions + 'static> reedline::Hinter for ReedlineHinter<SE> {
    fn handle(&mut self, line: &str, pos: usize, history: &dyn History, use_ansi_coloring: bool, cwd: &str) -> String {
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
                self.current = self.completed(line, cwd);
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
