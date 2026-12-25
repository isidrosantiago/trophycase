//! How far each achievement is, kept in a small text file.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::achievements::TOTAL;

const HEAD: &str = "# Trophycase: ID, percent, and when it was first seen unlocked. Delete this file to start over.";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    percent: u32,
    unlocked: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    /// Already known, or not a sensible report.
    Nothing,
    Progress,
    Unlocked,
}

pub struct Progress {
    path: PathBuf,
    entries: BTreeMap<u32, Entry>,
    /// Off if the file is there but could not be read: it must not be replaced.
    may_save: bool,
}

impl Progress {
    /// Reads the file; the text is a warning for the log.
    pub fn load(path: &Path) -> (Progress, Option<String>) {
        let mut progress = Progress { path: path.into(), entries: BTreeMap::new(), may_save: true };
        let text = match std::fs::read(path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) if e.kind() == ErrorKind::NotFound => return (progress, None),
            Err(e) => {
                progress.may_save = false;
                return (progress, Some(format!("the progress file cannot be read, so nothing will be saved: {e}")));
            }
        };
        let mut bad = 0;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            match parse(line) {
                Some((id, entry)) => {
                    progress.entries.insert(id, entry);
                }
                None => bad += 1,
            }
        }
        if bad == 0 {
            return (progress, None);
        }
        progress.may_save = std::fs::copy(path, path.with_extension("bad.txt")).is_ok();
        let what = if progress.may_save {
            "a copy was kept as progress.bad.txt"
        } else {
            "it could not be copied, so nothing will be saved"
        };
        (progress, Some(format!("{bad} lines of the progress file make no sense; {what}")))
    }

    /// Takes a report in. Percent never goes down: an older save may be loaded.
    pub fn report(&mut self, id: u32, percent: u32, now: &str) -> Change {
        let known = self.entries.get(&id).is_some_and(|e| e.percent >= percent);
        if known || id == u32::MAX || percent > 100 {
            return Change::Nothing;
        }
        let done = percent == 100;
        self.entries.insert(id, Entry { percent, unlocked: done.then(|| now.to_owned()) });
        if done { Change::Unlocked } else { Change::Progress }
    }

    pub fn ids(&self) -> impl Iterator<Item = u32> {
        self.entries.keys().copied()
    }

    /// Its percent, and when it was first seen unlocked.
    pub fn get(&self, id: u32) -> Option<(u32, Option<&str>)> {
        self.entries.get(&id).map(|e| (e.percent, e.unlocked.as_deref()))
    }

    pub fn unlocked(&self) -> usize {
        self.entries.values().filter(|e| e.percent == 100).count()
    }

    /// All of the original game are unlocked: what may be added later does not
    /// count for the platinum trophy or the Mythic achievement.
    pub fn whole(&self) -> bool {
        (1..=TOTAL as u32).all(|id| self.get(id).is_some_and(|(percent, _)| percent == 100))
    }

    /// Written beside the file and then put in its place, so a crash leaves
    /// the old one or the new one.
    pub fn save(&self) -> std::io::Result<()> {
        if !self.may_save {
            return Ok(());
        }
        let mut text = format!("{HEAD}\r\n");
        for (id, e) in &self.entries {
            text += &format!("{id} {} {}\r\n", e.percent, e.unlocked.as_deref().unwrap_or("-"));
        }
        let new = self.path.with_extension("new");
        let mut file = std::fs::File::create(&new)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&new, &self.path)
    }
}

fn parse(line: &str) -> Option<(u32, Entry)> {
    let mut parts = line.splitn(3, ' ');
    let id = parts.next()?.parse().ok()?;
    let percent = parts.next()?.parse().ok().filter(|&p: &u32| p <= 100)?;
    let when = parts.next().filter(|w| *w != "-" && percent == 100).map(str::to_owned);
    Some((id, Entry { percent, unlocked: when }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("trophycase-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("progress.txt")
    }

    #[test]
    fn only_news_counts_and_percent_never_drops() {
        let mut p = Progress::load(&file("rules")).0;
        assert_eq!(p.report(18, 25, "a"), Change::Progress);
        assert_eq!(p.report(18, 25, "b"), Change::Nothing);
        assert_eq!(p.report(18, 20, "b"), Change::Nothing);
        assert_eq!(p.report(18, 100, "c"), Change::Unlocked);
        assert_eq!(p.report(18, 100, "d"), Change::Nothing);
        assert_eq!(p.report(18, 5, "d"), Change::Nothing);
        assert_eq!((p.report(u32::MAX, 100, "e"), p.report(3, 101, "e")), (Change::Nothing, Change::Nothing));
        assert_eq!((p.unlocked(), p.entries[&18].unlocked.as_deref()), (1, Some("c")));
    }

    #[test]
    fn it_is_whole_with_all_of_the_original_game() {
        let mut p = Progress::load(&file("whole")).0;
        (2..=TOTAL as u32 + 1).for_each(|id| assert_eq!(p.report(id, 100, "a"), Change::Unlocked));
        assert!(!p.whole(), "one is missing, though there are as many");
        p.report(1, 100, "b");
        assert!(p.whole());
    }

    #[test]
    fn it_is_the_same_after_a_restart() {
        let path = file("again");
        let mut p = Progress::load(&path).0;
        p.report(14, 0, "x");
        p.report(18, 25, "x");
        p.report(1, 100, "2026-12-22 22:22:11");
        p.save().unwrap();
        p.save().unwrap(); // replaces the first
        let (mut q, warning) = Progress::load(&path);
        assert_eq!((&q.entries, warning), (&p.entries, None));
        assert_eq!(q.report(1, 100, "later"), Change::Nothing);
    }

    #[test]
    fn a_damaged_file_is_kept_and_the_good_lines_used() {
        let path = file("bad");
        std::fs::write(&path, b"# head\n7 100 then\n\xff\xfe??\n9 900 -\n18 25 -\n").unwrap();
        let (p, warning) = Progress::load(&path);
        assert!(warning.unwrap().starts_with("2 lines"));
        assert_eq!(p.entries.keys().copied().collect::<Vec<_>>(), [7, 18]);
        assert!(path.with_extension("bad.txt").exists());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_replaced() {
        let path = file("locked");
        std::fs::create_dir(&path).unwrap(); // reading a folder fails
        let (p, warning) = Progress::load(&path);
        assert!(warning.is_some() && p.save().is_ok() && path.is_dir());
    }
}
