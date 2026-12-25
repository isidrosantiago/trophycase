//! The log file. It is added to, not replaced: a restart must not lose what
//! the session before it found.

use std::io::Write;
use std::path::Path;

use windows_sys::Win32::System::SystemInformation::GetLocalTime;

/// A larger log is put aside at the start, as .old.log.
const LARGE: u64 = 1 << 20;

pub struct Log(Option<std::fs::File>);

impl Log {
    pub fn open(path: &Path) -> Log {
        if std::fs::metadata(path).is_ok_and(|m| m.len() > LARGE) {
            let _ = std::fs::rename(path, path.with_extension("old.log"));
        }
        Log(std::fs::OpenOptions::new().create(true).append(true).open(path).ok())
    }

    pub fn line(&mut self, text: &str) {
        if let Some(f) = &mut self.0 {
            // One write, so a crash cannot leave half a line.
            let _ = f.write_all(format!("{}  {text}\r\n", now()).as_bytes());
        }
    }
}

/// The local time, as 2026-12-22 22:19:21.
pub fn now() -> String {
    // SAFETY: a plain call that fills our struct.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restart_adds_to_the_log_until_it_is_large() {
        let path = std::env::temp_dir().join(format!("trophycase-test-{}.log", std::process::id()));
        for text in ["first", "second"] {
            Log::open(&path).line(text);
        }
        let all = std::fs::read_to_string(&path).unwrap();
        assert!(all.lines().count() == 2 && all.contains("first") && all.contains("second"), "{all}");
        std::fs::write(&path, vec![b'x'; LARGE as usize + 1]).unwrap();
        Log::open(&path).line("third");
        let old = path.with_extension("old.log");
        assert!(old.exists() && std::fs::metadata(&path).unwrap().len() < 100);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&old).unwrap();
    }
}
