//! The pop-up on screen, where the theme wants it. Steadyscope's own message is
//! at the top right.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, POINT};

use crate::card::{Card, Message};
use crate::icons::Icons;
use crate::layer::{Layer, game_area};
use crate::theme::Theme;

/// All in milliseconds since it appeared.
const FADED_IN: f32 = 200.0;
const RING_STARTS: f32 = 300.0;
const RING_ENDS: f32 = 1100.0;
const FADES_OUT: f32 = 5700.0;
const GONE: f32 = 6000.0;
/// Between two of them, and before another try if Windows refuses.
const PAUSE: Duration = Duration::from_millis(400);
/// From the edges of a game window 1080 pixels high.
const FROM_EDGE: f32 = 40.0;
/// Below Steadyscope's message.
const BELOW: f32 = 120.0;
/// From the bottom, for the Xbox.
const ABOVE: f32 = 68.0;

struct Shown {
    card: Card,
    from: f32,
    to: f32,
    place: POINT,
    since: Instant,
    /// The look on screen now; drawn again only when it changes.
    look: Option<(u8, f32)>,
}

/// Used by one thread, which calls [`Notice::tick`] all the time.
pub struct Notice {
    layer: Layer,
    queue: VecDeque<Message>,
    shown: Option<Shown>,
    not_before: Option<Instant>,
}

/// How visible the pop-up is and how full its bar, after `ms`.
fn look(ms: f32, from: f32, to: f32) -> (u8, f32) {
    let alpha = (ms / FADED_IN).min((GONE - ms) / (GONE - FADES_OUT)).clamp(0.0, 1.0);
    let left = 1.0 - ((ms - RING_STARTS) / (RING_ENDS - RING_STARTS)).clamp(0.0, 1.0);
    // Quick at first, then slower.
    ((alpha * 255.0) as u8, to + (from - to) * left.powi(3))
}

impl Notice {
    pub fn new(module: usize) -> Notice {
        Notice { layer: Layer::new(module), queue: VecDeque::new(), shown: None, not_before: None }
    }

    pub fn add(&mut self, message: Message) {
        self.queue.push_back(message);
    }

    /// Moves everything on. `game` is the game's window if the player is in
    /// it: messages wait for that.
    pub fn tick(&mut self, now: Instant, icons: &mut Icons, game: impl FnOnce() -> Option<HWND>) {
        if self.shown.as_ref().is_some_and(|s| ms(now, s.since) >= GONE) {
            self.shown = None;
            self.not_before = Some(now + PAUSE);
            self.layer.hide();
        }
        let free = self.shown.is_none() && self.not_before.is_none_or(|t| now >= t);
        if free
            && let Some(message) = self.queue.front()
            && let Some(game) = game()
        {
            self.not_before = Some(now + PAUSE);
            self.shown = prepare(message, game, now, icons);
            if self.paint(now) {
                self.queue.pop_front();
                self.layer.show();
            } else {
                self.shown = None;
            }
            return;
        }
        self.paint(now);
    }

    /// Hands Windows the picture, if it is another than the last. False if
    /// there is none or Windows refuses.
    fn paint(&mut self, now: Instant) -> bool {
        let Some(s) = &mut self.shown else { return false };
        let want = look(ms(now, s.since), s.from, s.to);
        if s.look == Some(want) {
            return true;
        }
        s.card.fill(want.1);
        let done = self.layer.put(s.card.canvas.finish(), s.card.canvas.size, s.place, want.0);
        if done {
            s.look = Some(want);
        }
        done
    }
}

fn ms(now: Instant, since: Instant) -> f32 {
    now.saturating_duration_since(since).as_secs_f32() * 1000.0
}

/// The picture and its place in the game's window.
fn prepare(message: &Message, game: HWND, now: Instant, icons: &mut Icons) -> Option<Shown> {
    let (corner, size) = game_area(game)?;
    let scale = (size.cy as f32 / 1080.0).clamp(0.7, 4.0);
    let card = Card::new(message, scale, size.cx * 2 / 3, icons)?;
    let (free, edge) = (size.cx - card.canvas.size.cx, (FROM_EDGE * scale) as i32);
    let [x, y] = match message.theme {
        Theme::PlayStation => [free - edge, (BELOW * scale) as i32],
        Theme::Xbox => [free / 2, size.cy - card.canvas.size.cy - (ABOVE * scale) as i32],
        Theme::Trophycase => [free / 2, edge],
    };
    let place = POINT { x: corner.x + x, y: corner.y + y };
    Some(Shown { card, from: message.from, to: message.to, place, since: now, look: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

    #[test]
    fn they_wait_for_the_game_and_come_one_by_one() {
        let icons = &mut Icons::new("no such folder".into());
        let mut notice = Notice::new(0);
        for to in [0.25, 0.5] {
            notice.add(Message { to, ..Default::default() });
        }
        // SAFETY: a plain call.
        let desktop = || Some(unsafe { GetDesktopWindow() });
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        notice.tick(at(0), icons, || None);
        assert!(notice.shown.is_none() && notice.queue.len() == 2, "the player is elsewhere");
        notice.tick(at(0), icons, desktop);
        assert!(notice.layer.visible() && notice.queue.len() == 1);
        assert_eq!(notice.shown.as_ref().unwrap().look, Some((0, 0.0)), "Windows took the picture");
        notice.tick(at(3000), icons, desktop);
        assert_eq!(notice.shown.as_ref().unwrap().look, Some((255, 0.25)));
        assert_eq!(notice.queue.len(), 1, "the second waits");
        notice.tick(at(6001), icons, desktop);
        assert!(!notice.layer.visible() && notice.queue.len() == 1);
        notice.tick(at(6500), icons, desktop);
        assert!(notice.layer.visible() && notice.queue.is_empty());
        notice.tick(at(13000), icons, desktop);
        assert!(!notice.layer.visible() && notice.shown.is_none());
    }

    #[test]
    fn it_fades_and_the_ring_only_grows() {
        let all: Vec<_> = (0..=60).map(|i| look(i as f32 * 100.0, 0.1, 0.2)).collect();
        assert_eq!((all[0], all[30], all[60]), ((0, 0.1), (255, 0.2), (0, 0.2)));
        assert!(all.windows(2).all(|w| w[0].1 <= w[1].1 + 1e-6));
    }
}
