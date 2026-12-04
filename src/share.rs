//! History written as it runs, as zsh's `incappendhistory`, and with
//! `NEOSH_SHARE_HISTORY=1` shared between the neosh sessions open at once,
//! as zsh's `sharehistory` (NSH-121): each line goes to the history file at
//! the next prompt, and when shared the lines other sessions wrote since are
//! read in then.

use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::os::unix::fs::MetadataExt as _;
use std::os::unix::io::AsRawFd as _;
use std::path::{Path, PathBuf};

use brush_core::history::{History, Item, ItemTimestamp};

/// Whether `NEOSH_SHARE_HISTORY` turns sharing on (`1`, `on`, `yes`, `true`).
pub fn on(value: Option<&str>) -> bool {
    matches!(value.map(str::trim), Some("1" | "on" | "yes" | "true"))
}

/// How far into the history file this session has read.
pub struct Shared {
    path: PathBuf,
    offset: u64,
    inode: u64,
}

/// `f` run on `path` opened to read and append, under its lock, so sessions
/// writing at once do not mix their lines. A file moved over meanwhile (by
/// NSH-27's trim) is opened again.
pub fn locked<T>(path: &Path, f: impl FnOnce(&mut File) -> std::io::Result<T>) -> std::io::Result<T> {
    loop {
        let mut file = File::options().read(true).append(true).create(true).open(path)?;
        // SAFETY: a valid descriptor; the lock goes with the file when it closes.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let same = std::fs::metadata(path).is_ok_and(|m| m.ino() == file.metadata().map(|f| f.ino()).unwrap_or(0));
        if same {
            return f(&mut file);
        }
    }
}

impl Shared {
    /// From the file's end as it is now: what is there was read at start.
    pub fn new(path: &Path) -> Shared {
        let meta = std::fs::metadata(path).ok();
        Shared { path: path.to_path_buf(), offset: meta.as_ref().map_or(0, |m| m.len()), inode: meta.map_or(0, |m| m.ino()) }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends `ours` and, when `read`, returns the lines others wrote since
    /// last time; unread, they are passed over.
    pub fn exchange(&mut self, ours: &str, read: bool) -> std::io::Result<String> {
        locked(&self.path.clone(), |file| {
            let meta = file.metadata()?;
            // Cut or moved over by another session: what it holds was seen.
            // Made since this session started: all of it is new.
            if self.inode == 0 {
                self.inode = meta.ino();
                self.offset = 0;
            } else if meta.ino() != self.inode || meta.len() < self.offset {
                self.inode = meta.ino();
                self.offset = meta.len();
            }
            let mut bytes = Vec::new();
            if read {
                file.seek(SeekFrom::Start(self.offset))?;
                file.read_to_end(&mut bytes)?;
            }
            let theirs = String::from_utf8_lossy(&bytes).into_owned();
            if !ours.is_empty() {
                file.write_all(ours.as_bytes())?;
                file.flush()?;
            }
            self.offset = file.metadata()?.len();
            Ok(theirs)
        })
    }
}

/// The history file's text for `items`, a `#<seconds>` line before each when
/// `stamps`, as brush writes it.
pub fn text(items: &[Item], stamps: bool) -> String {
    let mut out = String::new();
    for item in items {
        if let (true, Some(t)) = (stamps, item.timestamp) {
            out.push_str(&format!("#{}\n", t.timestamp()));
        }
        out.push_str(&item.command_line);
        out.push('\n');
    }
    out
}

/// The commands in history file text, each with its timestamp if it has one.
pub fn parse(text: &str) -> Vec<Item> {
    let mut items = Vec::new();
    let mut stamp = None;
    for line in text.lines() {
        if let Some(seconds) = line.strip_prefix('#') {
            stamp = seconds.trim().parse::<i64>().ok().and_then(|s| ItemTimestamp::from_timestamp(s, 0));
            continue;
        }
        items.push(Item { id: 0, command_line: line.to_string(), timestamp: stamp.take(), dirty: false });
    }
    items
}

/// This session's unwritten lines written, each once; with `read`, others'
/// read in before them, so history is in the file's order and ↑ still finds
/// this session's last line first.
pub fn sync(history: &mut History, shared: &mut Shared, stamps: bool, read: bool) -> std::io::Result<()> {
    // Unwritten lines are the newest: read from the end.
    let newest = brush_core::history::Query { direction: brush_core::history::Direction::Backward, ..Default::default() };
    let mut ours: Vec<Item> = history.search(newest).map(|found| found.take_while(|i| i.dirty).cloned().collect()).unwrap_or_default();
    ours.reverse();
    let theirs = parse(&shared.exchange(&text(&ours, stamps), read)?);
    if theirs.is_empty() {
        for item in ours {
            let _ = history.update_by_id(item.id, Item { dirty: false, ..item });
        }
        return Ok(());
    }
    for item in &ours {
        let _ = history.delete_item_by_id(item.id);
    }
    for item in theirs.into_iter().chain(ours.into_iter().map(|i| Item { dirty: false, ..i })) {
        let _ = history.add(item);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("neosh-share-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    fn lines(h: &History) -> Vec<String> {
        h.iter().map(|i| i.command_line.clone()).collect()
    }

    // NSH-121
    #[test]
    fn two_sessions_see_each_other_s_lines_at_their_next_prompt() {
        let path = temp("two");
        std::fs::write(&path, "old\n").unwrap();
        let (mut a, mut b) = (Shared::new(&path), Shared::new(&path));
        let (mut ha, mut hb) = (History::default(), History::default());
        ha.add(Item::new("from a")).unwrap();
        sync(&mut ha, &mut a, false, true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old\nfrom a\n");
        hb.add(Item::new("from b")).unwrap();
        sync(&mut hb, &mut b, false, true).unwrap();
        assert_eq!(lines(&hb), ["from a", "from b"], "a's read in before b's own");
        sync(&mut ha, &mut a, false, true).unwrap();
        assert_eq!(lines(&ha), ["from a", "from b"]);
        assert!(ha.iter().all(|i| !i.dirty), "written once");
        sync(&mut ha, &mut a, false, true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old\nfrom a\nfrom b\n");
        std::fs::remove_file(&path).unwrap();
    }

    // NSH-121
    #[test]
    fn timestamps_are_kept_as_brush_has_them() {
        let path = temp("stamps");
        let mut a = Shared::new(&path);
        let mut h = History::default();
        let mut item = Item::new("ls");
        item.timestamp = ItemTimestamp::from_timestamp(1_700_000_000, 0);
        h.add(item).unwrap();
        sync(&mut h, &mut a, true, true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "#1700000000\nls\n");
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"#1700000005\npwd\n").unwrap();
        sync(&mut h, &mut a, true, true).unwrap();
        assert_eq!(lines(&h), ["ls", "pwd"]);
        assert_eq!(h.iter().last().unwrap().timestamp.unwrap().timestamp(), 1_700_000_005);
        std::fs::remove_file(&path).unwrap();
    }

    // NSH-121
    #[test]
    fn a_file_cut_by_another_session_is_not_read_again() {
        let path = temp("cut");
        std::fs::write(&path, "a\nb\nc\n").unwrap();
        let mut s = Shared::new(&path);
        crate::histsize::trim_file(&path, 1).unwrap();
        let mut h = History::default();
        sync(&mut h, &mut s, false, true).unwrap();
        assert!(lines(&h).is_empty(), "{:?}", lines(&h));
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"d\n").unwrap();
        sync(&mut h, &mut s, false, true).unwrap();
        assert_eq!(lines(&h), ["d"]);
        std::fs::remove_file(&path).unwrap();
    }

    // NSH-121
    #[test]
    fn a_file_made_by_another_session_is_read_from_its_start() {
        let path = temp("made");
        let mut s = Shared::new(&path);
        std::fs::write(&path, "first\n").unwrap();
        let mut h = History::default();
        sync(&mut h, &mut s, false, true).unwrap();
        assert_eq!(lines(&h), ["first"]);
        std::fs::remove_file(&path).unwrap();
    }

    // NSH-121
    #[test]
    fn unshared_lines_are_written_and_others_passed_over() {
        let path = temp("unshared");
        let (mut a, mut b) = (Shared::new(&path), Shared::new(&path));
        let (mut ha, mut hb) = (History::default(), History::default());
        ha.add(Item::new("from a")).unwrap();
        sync(&mut ha, &mut a, false, false).unwrap();
        hb.add(Item::new("from b")).unwrap();
        sync(&mut hb, &mut b, false, false).unwrap();
        assert_eq!(lines(&hb), ["from b"]);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "from a\nfrom b\n");
        // Shared from now on: only what is written after.
        sync(&mut ha, &mut a, false, false).unwrap();
        hb.add(Item::new("later b")).unwrap();
        sync(&mut hb, &mut b, false, false).unwrap();
        sync(&mut ha, &mut a, false, true).unwrap();
        assert_eq!(lines(&ha), ["from a", "later b"]);
        std::fs::remove_file(&path).unwrap();
    }

    // NSH-121
    #[test]
    fn sharing_is_off_unless_turned_on() {
        assert!(!on(None) && !on(Some("0")) && !on(Some("")));
        assert!(on(Some("1")) && on(Some("on")) && on(Some("yes")));
    }
}
