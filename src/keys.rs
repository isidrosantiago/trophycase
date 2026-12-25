//! The keys of the list.
//!
//! While the list is open its keys are taken before the game sees them; all
//! others go on to the game. A key whose press was taken has its release and
//! repeats taken too, also after the list closed: else holding Esc to close it
//! would open the pause menu. A key the game already saw go down is released
//! for the game as well: else it would seem held for ever.

use std::ptr::null_mut;
use std::sync::{Mutex, MutexGuard};

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN, LLKHF_UP, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
    Left,
    Right,
    Enter,
    Close,
}

struct Held {
    key: u16,
    /// The game never saw it go down.
    ours: bool,
}

struct State {
    open: bool,
    toggle: u16,
    /// The next key is not for the list: it may become the one that opens it.
    asking: bool,
    answer: Option<u16>,
    held: Vec<Held>,
    pressed: Vec<Press>,
}

static STATE: Mutex<State> = Mutex::new(State::new());

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

impl State {
    const fn new() -> State {
        State { open: false, toggle: 0, asking: false, answer: None, held: Vec::new(), pressed: Vec::new() }
    }

    fn meaning(&self, key: u16) -> Option<Press> {
        Some(match key {
            VK_UP => Press::Up,
            VK_DOWN => Press::Down,
            VK_PRIOR => Press::PageUp,
            VK_NEXT => Press::PageDown,
            VK_HOME => Press::First,
            VK_END => Press::Last,
            VK_LEFT => Press::Left,
            VK_RIGHT => Press::Right,
            VK_RETURN => Press::Enter,
            VK_ESCAPE => Press::Close,
            _ if key == self.toggle => Press::Close,
            _ => return None,
        })
    }

    /// A key goes down or up; true takes it from the game. `seen_down`: the
    /// game sees it as down already.
    fn key(&mut self, key: u16, down: bool, alt: bool, seen_down: bool) -> bool {
        let held = self.held.iter().position(|h| h.key == key);
        if !down {
            return held.is_some_and(|i| self.held.swap_remove(i).ours);
        }
        if held.is_none() {
            // Alt+F4 and the like are Windows' own.
            if !self.open || alt {
                return false;
            }
            if self.asking {
                // A key held since before is not an answer.
                if seen_down {
                    return false;
                }
                self.asking = false;
                self.answer = Some(key);
                self.held.push(Held { key, ours: true });
                return true;
            }
            if self.meaning(key).is_none() {
                return false;
            }
            self.held.push(Held { key, ours: !seen_down });
        }
        let Some(press) = self.meaning(key) else { return true };
        // Held down, only moving goes on.
        let moves = matches!(press, Press::Up | Press::Down | Press::PageUp | Press::PageDown);
        if self.open && (moves || held.is_none() && !seen_down) {
            self.pressed.push(press);
        }
        true
    }
}

/// Used by one thread, which must handle its messages quickly while the list
/// is open: Windows asks it about every key.
pub struct Keys {
    module: usize,
    hook: HHOOK,
}

impl Keys {
    pub fn new(module: usize, toggle: u16) -> Keys {
        state().toggle = toggle;
        Keys { module, hook: null_mut() }
    }

    /// The list opens. If by its key, the game has seen that. False if Windows
    /// refuses.
    pub fn open(&mut self) -> bool {
        if self.hook.is_null() {
            // SAFETY: a procedure that lives as long as the DLL.
            self.hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(procedure), self.module as _, 0) };
        }
        let mut s = state();
        s.open = !self.hook.is_null();
        s.pressed.clear();
        (s.asking, s.answer) = (false, None);
        let key = s.toggle;
        if s.open && is_down(key) && !s.held.iter().any(|h| h.key == key) {
            s.held.push(Held { key, ours: false });
        }
        s.open
    }

    pub fn close(&mut self) {
        let mut s = state();
        (s.open, s.asking, s.answer) = (false, false, None);
    }

    /// Takes the next key, whatever it is, for [`Keys::answer`].
    pub fn ask(&mut self) {
        state().asking = true;
    }

    /// Keys are for the list again.
    pub fn stop_asking(&mut self) {
        let mut s = state();
        (s.asking, s.answer) = (false, None);
    }

    pub fn answer(&mut self) -> Option<u16> {
        state().answer.take()
    }

    /// Another key opens and closes the list from now on.
    pub fn set_toggle(&mut self, key: u16) {
        state().toggle = key;
    }

    /// What was pressed since the last call. Lets go of the keyboard once the
    /// list is closed and its keys are up.
    pub fn take(&mut self) -> Vec<Press> {
        let mut s = state();
        if !s.open && !self.hook.is_null() && !s.held.iter().any(|h| h.ours) {
            s.held.clear();
            // SAFETY: our own hook.
            unsafe { UnhookWindowsHookEx(self.hook) };
            self.hook = null_mut();
        }
        std::mem::take(&mut s.pressed)
    }
}

/// As if the player pressed it and let go.
#[cfg(test)]
pub fn press(key: u16) {
    let mut s = state();
    s.key(key, true, false, false);
    s.key(key, false, false, false);
}

/// The key is down and Alt is not.
pub fn is_down_alone(key: u16) -> bool {
    is_down(key) && !is_down(VK_MENU)
}

fn is_down(key: u16) -> bool {
    // SAFETY: a plain call. The top bit: the key is down.
    unsafe { GetAsyncKeyState(key.into()) < 0 }
}

unsafe extern "system" fn procedure(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: called by Windows, with this struct for a key.
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(lp as *const KBDLLHOOKSTRUCT);
            let (down, alt) = (k.flags & LLKHF_UP == 0, k.flags & LLKHF_ALTDOWN != 0);
            // Windows changes the key's state after this call only.
            let key = k.vkCode as u16;
            if state().key(key, down, alt, is_down(key)) {
                return 1;
            }
        }
        CallNextHookEx(null_mut(), code, wp, lp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F4;

    const W: u16 = b'W' as u16;

    /// Open, with F4 still down from opening it.
    fn opened() -> State {
        State { open: true, toggle: VK_F4, held: vec![Held { key: VK_F4, ours: false }], ..State::new() }
    }

    #[test]
    fn only_the_lists_keys_are_taken() {
        let mut s = opened();
        assert!(!s.key(W, true, false, false) && !s.key(W, false, false, true));
        assert!(s.key(VK_DOWN, true, false, false) && s.key(VK_DOWN, true, false, false));
        assert!(s.key(VK_DOWN, false, false, false));
        assert_eq!(s.pressed, [Press::Down, Press::Down], "holding it goes on");
    }

    #[test]
    fn the_press_that_opens_it_does_not_close_it() {
        let mut s = opened();
        assert!(s.key(VK_F4, true, false, true), "a repeat");
        assert!(s.pressed.is_empty());
        assert!(!s.key(VK_F4, false, false, true), "the game saw it go down, so it sees it go up");
        assert!(!s.key(VK_F4, true, true, false), "Alt+F4 goes to Windows");
        assert!(s.key(VK_F4, true, false, false));
        assert_eq!(s.pressed, [Press::Close]);
    }

    #[test]
    fn holding_esc_to_close_does_not_reach_the_game() {
        let mut s = opened();
        assert!(s.key(VK_ESCAPE, true, false, false));
        s.open = false;
        assert!(s.key(VK_ESCAPE, true, false, false) && s.key(VK_ESCAPE, false, false, false));
        assert_eq!(s.pressed, [Press::Close]);
        assert!(!s.key(VK_ESCAPE, true, false, false), "the next one is the game's");
    }

    #[test]
    fn asked_for_a_key_it_takes_any_once() {
        let mut s = opened();
        s.asking = true;
        assert!(!s.key(VK_F4, false, false, true), "still up from opening it");
        assert!(s.key(W, true, false, false) && s.key(W, true, false, false), "and its repeats");
        assert_eq!((s.answer.take(), s.asking), (Some(W), false));
        s.toggle = W;
        assert!(s.key(W, true, false, false) && s.pressed.is_empty(), "the press that sets it does not close the list");
        assert!(s.key(W, false, false, false) && s.key(W, true, false, false));
        assert_eq!(s.pressed, [Press::Close]);
        assert!(!s.key(VK_F4, true, false, false), "the old one is the game's again");
    }

    #[test]
    fn a_key_held_since_before_is_released_for_the_game() {
        let mut s = opened();
        assert!(s.key(VK_UP, true, false, true));
        assert!(!s.key(VK_UP, false, false, true));
    }
}
