//! Finding the game in the process and checking that its code is the code
//! this mod was written for (1.0.2.1). From Steadyscope, with new addresses.

use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, VirtualQuery};
use windows_sys::Win32::System::ProcessStatus::{EnumProcessModules, GetModuleInformation, MODULEINFO};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// Asks for an achievement update: `f(this, user, id, percent, status)`.
/// The game calls it for progress and unlocks alike.
const REQUEST: usize = 0x03db_9940;
const REQUEST_SLOT: usize = 0x0654_d860;
/// All of it: `mov rcx,[rsp+0x28]; jmp 0x3db9950`.
const REQUEST_CODE: [u8; 10] = [0x48, 0x8b, 0x4c, 0x24, 0x28, 0xe9, 6, 0, 0, 0];

/// Where VODKA puts its `GameInputCreate`, the only import from GameInput.dll.
const INPUT_IMPORT: usize = 0x0679_3f10;

/// A pointer in one of the game's function tables, and what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub at: usize,
    pub function: usize,
}

/// Addresses in the running game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Game {
    pub request: Slot,
    /// Holds the address of `GameInputCreate`.
    pub input: usize,
}

/// `len` bytes at `at` can be read.
pub(crate) fn readable(at: usize, len: usize) -> bool {
    region(at).is_some_and(|info| at + len <= info.BaseAddress as usize + info.RegionSize)
}

/// There is code at `at`.
pub(crate) fn executable(at: usize) -> bool {
    // 0xf0: every kind of memory that code can run from.
    region(at).is_some_and(|info| info.Protect & 0xf0 != 0)
}

/// The memory at `at`, if it can be used.
fn region(at: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    if at < 0x1_0000 || at >> 47 != 0 {
        return None;
    }
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a query of our own address space.
    let n = unsafe { VirtualQuery(at as *const _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
    // 0x101: no access, guard page.
    (n != 0 && info.State == MEM_COMMIT && info.Protect & 0x101 == 0).then_some(info)
}

fn is(at: usize, code: &[u8]) -> bool {
    // SAFETY: readable was checked.
    readable(at, code.len()) && unsafe { std::slice::from_raw_parts(at as *const u8, code.len()) } == code
}

/// Each loaded module large enough to be the game.
pub fn modules() -> Vec<usize> {
    let mut list = vec![std::ptr::null_mut(); 1024];
    let mut needed = 0u32;
    // SAFETY: our own process and buffer.
    if unsafe { EnumProcessModules(GetCurrentProcess(), list.as_mut_ptr(), (list.len() * 8) as u32, &mut needed) } == 0 {
        return Vec::new();
    }
    list.truncate(needed as usize / 8);
    list.retain(|&m| {
        let mut info: MODULEINFO = unsafe { std::mem::zeroed() };
        // SAFETY: a module of our process.
        let known = unsafe { GetModuleInformation(GetCurrentProcess(), m, &mut info, size_of::<MODULEINFO>() as u32) };
        known != 0 && info.SizeOfImage >= 0x0a00_0000
    });
    list.into_iter().map(|m| m as usize).collect()
}

/// The game at `base`, if the code is the code expected and the slot still
/// holds the game's own function.
pub fn check(base: usize) -> Option<Game> {
    let request = Slot { at: base + REQUEST_SLOT, function: base + REQUEST };
    let same = is(request.function, &REQUEST_CODE) && is(request.at, &request.function.to_le_bytes());
    same.then_some(Game { request, input: base + INPUT_IMPORT })
}
