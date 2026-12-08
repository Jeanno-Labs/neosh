//! The quick completer behind the grey hint (NSH-126): command names for the
//! first word, file and folder names for the others, from folder listings
//! cached by their modification time. Disk is only read on a worker thread
//! the hint waits on for `BUDGET`; past that there is no hint this
//! keystroke, and a folder that took longer is not read again this session.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use crate::errors::Extensions as SE;

/// How long a hint waits for the disk.
pub const BUDGET: Duration = Duration::from_millis(5);

/// A folder slower than this to read is skipped from then on; one read
/// late but within it is kept, for the next keystroke (a busy machine).
pub const SLOW: Duration = Duration::from_millis(200);

/// A name in a folder, whether it is a folder, and whether it is a link
/// (looked through only for a sole candidate, as only its `/` shows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    pub link: bool,
}

type Listing = Arc<Vec<Entry>>;

#[derive(Default)]
struct Cache {
    dirs: HashMap<PathBuf, (SystemTime, Listing)>,
    /// Folders that took longer than `SLOW` to read, skipped from then on.
    slow: HashSet<PathBuf>,
    /// Folders a worker is reading now, not asked for twice.
    reading: HashSet<PathBuf>,
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

/// Why a folder's names are not there.
#[derive(Debug, PartialEq, Eq)]
pub enum Skip {
    /// It was slow once, or is not there: left out.
    Out,
    /// Another worker is still reading it: the hint gives up.
    Busy,
}

/// A folder's names, from the cache while its modification time holds.
/// Called on a worker: it may wait on the disk.
fn listing(dir: &Path) -> Result<Listing, Skip> {
    {
        let mut c = cache().lock().map_err(|_| Skip::Busy)?;
        if c.slow.contains(dir) {
            return Err(Skip::Out);
        }
        if !c.reading.insert(dir.to_path_buf()) {
            return Err(Skip::Busy);
        }
    }
    let started = Instant::now();
    let found = read(dir);
    let mut c = cache().lock().map_err(|_| Skip::Busy)?;
    c.reading.remove(dir);
    if started.elapsed() > SLOW {
        c.slow.insert(dir.to_path_buf());
    }
    let (mtime, entries) = found.ok_or(Skip::Out)?;
    c.dirs.insert(dir.to_path_buf(), (mtime, entries.clone()));
    Ok(entries)
}

fn read(dir: &Path) -> Option<(SystemTime, Listing)> {
    let mtime = std::fs::metadata(dir).ok()?.modified().ok()?;
    if let Some((at, entries)) = cache().lock().ok()?.dirs.get(dir) {
        if *at == mtime {
            return Some((mtime, entries.clone()));
        }
    }
    let mut entries: Vec<Entry> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| {
            let kind = e.file_type().ok();
            Entry { name: e.file_name().to_string_lossy().into_owned(), dir: kind.is_some_and(|k| k.is_dir()), link: kind.is_some_and(|k| k.is_symlink()) }
        })
        .collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Some((mtime, Arc::new(entries)))
}

/// `f` on a worker, its answer if it comes within `wait`. Waited on in short
/// slices: macOS lets one long timed wait run late by several milliseconds.
fn within<T: Send + 'static>(wait: Duration, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let end = Instant::now() + wait;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    loop {
        let left = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
        match rx.recv_timeout(left.min(Duration::from_micros(500))) {
            Ok(answer) => return Some(answer),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => return None,
        }
    }
}

/// Reads these folders into the cache ahead of the first hint (PATH's, the
/// current one), on a thread of its own.
pub fn warm(dirs: Vec<PathBuf>) {
    std::thread::spawn(move || {
        for dir in dirs {
            let _ = listing(&dir);
        }
    });
}

/// NSH-98's first stage: starting with `typed`, in any case when it is in lower case.
fn starts(name: &str, typed: &str) -> bool {
    let fold = !typed.chars().any(char::is_uppercase);
    let mut c = name.chars();
    typed.chars().all(|t| c.next().is_some_and(|c| c == t || (fold && c.to_lowercase().eq(t.to_lowercase()))))
}

/// The folder a word's names are in, and the part of the word naming one in it.
pub fn split(word: &str, cwd: &Path, home: Option<&Path>) -> Option<(PathBuf, String)> {
    let (folder, name) = match word.rfind('/') {
        Some(i) => (&word[..=i], &word[i + 1..]),
        None => ("", word),
    };
    let base = if let Some(rest) = folder.strip_prefix("~/") {
        home?.join(rest)
    } else if folder.starts_with('~') {
        return None;
    } else {
        cwd.join(folder)
    };
    Some((base, name.to_string()))
}

/// The candidates in `dir` among `entries` for `typed`: folders with a `/`,
/// hidden names only for a word starting with `.`.
pub fn names(dir: &Path, entries: &[Entry], typed: &str) -> Vec<String> {
    let found: Vec<&Entry> = entries.iter().filter(|e| (typed.starts_with('.') || !e.name.starts_with('.')) && starts(&e.name, typed)).collect();
    let sole = found.len() == 1;
    found
        .into_iter()
        .map(|e| if e.dir || (sole && e.link && dir.join(&e.name).is_dir()) { format!("{}/", e.name) } else { e.name.clone() })
        .collect()
}

/// NSH-126: the hint for the last word of `line`, `None` when the disk did
/// not answer in time.
pub fn hint(line: &str, shell: &mut dyn std::any::Any) -> Option<String> {
    let Some(shell) = shell.downcast_mut::<brush_core::Shell<SE>>() else { return Some(String::new()) };
    let w = crate::complete::words(line, line.len());
    if w.quoted || w.current.is_empty() || line.ends_with(char::is_whitespace) {
        return Some(String::new());
    }
    let deadline = Instant::now() + BUDGET;
    let candidates = if w.before.is_empty() && !w.redirected && !w.current.contains('/') {
        // A command: what PATH's folders hold, and the shell's own.
        let path: Vec<PathBuf> = std::env::split_paths(shell.env_str("PATH").as_deref().unwrap_or("")).filter(|p| p.is_absolute()).collect();
        let typed = w.current.clone();
        let mut found = within(BUDGET, move || -> Option<Vec<String>> {
            let mut all = Vec::new();
            for dir in &path {
                match listing(dir) {
                    Ok(entries) => all.extend(entries.iter().filter(|e| !e.dir && starts(&e.name, &typed)).map(|e| e.name.clone())),
                    Err(Skip::Out) => {}
                    Err(Skip::Busy) => return None,
                }
            }
            Some(all)
        })
        .flatten()?;
        let own = shell.builtins().keys().cloned().chain(shell.funcs().iter().map(|(n, _)| n.clone()).filter(|n| !n.starts_with('_'))).chain(shell.aliases().keys().cloned());
        found.extend(own.filter(|n| starts(n, &w.current)));
        found.sort();
        found.dedup();
        found
    } else {
        let home = shell.env_str("HOME").map(|h| PathBuf::from(h.as_ref()));
        let Some((dir, typed)) = split(&w.current, shell.working_dir(), home.as_deref()) else { return Some(String::new()) };
        let left = deadline.saturating_duration_since(Instant::now());
        match within(left, move || listing(&dir).map(|entries| names(&dir, &entries, &typed)))? {
            Ok(found) => found,
            Err(Skip::Out) => Vec::new(),
            Err(Skip::Busy) => return None,
        }
    };
    let typed = w.current.rsplit('/').next().unwrap_or("");
    let typed = if w.before.is_empty() && !w.current.contains('/') { w.current.as_str() } else { typed };
    let rest = brush_interactive::hinter::from_candidates(typed, &candidates);
    if rest.is_empty() {
        return Some(rest);
    }
    Some(brush_core::escape::quote_if_needed(&rest, brush_core::escape::QuoteMode::BackslashEscape).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("neosh-suggest-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // NSH-126
    #[test]
    fn a_word_is_looked_for_in_its_folder() {
        let cwd = Path::new("/w");
        let home = Some(Path::new("/h"));
        assert_eq!(split("Doc", cwd, home), Some((PathBuf::from("/w/"), "Doc".into())));
        assert_eq!(split("src/ma", cwd, home), Some((PathBuf::from("/w/src/"), "ma".into())));
        assert_eq!(split("~/Proj", cwd, home), Some((PathBuf::from("/h/"), "Proj".into())));
        assert_eq!(split("/usr/lo", cwd, home), Some((PathBuf::from("/usr/"), "lo".into())));
        assert_eq!(split("~other/x", cwd, home), None);
    }

    // NSH-126
    #[test]
    fn names_start_as_typed_folders_end_in_a_slash_hidden_ones_on_a_dot() {
        let e = |n: &str, dir| Entry { name: n.into(), dir, link: false };
        let entries = [e(".git", true), e("Documents", true), e("docs.txt", false), e("main.rs", false)];
        let here = Path::new("/nowhere");
        assert_eq!(names(here, &entries, "doc"), ["Documents/", "docs.txt"]);
        assert_eq!(names(here, &entries, "Doc"), ["Documents/"]);
        assert_eq!(names(here, &entries, ""), ["Documents/", "docs.txt", "main.rs"]);
        assert_eq!(names(here, &entries, ".g"), [".git/"]);
    }

    // NSH-126
    #[test]
    fn a_listing_is_cached_until_the_folder_changes() {
        let dir = temp("cache");
        std::fs::create_dir(dir.join("alpha")).unwrap();
        std::fs::write(dir.join("beta.txt"), "").unwrap();
        let first = listing(&dir).unwrap();
        assert_eq!(listing(&dir.join("missing")), Err(Skip::Out));
        assert_eq!(*first, [Entry { name: "alpha".into(), dir: true, link: false }, Entry { name: "beta.txt".into(), dir: false, link: false }]);
        assert!(Arc::ptr_eq(&first, &listing(&dir).unwrap()), "from the cache");
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(dir.join("gamma"), "").unwrap();
        assert_eq!(listing(&dir).unwrap().len(), 3, "read again once changed");
        // A link to a folder: its `/` once it is the only candidate.
        std::os::unix::fs::symlink(dir.join("alpha"), dir.join("alps")).unwrap();
        let entries = listing(&dir).unwrap();
        assert_eq!(names(&dir, &entries, "al"), ["alpha/", "alps"]);
        assert_eq!(names(&dir, &entries, "alp"), ["alpha/", "alps"]);
        assert_eq!(names(&dir, &entries, "alps"), ["alps/"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // NSH-126
    #[test]
    fn a_slow_folder_is_given_up_and_skipped_after() {
        let dir = temp("slow");
        assert_eq!(within(Duration::from_millis(5), || std::thread::sleep(Duration::from_millis(50))), None);
        cache().lock().unwrap().slow.insert(dir.clone());
        assert_eq!(listing(&dir), Err(Skip::Out));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
