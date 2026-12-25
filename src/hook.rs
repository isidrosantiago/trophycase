//! Our place in the game's table of achievement functions. The hook only
//! copies two numbers and goes on to the game's function.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

use crate::game::Game;

type Request = unsafe extern "system" fn(usize, u32, u32, u32, usize) -> usize;

/// More than this waiting for the mod's thread is dropped.
const MOST_WAITING: usize = 4096;

static NEXT: AtomicUsize = AtomicUsize::new(0);
static REPORTS: Mutex<Vec<Report>> = Mutex::new(Vec::new());

/// The game says how far an achievement is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub id: u32,
    pub percent: u32,
}

fn reports() -> MutexGuard<'static, Vec<Report>> {
    REPORTS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Everything since the last call.
pub fn take() -> Vec<Report> {
    std::mem::take(&mut *reports())
}

/// Puts the hook in. One aligned pointer is changed, so the game may be using
/// the table.
///
/// # Safety
/// `game` is from [`crate::game::check`].
pub unsafe fn install(game: &Game) -> Result<(), &'static str> {
    let slot = game.request;
    NEXT.store(slot.function, Ordering::Release);
    // SAFETY: a checked, aligned slot, made writable for the store.
    unsafe {
        let mut old = 0;
        if VirtualProtect(slot.at as _, 8, PAGE_READWRITE, &mut old) == 0 {
            return Err("the game's table cannot be changed");
        }
        let cell = &*(slot.at as *const AtomicUsize);
        let ours = request as *const () as usize;
        let done = cell.compare_exchange(slot.function, ours, Ordering::AcqRel, Ordering::Acquire);
        VirtualProtect(slot.at as _, 8, old, &mut old);
        done.map(|_| ()).map_err(|_| "something else changed the table at the same moment")
    }
}

/// The hook is still in its slot: other code may put its own there.
///
/// # Safety
/// As for [`install`].
pub unsafe fn in_place(game: &Game) -> bool {
    // SAFETY: a slot checked before.
    unsafe { (*(game.request.at as *const AtomicUsize)).load(Ordering::Acquire) == request as *const () as usize }
}

unsafe extern "system" fn request(this: usize, user: u32, id: u32, percent: u32, status: usize) -> usize {
    {
        let mut list = reports();
        if list.len() < MOST_WAITING {
            list.push(Report { id, percent });
        }
    }
    // SAFETY: the game's function, with what it was called with.
    unsafe { std::mem::transmute::<usize, Request>(NEXT.load(Ordering::Acquire))(this, user, id, percent, status) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Slot;

    unsafe extern "system" fn game_request(this: usize, user: u32, id: u32, percent: u32, status: usize) -> usize {
        assert_eq!((this, user, id, percent, status), (11, 1, 42, 100, 55));
        7
    }

    /// The whole way: the slot is swapped, the hook runs, the game's own
    /// function gets and returns the same as before.
    #[test]
    fn the_hook_notes_and_passes_on() {
        let table = Box::leak(Box::new([game_request as *const () as usize]));
        let at = table.as_ptr() as usize;
        let game = Game { request: Slot { at, function: table[0] }, input: 0 };
        unsafe {
            assert!(!in_place(&game));
            assert_eq!(install(&game), Ok(()));
            assert!(in_place(&game));
            assert!(install(&game).is_err(), "never twice");
            let held = (at as *const usize).read_volatile();
            assert_eq!(std::mem::transmute::<usize, Request>(held)(11, 1, 42, 100, 55), 7);
        }
        assert_eq!(take(), [Report { id: 42, percent: 100 }]);
        assert!(take().is_empty());
    }
}
