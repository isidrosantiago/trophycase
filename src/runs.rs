//! Which unlocks get a pop-up.
//!
//! At every start the game goes through all achievements with any progress,
//! about one a second. Those are old news. A few reports on their own are
//! something the player just did. Which it is only shows when it goes quiet,
//! so an unlock waits a few seconds for its pop-up.

use std::time::{Duration, Instant};

/// No report for this long ends a run of them. The game's own gaps are 1 to 2 s.
const QUIET: Duration = Duration::from_secs(4);
/// A run this long is the game going through its list.
const LIST: usize = 8;

#[derive(Debug, PartialEq, Eq)]
pub enum News {
    /// Just unlocked: a pop-up each.
    Unlocked(Vec<u32>),
    /// Some turned out to be unlocked already: one message for all.
    Before,
}

#[derive(Default)]
pub struct Runs {
    last: Option<Instant>,
    run: usize,
    waiting: Vec<u32>,
}

impl Runs {
    /// Any report, news or not: the length of the run is what counts.
    pub fn report(&mut self, now: Instant) {
        self.last = Some(now);
        self.run += 1;
    }

    pub fn unlocked(&mut self, id: u32) {
        self.waiting.push(id);
    }

    /// What to show, once a run is over.
    pub fn tick(&mut self, now: Instant) -> Option<News> {
        if now.saturating_duration_since(self.last?) < QUIET {
            return None;
        }
        let Runs { run, waiting, .. } = std::mem::take(self);
        match waiting.len() {
            0 => None,
            _ if run >= LIST => Some(News::Before),
            _ => Some(News::Unlocked(waiting)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reports at these seconds, those in `new` being unlocks; then quiet.
    fn play(runs: &mut Runs, start: Instant, reports: &[(u64, u32)], new: &[u32]) -> Option<News> {
        let mut now = start;
        for &(second, id) in reports {
            now = start + Duration::from_secs(second);
            assert_eq!(runs.tick(now), None, "not before it is quiet");
            runs.report(now);
            if new.contains(&id) {
                runs.unlocked(id);
            }
        }
        assert_eq!(runs.tick(now + Duration::from_secs(3)), None);
        runs.tick(now + Duration::from_secs(5))
    }

    /// The list from the real log of 2026-12-22 22:22.
    #[test]
    fn the_list_at_the_start_is_one_message_the_first_time_and_none_later() {
        let ids = [1, 2, 13, 7, 16, 15, 14, 27, 17, 18, 31, 34, 42, 45, 41, 52, 53, 47, 54];
        let list: Vec<(u64, u32)> = ids.iter().zip([0].into_iter().chain(2..)).map(|(&id, at)| (at, id)).collect();
        let (mut runs, t) = (Runs::default(), Instant::now());
        assert_eq!(play(&mut runs, t, &list, &[1, 2, 7, 45]), Some(News::Before));
        let t = t + Duration::from_secs(600);
        assert_eq!(play(&mut runs, t, &list, &[]), None);
        // And then the player does something.
        let t = t + Duration::from_secs(600);
        assert_eq!(play(&mut runs, t, &[(0, 18)], &[18]), Some(News::Unlocked(vec![18])));
    }

    #[test]
    fn the_first_report_of_a_new_game_gets_its_pop_up() {
        assert_eq!(play(&mut Runs::default(), Instant::now(), &[(0, 1), (1, 14)], &[1]), Some(News::Unlocked(vec![1])));
    }
}
