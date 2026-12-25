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

use achievements::TOTAL;
use card::Message;
use theme::{Grade, Theme};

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
