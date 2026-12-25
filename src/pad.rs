//! The controller.
//!
//! VODKA joins all controllers it knows (Xbox, PlayStation, through SDL) into
//! the one gamepad the game asks about, so one place in its table of
//! functions is enough to read them all and to keep the list's buttons from
//! the game. The sticks, triggers and other buttons always go on to the game.
//!
//! VODKA also presses that gamepad for the keyboard and mouse. Such presses
//! are not the list's: they are known by a key being down at the time.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::Input::XboxController::{XINPUT_STATE, XInputGetState};
use windows_sys::Win32::UI::Input::{GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICELIST, RIDI_DEVICENAME};

use crate::game::{Game, executable, readable};
use crate::keys::Press;

/// GameInput's bits.
pub const VIEW: u32 = 0x2;
const A: u32 = 0x4;
const B: u32 = 0x8;
pub const Y: u32 = 0x20;
const UP: u32 = 0x40;
const DOWN: u32 = 0x80;
const LEFT: u32 = 0x100;
const RIGHT: u32 = 0x200;
const LB: u32 = 0x400;
const RB: u32 = 0x800;

const NAMES: [(&str, u32); 14] = [
    ("Menu", 0x1),
    ("View", VIEW),
    ("A", A),
    ("B", B),
    ("X", 0x10),
    ("Y", Y),
    ("Up", UP),
    ("Down", DOWN),
    ("Left", LEFT),
    ("Right", RIGHT),
    ("LB", LB),
    ("RB", RB),
    ("LS", 0x1000),
    ("RS", 0x2000),
];

const MEANINGS: [(u32, Press); 8] = [
    (UP, Press::Up),
    (DOWN, Press::Down),
    (LEFT, Press::Left),
    (RIGHT, Press::Right),
    (LB, Press::Left),
    (RB, Press::Right),
    (A, Press::Enter),
    (B, Press::Close),
];
/// All of [`MEANINGS`].
const LIST: u32 = UP | DOWN | LEFT | RIGHT | LB | RB | A | B;

/// Holding up or down goes on after the first time, then this often.
const FIRST: Duration = Duration::from_millis(400);
const NEXT_ONES: Duration = Duration::from_millis(80);

/// Buttons held together, as `View+Y`. One alone would be lost to the game.
pub fn chord_from_name(name: &str) -> Option<u32> {
    let mut all = 0;
    for part in name.split('+') {
        all |= NAMES.iter().find(|(n, _)| n.eq_ignore_ascii_case(part.trim()))?.1;
    }
    (all.count_ones() >= 2).then_some(all)
}

/// Whose names and signs the buttons have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Xbox,
    PlayStation,
}

/// The kind of the controller with a button down now.
fn kind() -> Kind {
    kind_of(&devices(), xinput_pressed)
}

/// From the names Windows has for the devices. If there are both kinds, it is
/// an Xbox one if XInput has a button down: `xinput` is asked only then. A
/// PlayStation one that a tool turns into an Xbox one counts as that, as it
/// does for VODKA.
fn kind_of(devices: &[String], xinput: impl FnOnce() -> bool) -> Kind {
    // Sony, then the DualShock 4 (two, and its adapter) and the DualSense (two).
    let sony = |name: &String| {
        (name.contains("VID_054C") || name.contains("VID&0002054C"))
            && ["05C4", "09CC", "0BA0", "0CE6", "0DF2"].iter().any(|id| name.contains(&format!("PID_{id}")) || name.contains(&format!("PID&{id}")))
    };
    // Windows marks those that XInput has.
    let xbox = devices.iter().any(|name| name.contains("IG_"));
    if devices.iter().any(sony) && !(xbox && xinput()) { Kind::PlayStation } else { Kind::Xbox }
}

/// The names of all input devices, in capitals.
fn devices() -> Vec<String> {
    let each = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 0;
    // SAFETY: with no list, only the number is asked.
    unsafe { GetRawInputDeviceList(std::ptr::null_mut(), &mut count, each) };
    // Some more, in case one comes in between.
    count += 8;
    // SAFETY: plain data, and room for `count`.
    let mut list: Vec<RAWINPUTDEVICELIST> = vec![unsafe { std::mem::zeroed() }; count as usize];
    let got = unsafe { GetRawInputDeviceList(list.as_mut_ptr(), &mut count, each) };
    if got == u32::MAX {
        return Vec::new();
    }
    list.truncate(got as usize);
    list.iter()
        .filter_map(|device| {
            let mut name = [0u16; 512];
            let mut size = name.len() as u32;
            // SAFETY: room for `size` letters.
            let n = unsafe { GetRawInputDeviceInfoW(device.hDevice, RIDI_DEVICENAME, name.as_mut_ptr().cast(), &mut size) };
            (n != u32::MAX).then(|| String::from_utf16_lossy(&name[..(n as usize).min(512)]).to_ascii_uppercase())
        })
        .collect()
}

fn xinput_pressed() -> bool {
    (0..4).any(|slot| {
        // SAFETY: plain data, filled in by Windows.
        unsafe {
            let mut state: XINPUT_STATE = std::mem::zeroed();
            XInputGetState(slot, &mut state) == 0 && state.Gamepad.wButtons != 0
        }
    })
}

/// What the game gets: the buttons, then the triggers and sticks.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Reading {
    buttons: u32,
    others: [f32; 6],
}

type Create = unsafe extern "system" fn(*mut usize) -> i32;
type Current = unsafe extern "system" fn(usize, u32, usize, *mut usize) -> i32;
type Release = unsafe extern "system" fn(usize) -> u32;
type GetState = unsafe extern "system" fn(usize, *mut Reading) -> u8;

const GAMEPAD: u32 = 0x4_0000;
/// Places in GameInput's tables.
const CURRENT_READING: usize = 4;
const RELEASE: usize = 2;
const GAMEPAD_STATE: usize = 22;

static NEXT: AtomicUsize = AtomicUsize::new(0);
/// Buttons the game does not get now.
static TAKEN: AtomicU32 = AtomicU32::new(0);
/// Nor these, while all of them are down.
static CHORD: AtomicU32 = AtomicU32::new(0);
static INSTALLED: AtomicBool = AtomicBool::new(false);

/// What is left of `buttons` for the game. `typed` is asked only if needed.
fn for_the_game(buttons: u32, taken: u32, chord: u32, typed: impl FnOnce() -> bool) -> u32 {
    let chord = if chord != 0 && buttons & chord == chord { chord } else { 0 };
    let ours = buttons & (taken | chord);
    if ours == 0 || typed() { buttons } else { buttons & !ours }
}

unsafe extern "system" fn gamepad_state(this: usize, out: *mut Reading) -> u8 {
    // SAFETY: VODKA's function, with what it was called with; it filled in
    // `out` if it says so.
    unsafe {
        let done = std::mem::transmute::<usize, GetState>(NEXT.load(Ordering::Acquire))(this, out);
        if done != 0 && !out.is_null() {
            let (taken, chord) = (TAKEN.load(Ordering::Relaxed), CHORD.load(Ordering::Relaxed));
            (*out).buttons = for_the_game((*out).buttons, taken, chord, any_key);
        }
        done
    }
}

/// A key or mouse button is down. 0xC3 to 0xDA are a gamepad's own.
fn any_key() -> bool {
    // SAFETY: a plain call.
    (1..=0xFE).filter(|key| !(0xC3..=0xDA).contains(key)).any(|key| unsafe { GetAsyncKeyState(key) < 0 })
}

/// Entry `i` of the table of functions of `object`: where it is, and the
/// function.
fn entry(object: usize, i: usize) -> Option<(usize, usize)> {
    if !readable(object, 8) {
        return None;
    }
    // SAFETY: readable was checked, here and below.
    let at = unsafe { *(object as *const usize) }.checked_add(i * 8)?;
    if at % 8 != 0 || !readable(at, 8) {
        return None;
    }
    let function = unsafe { *(at as *const usize) };
    executable(function).then_some((at, function))
}

/// What is pressed, and what the list makes of it.
#[derive(Default)]
struct State {
    chord: u32,
    before: u32,
    /// Seen while the list had them: not for the game until let go.
    taken: u32,
    /// Up or Down, held, and when it goes on.
    moving: Option<(u32, Instant)>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct News {
    /// The buttons that open the list were pressed while it was closed.
    pub open: bool,
    /// For the open list.
    pub pressed: Vec<Press>,
}

impl State {
    fn poll(&mut self, buttons: u32, open: bool, typed: impl FnOnce() -> bool, now: Instant) -> News {
        let mut news = News::default();
        let new = buttons & !self.before;
        self.before = buttons;
        self.taken &= buttons;
        if !open || self.moving.is_some_and(|(bit, _)| buttons & bit == 0) {
            self.moving = None;
        }
        let chord = self.chord != 0 && buttons & self.chord == self.chord;
        if !(chord || open && buttons & LIST != 0) || typed() {
            return news;
        }
        if chord {
            self.taken |= self.chord;
        }
        if open {
            self.taken |= buttons & LIST;
        }
        if chord && new & self.chord != 0 {
            self.moving = None;
            if open { news.pressed.push(Press::Close) } else { news.open = true }
            return news;
        }
        if !open {
            return news;
        }
        for (bit, press) in MEANINGS {
            if new & bit != 0 {
                news.pressed.push(press);
                if bit & (UP | DOWN) != 0 {
                    self.moving = Some((bit, now + FIRST));
                }
            }
        }
        if let Some((bit, when)) = &mut self.moving
            && now >= *when
        {
            news.pressed.push(if *bit == UP { Press::Up } else { Press::Down });
            *when = now + NEXT_ONES;
        }
        news
    }
}

/// Used by one thread, which calls [`Pad::poll`] all the time.
pub struct Pad {
    /// VODKA's input object, and its function for the newest reading.
    input: Option<(usize, usize)>,
    state: State,
    /// The one the list was last used with.
    pub kind: Kind,
}

impl Pad {
    /// `chord`: the buttons that open and close the list.
    pub fn new(chord: Option<u32>) -> Pad {
        Pad { input: None, state: State { chord: chord.unwrap_or(0), ..State::default() }, kind: Kind::Xbox }
    }

    /// Finds VODKA's gamepad and gets in front of it. False: there is no
    /// reading yet, so try again later.
    ///
    /// # Safety
    /// `game` is from [`crate::game::check`], and is running.
    pub unsafe fn install(&mut self, game: &Game) -> Result<bool, &'static str> {
        if !readable(game.input, 8) {
            return Err("the game's input is not there");
        }
        // SAFETY: readable was checked; VODKA put its function there.
        let create = unsafe { *(game.input as *const usize) };
        if !executable(create) {
            return Err("VODKA's input is not there");
        }
        let mut object = 0;
        // SAFETY: GameInputCreate. VODKA gives all who ask the same object.
        if unsafe { std::mem::transmute::<usize, Create>(create)(&mut object) } < 0 || object == 0 {
            return Err("VODKA gives no input");
        }
        let (_, current) = entry(object, CURRENT_READING).ok_or("VODKA's input is not as expected")?;
        // SAFETY: just checked.
        let Some(reading) = (unsafe { newest(object, current) }) else { return Ok(false) };
        let slot = entry(reading, GAMEPAD_STATE);
        // SAFETY: a reading we hold.
        unsafe { release(reading) };
        let (at, function) = slot.ok_or("VODKA's gamepad is not as expected")?;
        // SAFETY: an aligned slot with the function just read.
        unsafe { swap(at, function)? };
        CHORD.store(self.state.chord, Ordering::Relaxed);
        self.input = Some((object, current));
        Ok(true)
    }

    /// What was pressed since the last call. `open`: the list is.
    pub fn poll(&mut self, open: bool) -> News {
        let Some((object, current)) = self.input else { return News::default() };
        let mut now = Reading::default();
        // SAFETY: checked by `install`; VODKA's objects stay. Asks VODKA
        // itself, as the game does not get all buttons.
        unsafe {
            if let Some(reading) = newest(object, current) {
                std::mem::transmute::<usize, GetState>(NEXT.load(Ordering::Acquire))(reading, &mut now);
                release(reading);
            }
        }
        let same = self.state.before == now.buttons;
        let news = self.state.poll(now.buttons, open, any_key, Instant::now());
        if !same && news != News::default() {
            self.kind = kind();
        }
        TAKEN.store(self.state.taken | if open { LIST } else { 0 }, Ordering::Relaxed);
        news
    }
}

/// The newest reading of the gamepad, to be let go with [`release`].
///
/// # Safety
/// `current` is the function of `object`.
unsafe fn newest(object: usize, current: usize) -> Option<usize> {
    let mut reading = 0;
    // SAFETY: as documented for GameInput; no device means any.
    let result = unsafe { std::mem::transmute::<usize, Current>(current)(object, GAMEPAD, 0, &mut reading) };
    (result >= 0 && reading != 0).then_some(reading)
}

/// # Safety
/// `reading` is from [`newest`], and not used after.
unsafe fn release(reading: usize) {
    // SAFETY: every COM object has it.
    unsafe {
        let table = *(reading as *const *const usize);
        std::mem::transmute::<usize, Release>(*table.add(RELEASE))(reading);
    }
}

/// # Safety
/// `at` is an aligned slot that holds `function`, a [`GetState`].
unsafe fn swap(at: usize, function: usize) -> Result<(), &'static str> {
    if INSTALLED.swap(true, Ordering::AcqRel) {
        return Err("it is in place already");
    }
    NEXT.store(function, Ordering::Release);
    // SAFETY: from the caller; made writable for the store.
    let done = unsafe {
        let mut old = 0;
        if VirtualProtect(at as _, 8, PAGE_READWRITE, &mut old) == 0 {
            Err("VODKA's table cannot be changed")
        } else {
            let cell = &*(at as *const AtomicUsize);
            let ours = gamepad_state as *const () as usize;
            let done = cell.compare_exchange(function, ours, Ordering::AcqRel, Ordering::Acquire);
            VirtualProtect(at as _, 8, old, &mut old);
            done.map(|_| ()).map_err(|_| "something else changed VODKA's table at the same moment")
        }
    };
    if done.is_err() {
        INSTALLED.store(false, Ordering::Release);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Slot;

    const X: u32 = 0x10;

    fn state() -> State {
        State { chord: VIEW | Y, ..State::default() }
    }

    fn list(pressed: &[Press]) -> News {
        News { open: false, pressed: pressed.to_vec() }
    }

    #[test]
    fn names_of_buttons() {
        assert_eq!(chord_from_name("view + y"), Some(VIEW | Y));
        assert_eq!(chord_from_name("LB+RB+Down"), Some(LB | RB | DOWN));
        for odd in ["", "Y", "Y+Y", "View+", "View+Z"] {
            assert_eq!(chord_from_name(odd), None, "{odd}");
        }
        assert_eq!(MEANINGS.iter().fold(0, |all, (bit, _)| all | bit), LIST);
    }

    #[test]
    fn the_chord_opens_and_closes_once_each() {
        let (mut s, now) = (state(), Instant::now());
        assert_eq!(s.poll(VIEW, false, || false, now), News::default());
        assert_eq!(s.poll(VIEW | Y, false, || false, now), News { open: true, pressed: vec![] });
        assert_eq!(s.poll(VIEW | Y, true, || false, now), News::default(), "still held");
        assert_eq!(s.poll(Y, true, || false, now), News::default());
        assert_eq!(s.taken, Y, "until it is let go");
        s.poll(0, true, || false, now);
        assert_eq!(s.taken, 0);
        assert_eq!(s.poll(VIEW | Y, true, || false, now), list(&[Press::Close]));
    }

    #[test]
    fn the_button_that_closes_it_does_not_reach_the_game() {
        let (mut s, now) = (state(), Instant::now());
        assert_eq!(s.poll(B, true, || false, now), list(&[Press::Close]));
        s.poll(B, false, || false, now);
        assert_eq!(s.taken, B);
        s.poll(0, false, || false, now);
        s.poll(B, false, || false, now);
        assert_eq!(s.taken, 0, "the next one is the game's");
    }

    #[test]
    fn holding_down_goes_on() {
        let (mut s, start) = (state(), Instant::now());
        let mut at = |buttons, ms| s.poll(buttons, true, || false, start + Duration::from_millis(ms)).pressed.len();
        assert_eq!([at(DOWN, 0), at(DOWN, 390), at(DOWN, 400), at(DOWN, 420), at(DOWN, 480)], [1, 0, 1, 0, 1]);
        assert_eq!([at(0, 500), at(RIGHT, 520), at(RIGHT, 2000)], [0, 1, 0], "only moving does");
    }

    #[test]
    fn what_was_held_before_it_opened_is_not_for_the_list() {
        let (mut s, now) = (state(), Instant::now());
        s.poll(A, false, || false, now);
        assert_eq!(s.poll(A | X, true, || false, now), News::default());
        assert_eq!(s.taken, A);
    }

    #[test]
    fn the_keyboards_presses_are_the_games() {
        let (mut s, now) = (state(), Instant::now());
        assert_eq!(s.poll(VIEW | Y, false, || true, now), News::default());
        assert_eq!(s.poll(A, true, || true, now), News::default());
        assert_eq!(s.taken, 0);
        assert_eq!(for_the_game(A, LIST, VIEW | Y, || true), A);
    }

    #[test]
    fn the_game_gets_the_rest() {
        let left = |buttons, taken| for_the_game(buttons, taken, VIEW | Y, || false);
        assert_eq!(left(A | X | VIEW, LIST), X | VIEW);
        assert_eq!((left(A | Y, 0), left(VIEW | Y | X, 0)), (A | Y, X));
        assert_eq!(for_the_game(A, 0, 0, || panic!("not needed")), A);
    }

    #[test]
    fn the_kind_comes_from_the_devices() {
        let kind = |names: &[&str], pressed| kind_of(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), || pressed);
        let xbox = r"\\?\HID#VID_045E&PID_028E&IG_00#8&1&0&0000#{4D1E55B2}";
        let usb = r"\\?\HID#VID_054C&PID_0CE6&MI_03#8&1&0&0000#{4D1E55B2}";
        let bluetooth = r"\\?\HID#{00001124-0000-1000-8000-00805F9B34FB}_VID&0002054C_PID&09CC#8&1&0&0000#{4D1E55B2}";
        let camera = r"\\?\HID#VID_054C&PID_0155#8&1&0&0000#{4D1E55B2}";
        assert_eq!([kind(&[], false), kind(&[xbox], false), kind(&[camera], false)], [Kind::Xbox; 3]);
        assert_eq!([kind(&[usb], true), kind(&[camera, bluetooth], true)], [Kind::PlayStation; 2]);
        assert_eq!([kind(&[xbox, usb], true), kind(&[xbox, usb], false)], [Kind::Xbox, Kind::PlayStation]);
        assert!(devices().iter().all(|name| !name.is_empty()));
    }

    // A stand-in for VODKA's input: one object that is also its own reading.
    static BUTTONS: AtomicU32 = AtomicU32::new(0);
    static REFS: AtomicUsize = AtomicUsize::new(0);
    static OBJECT: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "system" fn create(out: *mut usize) -> i32 {
        unsafe { *out = OBJECT.load(Ordering::Relaxed) };
        0
    }

    unsafe extern "system" fn current(this: usize, kind: u32, device: usize, out: *mut usize) -> i32 {
        assert_eq!((this, kind, device), (OBJECT.load(Ordering::Relaxed), GAMEPAD, 0));
        REFS.fetch_add(1, Ordering::Relaxed);
        unsafe { *out = this };
        0
    }

    unsafe extern "system" fn let_go(_: usize) -> u32 {
        REFS.fetch_sub(1, Ordering::Relaxed) as u32 - 1
    }

    unsafe extern "system" fn get(_: usize, out: *mut Reading) -> u8 {
        unsafe { *out = Reading { buttons: BUTTONS.load(Ordering::Relaxed), others: [0.5; 6] } };
        1
    }

    /// The whole way: found from the game's import, the slot swapped, the
    /// game gets what the list leaves.
    #[test]
    fn the_hook_reads_and_hides() {
        let table: &mut [usize; 25] = Box::leak(Box::new([get as *const () as usize; 25]));
        table[RELEASE] = let_go as *const () as usize;
        table[CURRENT_READING] = current as *const () as usize;
        let table = table.as_ptr() as usize;
        let object = Box::leak(Box::new(table)) as *const usize as usize;
        OBJECT.store(object, Ordering::Relaxed);
        let import = Box::leak(Box::new(create as *const () as usize)) as *const usize as usize;
        let game = Game { request: Slot { at: 0, function: 0 }, input: import };

        let mut pad = Pad::new(Some(VIEW | Y));
        assert_eq!(pad.poll(true), News::default(), "not in place yet");
        assert_eq!(unsafe { pad.install(&game) }, Ok(true));
        let game_sees = || unsafe {
            let slot = ((table + GAMEPAD_STATE * 8) as *const usize).read_volatile();
            assert_eq!(slot, gamepad_state as *const () as usize);
            let mut got = Reading::default();
            assert_eq!(std::mem::transmute::<usize, GetState>(slot)(object, &mut got), 1);
            assert_eq!(got.others, [0.5; 6]);
            got.buttons
        };
        BUTTONS.store(B | X, Ordering::Relaxed);
        assert_eq!(game_sees(), B | X);
        // Someone types while this runs: then all is the game's.
        if any_key() {
            eprintln!("skipped: a key is down");
            return;
        }
        pad.poll(false);
        BUTTONS.store(X, Ordering::Relaxed);
        pad.poll(true);
        BUTTONS.store(B | X, Ordering::Relaxed);
        assert_eq!(game_sees(), X, "also before the mod's thread looks");
        assert_eq!(pad.poll(true), list(&[Press::Close]));
        pad.poll(false);
        assert_eq!(game_sees(), X, "still held");
        BUTTONS.store(0, Ordering::Relaxed);
        pad.poll(false);
        BUTTONS.store(B, Ordering::Relaxed);
        pad.poll(false);
        assert_eq!(game_sees(), B);
        assert_eq!(REFS.load(Ordering::Relaxed), 0, "every reading was let go");
    }
}
