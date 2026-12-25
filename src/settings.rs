//! The settings file. The list's own settings page changes it too.

use std::path::{Path, PathBuf};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DELETE, VK_F1, VK_F3, VK_F5, VK_F11, VK_INSERT, VK_NUMPAD0};

use crate::pad;
use crate::theme::Theme;

const DEFAULT: &str = "\
# Trophycase. The settings page of the list changes this file too.\r
# Restart the game after a change made here.\r
\r
# Key that opens and closes the list in game: F1 to F24, A to Z, 0 to 9,\r
# Num0 to Num9, Insert, Delete, or none.\r
# VODKA uses F5 to F11, Steadyscope F12, and the menus of ViceHook and VISE F4\r
# (VISE also Insert).\r
list_key = F3\r
\r
# Controller buttons that open and close the list, held together: two or more\r
# of A, B, X, Y, LB, RB, LS, RS, Up, Down, Left, Right, View and Menu, or none.\r
# VODKA uses View+Menu.\r
list_buttons = View+Y\r
\r
# Trophycase, PlayStation or Xbox.\r
theme = Trophycase\r
";

pub struct Settings {
    path: PathBuf,
    /// Opens the list; None for no key.
    pub list_key: Option<u16>,
    /// Controller buttons that open it together; None for none.
    pub list_buttons: Option<u32>,
    pub theme: Theme,
}

impl Settings {
    /// Writes the file if there is none yet.
    pub fn load(path: &Path) -> Settings {
        let text = std::fs::read_to_string(path).unwrap_or_else(|_| {
            if !path.exists() {
                let _ = std::fs::write(path, DEFAULT);
            }
            String::new()
        });
        let theme = value(&text, "theme").and_then(|v| Theme::from_name(&v)).unwrap_or_default();
        // F3 if the line is missing or makes no sense.
        let list_key = match value(&text, "list_key") {
            Some(v) if v.eq_ignore_ascii_case("none") => None,
            v => Some(v.and_then(|v| key_from_name(&v)).unwrap_or(VK_F3)),
        };
        let list_buttons = match value(&text, "list_buttons") {
            Some(v) if v.eq_ignore_ascii_case("none") => None,
            v => Some(v.and_then(|v| pad::chord_from_name(&v)).unwrap_or(pad::VIEW | pad::Y)),
        };
        Settings { path: path.into(), list_key, list_buttons, theme }
    }

    /// Changes only its own lines: the rest of the file is the player's.
    pub fn save(&self) -> std::io::Result<()> {
        let old = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => DEFAULT.into(),
            Err(e) => return Err(e),
        };
        let key = self.list_key.and_then(key_name).unwrap_or("none".into());
        let text = put(&put(&old, "list_key", &key), "theme", self.theme.name());
        let new = self.path.with_extension("new");
        std::fs::write(&new, text)?;
        std::fs::rename(&new, &self.path)
    }
}

/// The name of a line that sets something, in small letters.
fn name(line: &str) -> Option<String> {
    Some(line.split('#').next()?.split_once('=')?.0.trim().to_ascii_lowercase())
}

fn value(text: &str, wanted: &str) -> Option<String> {
    let line = text.lines().find(|l| name(l).as_deref() == Some(wanted))?;
    Some(line.split('#').next()?.split_once('=')?.1.trim().to_owned())
}

fn put(text: &str, wanted: &str, value: &str) -> String {
    let mut found = false;
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        if !found && name(line).as_deref() == Some(wanted) {
            found = true;
            let note = line.find('#').map_or(String::new(), |at| format!(" {}", &line[at..]));
            lines.push(format!("{wanted} = {value}{note}"));
        } else {
            lines.push(line.to_owned());
        }
    }
    if !found {
        lines.push(format!("{wanted} = {value}"));
    }
    lines.join("\r\n") + "\r\n"
}

/// The keys that may open the list. None for all others: the list needs them
/// itself, or they are held together with others.
pub fn key_name(key: u16) -> Option<String> {
    Some(match key {
        VK_INSERT => "Insert".into(),
        VK_DELETE => "Delete".into(),
        0x30..=0x39 | 0x41..=0x5A => char::from(key as u8).to_string(),
        _ if (VK_F1..VK_F1 + 24).contains(&key) => format!("F{}", key - VK_F1 + 1),
        _ if (VK_NUMPAD0..VK_NUMPAD0 + 10).contains(&key) => format!("Num{}", key - VK_NUMPAD0),
        _ => return None,
    })
}

fn key_from_name(name: &str) -> Option<u16> {
    (1..=0xFE).find(|&key| key_name(key).is_some_and(|n| n.eq_ignore_ascii_case(name)))
}

pub fn is_vodkas(key: u16) -> bool {
    (VK_F5..=VK_F11).contains(&key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, text: Option<&str>) -> PathBuf {
        let path = std::env::temp_dir().join(format!("trophycase-{name}-{}.ini", std::process::id()));
        let _ = std::fs::remove_file(&path);
        if let Some(text) = text {
            std::fs::write(&path, text).unwrap();
        }
        path
    }

    #[test]
    fn what_makes_no_sense_is_the_default() {
        let key = |text| Settings::load(&file("keys", Some(text))).list_key;
        assert_eq!((key(DEFAULT), key("List_Key=f4 # mine")), (Some(VK_F3), Some(VK_F1 + 3)));
        assert_eq!((key("list_key = none"), key("list_key = k"), key("list_key=num5")), (None, Some(0x4B), Some(0x65)));
        for odd in ["", "list_key = F99", "list_key = Escape", "list_key = \u{c4}", "# list_key = F1"] {
            assert_eq!(key(odd), Some(VK_F3), "{odd}");
        }
        assert_eq!(Settings::load(&file("keys", Some("theme = xbox"))).theme, Theme::Xbox);
        assert_eq!(Settings::load(&file("keys", Some("theme = ?"))).theme, Theme::Trophycase);
    }

    #[test]
    fn buttons_of_the_controller() {
        let buttons = |text| Settings::load(&file("buttons", Some(text))).list_buttons;
        let usual = Some(pad::VIEW | pad::Y);
        assert_eq!([buttons(DEFAULT), buttons(""), buttons("list_buttons = Y")], [usual; 3]);
        assert_eq!((buttons("list_buttons = None"), buttons("list_buttons = lb + rb # x")), (None, Some(0xC00)));
    }

    #[test]
    fn saving_keeps_the_rest_of_the_file() {
        // As written by 0.7.0, without a theme.
        let path = file("save", Some("# mine\r\nlist_key = F4 # yes\r\nother = 1\r\n"));
        let mut s = Settings::load(&path);
        (s.list_key, s.theme) = (Some(0x4B), Theme::PlayStation);
        s.save().unwrap();
        s.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "# mine\r\nlist_key = K # yes\r\nother = 1\r\ntheme = PlayStation\r\n");
        let again = Settings::load(&path);
        assert_eq!((again.list_key, again.theme), (s.list_key, s.theme));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_new_file_has_all_settings() {
        let path = file("new", None);
        Settings::load(&path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT);
        Settings::load(&path).save().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT, "nothing changed");
        std::fs::remove_file(&path).unwrap();
    }
}
