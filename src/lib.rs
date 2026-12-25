//! Trophycase: an achievement tracker for GTA VI on VODKA.
//!
//! It listens to what the game reports to Xbox, keeps the progress in a file
//! of its own, shows a pop-up for each unlock, and has a list of them all. The
//! game's calls go through unchanged.

mod achievements;
mod canvas;
mod card;
pub mod game;
pub mod hook;
mod icons;
mod keys;
mod layer;
mod list;
mod log;
mod logos;
mod notice;
mod pad;
mod progress;
mod runs;
mod settings;
mod theme;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND};
use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetForegroundWindow, GetWindowThreadProcessId, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx,
    PM_REMOVE, PeekMessageW, QS_ALLINPUT,
};

use achievements::TOTAL;
use card::Message;
use progress::Change;
use runs::News;
use theme::{Grade, Theme};

/// # Safety
/// Called by Windows.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut std::ffi::c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        // SAFETY: our own module.
        unsafe { DisableThreadLibraryCalls(module) };
        let module = module as usize;
        std::thread::spawn(move || run(module));
    }
    1
}

fn dll_dir(module: usize) -> Option<PathBuf> {
    let mut buf = vec![0u16; 32_768];
    // SAFETY: our module and buffer.
    let n = unsafe { GetModuleFileNameW(module as _, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    Path::new(&String::from_utf16_lossy(&buf[..n])).parent().map(Path::to_path_buf)
}

/// The mod's own thread: installs the hook, then keeps the progress and shows
/// the pop-ups.
fn run(module: usize) {
    let Some(dir) = dll_dir(module).map(|d| d.join("trophycase")) else { return };
    let _ = std::fs::create_dir_all(&dir);
    let mut log = log::Log::open(&dir.join("trophycase.log"));
    log.line(concat!("---- trophycase ", env!("CARGO_PKG_VERSION"), ": waiting for the game"));
    let (mut progress, warning) = progress::Progress::load(&dir.join("progress.txt"));
    if let Some(warning) = warning {
        log.line(&format!("warning: {warning}"));
    }

    let mut settings = settings::Settings::load(&dir.join("trophycase.ini"));

    let game = wait_for_game(&mut log);
    // SAFETY: checked just now.
    if let Err(why) = unsafe { hook::install(&game) } {
        log.line(&format!("off: {why}"));
        return;
    }
    log.line(&format!("on: {} achievements unlocked so far", progress.unlocked()));

    let pictures = dir.join("icons");
    let _ = std::fs::create_dir_all(&pictures);
    let mut icons = icons::Icons::new(pictures);
    let mut runs = runs::Runs::default();
    let mut notice = notice::Notice::new(module);
    let mut list = list::List::new(module, settings.list_key);
    let mut pad = pad::Pad::new(settings.list_buttons);
    let mut pad_wanted = true;
    let mut was_down = false;
    let mut in_place = true;
    let mut unsaved = false;
    let mut said_unsaved = false;
    let mut checked = Instant::now();
    loop {
        wait(Duration::from_millis(20));
        let mut news = false;
        for hook::Report { id, percent } in hook::take() {
            runs.report(Instant::now());
            let change = progress.report(id, percent, &log::now());
            let what = match change {
                Change::Nothing => "",
                Change::Progress => "  (new)",
                Change::Unlocked => "  (new: UNLOCKED)",
            };
            let sure = if achievements::is_proven(id) { "" } else { "  (name not confirmed)" };
            let line = format!("id {}  {percent}%  {}{what}{sure}", id as i32, achievements::name(id));
            log.line(&line);
            if !sure.is_empty() && change != Change::Nothing {
                // A file of its own: the log is replaced in time, and these must not get lost.
                log::Log::open(&dir.join("to-confirm.log")).line(&line);
            }
            news |= change != Change::Nothing;
            if change == Change::Unlocked {
                runs.unlocked(id);
            }
        }
        unsaved |= news;
        // A run has the last of all in it, so that is all of them.
        let mut whole = false;
        match runs.tick(Instant::now()) {
            Some(News::Unlocked(ids)) => {
                whole = progress.whole() && ids.iter().any(|&id| id as usize <= TOTAL);
                // Several at once count up to the number there are now.
                let before = progress.unlocked().saturating_sub(ids.len());
                for (i, id) in ids.into_iter().enumerate() {
                    notice.add(unlocked(id, before + i + 1, settings.theme));
                }
            }
            Some(News::Before) => {
                whole = progress.whole();
                notice.add(loaded(progress.unlocked(), settings.theme));
            }
            None => {}
        }
        if whole {
            log.line("all achievements of the original game are unlocked");
            finished(settings.theme).into_iter().for_each(|message| notice.add(message));
        }
        notice.tick(Instant::now(), &mut icons, in_front);
        let down = settings.list_key.is_some_and(keys::is_down_alone);
        let buttons = pad.poll(list.is_open());
        let wanted = down && !was_down || buttons.open;
        let opened_by = buttons.open.then_some(pad.kind);
        if wanted && !list.is_open() && in_front().is_some() && !list.open(&progress, &mut icons, settings.theme, opened_by) {
            log.line("warning: the list cannot open: Windows does not give it the keys");
        }
        was_down = down;
        list.press(buttons.pressed, pad.kind);
        if news {
            list.refresh(&progress);
        }
        if list.tick(&mut icons, &mut settings, in_front)
            && let Err(why) = settings.save()
        {
            log.line(&format!("warning: the settings cannot be saved: {why}"));
        }

        if checked.elapsed() < Duration::from_secs(1) {
            continue;
        }
        checked = Instant::now();
        // With its window in front, the game has its input.
        if pad_wanted && in_front().is_some() {
            // SAFETY: the same game, running.
            match unsafe { pad.install(&game) } {
                Ok(false) => {}
                Ok(true) => {
                    pad_wanted = false;
                    log.line("controller: on");
                }
                Err(why) => {
                    pad_wanted = false;
                    log.line(&format!("warning: the list does not work with a controller: {why}"));
                }
            }
        }
        if unsaved {
            match progress.save() {
                Ok(()) => (unsaved, said_unsaved) = (false, false),
                Err(why) if !said_unsaved => {
                    said_unsaved = true;
                    log.line(&format!("warning: the progress cannot be saved, trying again: {why}"));
                }
                Err(_) => {}
            }
        }
        // SAFETY: the same game; it stays loaded.
        if in_place && !unsafe { hook::in_place(&game) } {
            in_place = false;
            log.line("warning: something replaced the hook; unlocks may be missed from here");
        }
    }
}

/// The pop-up for an unlock that makes it `count` in all.
fn unlocked(id: u32, count: usize, theme: Theme) -> Message {
    let (name, score) = (achievements::name(id), achievements::gamerscore(id));
    let (from, to) = (part(count.saturating_sub(1)), part(count));
    if theme == Theme::Xbox {
        // In the words of the console.
        let line = score.map_or(name.clone(), |g| format!("{g} - {name}"));
        let title = "Achievement unlocked".into();
        return Message { id: Some(id), theme, grade: None, score: score.is_some(), whole: false, title, line, from, to };
    }
    let grade = score.filter(|_| theme.has_grades()).map(Grade::of);
    let all = format!("{count} of {} {}", theme.total(), theme.done());
    let points = score.map_or(String::new(), |g| format!("{g}G"));
    let line = match grade {
        Some(grade) => format!("{} trophy, {all}", grade.name()),
        None if points.is_empty() => all,
        None => format!("{points}, {all}"),
    };
    Message {
        id: Some(id),
        theme,
        grade,
        score: false,
        whole: false,
        title: name,
        line,
        from,
        to,
    }
}

/// The one for all that were unlocked before the mod knew of them.
fn loaded(count: usize, theme: Theme) -> Message {
    Message {
        id: None,
        theme,
        grade: None,
        score: false,
        whole: false,
        title: "Progress loaded".into(),
        line: format!("{count} of {} {}", theme.total(), theme.done()),
        from: 0.0,
        to: part(count),
    }
}

/// The one for having them all, if the theme's console has that.
fn finished(theme: Theme) -> Option<Message> {
    let (name, _) = theme.whole()?;
    let (title, line) = if theme == Theme::Xbox {
        // In the words of the console.
        ("Mythic achievement unlocked".into(), format!("Unlocked all {TOTAL} achievements in the original game"))
    } else {
        (name.into(), format!("Platinum trophy, {0} of {0} {1}", theme.total(), theme.done()))
    };
    let grade = theme.has_grades().then_some(Grade::Platinum);
    Some(Message { id: None, theme, grade, score: false, whole: true, title, line, from: 1.0, to: 1.0 })
}

fn part(count: usize) -> f32 {
    count as f32 / TOTAL as f32
}

/// Sleeps, but answers Windows at once: while the list is open it asks this
/// thread about every key, and typing waits for the answer.
fn wait(time: Duration) {
    let end = Instant::now() + time;
    loop {
        let left = end.saturating_duration_since(Instant::now()).as_millis() as u32;
        // SAFETY: plain calls with our own buffer.
        unsafe {
            MsgWaitForMultipleObjectsEx(0, std::ptr::null(), left, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
        }
        if left == 0 {
            return;
        }
    }
}

/// The game's window, if the player is in it and not in another one.
fn in_front() -> Option<HWND> {
    let mut pid = 0;
    // SAFETY: plain calls; no window leaves 0.
    unsafe {
        let window = GetForegroundWindow();
        GetWindowThreadProcessId(window, &mut pid);
        (pid == GetCurrentProcessId()).then_some(window)
    }
}

/// Looks often at first: the mod is loaded before the game, and the hook
/// should be in before the game's code runs.
fn wait_for_game(log: &mut log::Log) -> game::Game {
    let start = Instant::now();
    let mut said = false;
    let mut before = None;
    loop {
        let modules = game::modules();
        let found = modules.iter().find_map(|&m| game::check(m));
        // Seen twice, so Windows is not still loading it.
        if let Some(game) = found
            && before == found
        {
            return game;
        }
        before = found;
        if !said && start.elapsed() > Duration::from_secs(60) {
            said = true;
            log.line(if modules.is_empty() {
                "off for now: the game is not loaded yet"
            } else {
                "off: this is not the game code expected; the mod works with version 1.0.2.1 only"
            });
        }
        std::thread::sleep(Duration::from_millis(if said { 1000 } else { 5 }));
    }
}
