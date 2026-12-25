//! Checks the addresses against the real game image VODKA prepared, if this
//! PC has it: `cargo test -- --ignored`. Nothing of the game is run, and only
//! this process's copy is changed.

use trophycase::{game, hook};
use windows_sys::Win32::System::LibraryLoader::{DONT_RESOLVE_DLL_REFERENCES, LoadLibraryExW};

#[test]
#[ignore = "needs the game image in VODKA's cache"]
fn the_hook_fits_the_real_game() {
    let path = std::env::var("APPDATA").unwrap() + r"\app.skuza.vodka\cache\images\larp-image-b99f876b74d4a77f.dll";
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let base = unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), DONT_RESOLVE_DLL_REFERENCES) } as usize;
    assert_ne!(base, 0, "{}", std::io::Error::last_os_error());
    assert!(game::modules().contains(&base));
    let game = game::check(base).expect("not the code expected");
    // Not filled in by VODKA here: import number 1, with no name.
    assert_eq!(unsafe { *(game.input as *const usize) }, 1 << 63 | 1);
    assert_eq!(unsafe { hook::install(&game) }, Ok(()));
    assert!(unsafe { hook::in_place(&game) });
    assert_eq!(game::check(base), None, "a second copy of the mod stays off");
}
