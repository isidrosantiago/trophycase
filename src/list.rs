//! The list in game: a panel at the right, so the game stays in view. It opens
//! on what is nearest to done; the other tabs have all achievements.

use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

use crate::achievements::{self, TOTAL};
use crate::canvas::{BLACK, Canvas, Color, DT_CENTER, DT_LEFT, DT_RIGHT, Font, Point, WHITE, rgb};
use crate::icons::Icons;
use crate::keys::{Keys, Press};
use crate::layer::{Layer, game_area};
use crate::logos;
use crate::pad::Kind;
use crate::progress::Progress;
use crate::settings::{self, Settings};
use crate::theme::{Grade, Theme};

/// The design, in pixels of a game window 1080 high.
const WIDTH: f32 = 500.0;
const HEAD: f32 = 130.0;
const TABS: f32 = 56.0;
const ROW: f32 = 80.0;
const FOOT: f32 = 56.0;
/// The line above a group of rows on the first tab.
const TITLE: f32 = 42.0;
const LEFT: f32 = 32.0;
const RIGHT: f32 = WIDTH - 28.0;
const PICTURE: f32 = 60.0;
const TEXT: f32 = LEFT + PICTURE + 16.0;
/// For the percent or Gamerscore at the end of a row.
const NOTE: f32 = 48.0;
/// A line of the settings page.
const CHOICE: f32 = 66.0;
/// For the cup before a trophy's name.
const CUP: f32 = 22.0;
const NAME: Font = Font(17.0, true);
const GOAL: Font = Font(14.0, false);
const SMALL: Font = Font(16.0, false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Next,
    Going,
    Unlocked,
    Untouched,
    All,
    /// A gear at the end of the others.
    Settings,
}

const ALL_TABS: [(Tab, &str); 6] = [
    (Tab::Next, "Next"),
    (Tab::Going, "In progress"),
    (Tab::Unlocked, "Unlocked"),
    (Tab::Untouched, "Not started"),
    (Tab::All, "All"),
    (Tab::Settings, ""),
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    /// None: the row for all secrets that were not started, or the whole one.
    id: Option<u32>,
    /// The one for having all others.
    whole: bool,
    /// How many it stands for.
    count: usize,
    name: String,
    goal: &'static str,
    gamerscore: u32,
    /// Its name and picture must not show.
    secret: bool,
    /// None: the game has not said anything about it.
    percent: Option<u32>,
    /// When it was first seen unlocked.
    when: String,
}

impl Row {
    fn is_in(&self, tab: Tab) -> bool {
        match tab {
            Tab::All => true,
            Tab::Unlocked => self.percent == Some(100),
            Tab::Next | Tab::Going => self.percent.is_some_and(|p| p < 100),
            Tab::Untouched => self.percent.is_none(),
            Tab::Settings => false,
        }
    }

    /// What trophy it is; None if that must not show, or nobody knows.
    fn grade(&self) -> Option<Grade> {
        match self.whole {
            true => Some(Grade::Platinum),
            false => (self.gamerscore > 0 && !self.secret).then(|| Grade::of(self.gamerscore)),
        }
    }

    fn is_hidden(&self) -> bool {
        self.secret && self.percent.is_none()
    }
}

/// What the list shows, without the window.
struct View {
    rows: Vec<Row>,
    tab: usize,
    top: usize,
    /// How high the panel is, in units.
    high: f32,
    theme: Theme,
    /// On the settings page: the line chosen, and what to say about the key.
    chosen: usize,
    about_key: &'static str,
    /// The controller, if it was used last: then its buttons are shown.
    pad: Option<Kind>,
}

const CHANGE_KEY: &str = "Enter to change it";
const CHANGE_KEY_PAD: &str = "Select it, then press the new key";
const PRESS_KEY: &str = "Press the new key now, or Esc to keep this one";
const NO_KEY: &str = "none";
const BAD_KEY: &str = "That key cannot be used: try a letter, a number or F1 to F24";
const VODKAS_KEY: &str = "Changed. VODKA uses this key too";

impl View {
    fn new(progress: &Progress) -> View {
        // Those the game reports beyond the expected ones, if ever, come last.
        let more = progress.ids().filter(|&id| id == 0 || id as usize > TOTAL);
        let row = |id| {
            let (percent, when) = progress.get(id).map_or((None, None), |(p, w)| (Some(p), w));
            let done = percent == Some(100);
            let (name, goal) = achievements::shown(id, done);
            Row {
                id: Some(id),
                whole: false,
                count: 1,
                name,
                goal,
                gamerscore: achievements::gamerscore(id).unwrap_or(0),
                secret: achievements::is_secret(id) && !done,
                percent,
                when: when.unwrap_or_default().to_owned(),
            }
        };
        View {
            rows: (1..=TOTAL as u32).chain(more).map(row).collect(),
            tab: 0,
            top: 0,
            high: 1080.0,
            theme: Theme::default(),
            chosen: 0,
            about_key: CHANGE_KEY,
            pad: None,
        }
    }

    fn tab(&self) -> Tab {
        ALL_TABS[self.tab].0
    }

    fn count(&self, tab: Tab) -> usize {
        self.rows.iter().filter(|r| r.is_in(tab)).count()
    }

    /// The platinum trophy or the Mythic achievement, if the theme has one:
    /// how far it is follows from the others.
    fn whole(&self) -> Option<Row> {
        let (name, goal) = self.theme.whole()?;
        let known = self.rows.iter().filter(|r| r.id.is_some_and(|id| (1..=TOTAL as u32).contains(&id)));
        let done = known.clone().filter(|r| r.percent == Some(100)).count();
        // It came with the last of them.
        let when = if done == TOTAL { known.map(|r| r.when.clone()).max().unwrap_or_default() } else { String::new() };
        Some(Row {
            id: None,
            whole: true,
            count: 1,
            name: name.into(),
            goal,
            gamerscore: 0,
            secret: false,
            percent: (done > 0).then_some((done * 100 / TOTAL) as u32),
            when,
        })
    }

    /// The rows of a tab. Secrets that were not started say nothing each, so
    /// they share one row at the end.
    fn of(&self, tab: Tab) -> Vec<Row> {
        let mut rows: Vec<Row> = self.whole().iter().chain(&self.rows).filter(|r| r.is_in(tab) && !r.is_hidden()).cloned().collect();
        match tab {
            Tab::Next | Tab::Going => rows.sort_by_key(|r| std::cmp::Reverse(r.percent)),
            Tab::Unlocked => rows.sort_by(|a, b| (&b.when, b.whole, b.id).cmp(&(&a.when, a.whole, a.id))),
            Tab::Settings => {}
            Tab::Untouched | Tab::All => {
                let hidden = || self.rows.iter().filter(|r| r.is_hidden());
                if hidden().next().is_some() {
                    rows.push(Row {
                        id: None,
                        whole: false,
                        count: hidden().count(),
                        name: String::new(),
                        goal: "Keep playing to find out",
                        gamerscore: hidden().map(|r| r.gamerscore).sum(),
                        secret: true,
                        percent: None,
                        when: String::new(),
                    });
                }
            }
        }
        rows
    }

    /// How many rows fit below `titles` titles.
    fn fits(&self, titles: usize) -> usize {
        (((self.high - HEAD - TABS - FOOT - TITLE * titles as f32) / ROW) as usize).max(2)
    }

    /// The last row that may be at the top.
    fn end(&self) -> usize {
        match self.tab() {
            Tab::Next | Tab::Settings => 0,
            tab => self.of(tab).len().saturating_sub(self.fits(0)),
        }
    }

    fn press(&mut self, press: Press) {
        if self.tab() == Tab::Settings && matches!(press, Press::Up | Press::Down) {
            let last = Theme::ALL.len();
            self.chosen = if press == Press::Up { self.chosen.saturating_sub(1) } else { (self.chosen + 1).min(last) };
            return;
        }
        let (end, page) = (self.end(), self.fits(0));
        self.top = match press {
            Press::Up => self.top.saturating_sub(1),
            Press::Down => (self.top + 1).min(end),
            Press::PageUp => self.top.saturating_sub(page),
            Press::PageDown => (self.top + page).min(end),
            Press::First => 0,
            Press::Last => end,
            Press::Left | Press::Right => {
                let step = if press == Press::Left { ALL_TABS.len() - 1 } else { 1 };
                self.tab = (self.tab + step) % ALL_TABS.len();
                self.about_key = CHANGE_KEY;
                0
            }
            Press::Enter | Press::Close => self.top,
        };
    }

    fn draw(&self, scale: f32, key: &str, icons: &mut Icons) -> Option<Canvas> {
        let size = SIZE { cx: (WIDTH * scale).round() as i32, cy: (self.high * scale).round() as i32 };
        let mut c = Canvas::new(size, scale)?;
        let look = self.theme.look();
        if self.theme.has_grades() {
            c.shaded_box([6.0, 12.0, WIDTH - 6.0, self.high - 12.0], 14.0, [look.back, look.low], 0.97);
            self.draw_trophies(&mut c, scale);
        } else {
            c.panel(look.back);
            if self.theme == Theme::Xbox { self.draw_rings(&mut c, scale) } else { self.draw_count(&mut c, scale) }
        }

        // The tabs, each as wide as its text.
        let mut left = LEFT;
        for (i, (tab, name)) in ALL_TABS.into_iter().enumerate() {
            let name = if tab == Tab::Unlocked && self.theme.has_grades() { "Earned" } else { name };
            if tab == Tab::Settings {
                let on = self.tab == i;
                c.gear([RIGHT - 11.0, HEAD + 15.0], 22.0, if on { WHITE } else { look.grey });
                if on {
                    c.round_box([RIGHT - 22.0, HEAD + 32.0, RIGHT, HEAD + 35.0], self.theme.corner(1.5), look.accent, 1.0);
                }
                continue;
            }
            let font = Font(15.0, i == self.tab);
            let end = left + font.width(name, scale) + 1.0;
            c.text(name, font, if i == self.tab { WHITE } else { look.grey }, [left, HEAD, end, HEAD + 30.0], DT_LEFT);
            if i == self.tab {
                c.round_box([left, HEAD + 32.0, end, HEAD + 35.0], self.theme.corner(1.5), look.accent, 1.0);
            }
            left = end + 22.0;
        }

        let start = HEAD + TABS;
        match self.tab() {
            Tab::Next => self.draw_next(&mut c, start, scale, icons),
            Tab::Settings => self.draw_settings(&mut c, start, key),
            _ => self.draw_all(&mut c, start, scale, icons),
        }

        if let Some(kind) = self.pad {
            self.draw_buttons(&mut c, scale, kind);
            return Some(c);
        }
        let close = if key == NO_KEY { "Esc" } else { key };
        let scroll = match self.tab() {
            Tab::Settings => "\u{2191} \u{2193}  choose      Enter  select      ".into(),
            _ if self.end() > 0 => "\u{2191} \u{2193}  scroll      ".into(),
            _ => String::new(),
        };
        let hint = format!("\u{2190} \u{2192}  tabs      {scroll}{close}  close");
        c.text(&hint, Font(15.0, false), look.grey, [LEFT, self.high - FOOT + 6.0, RIGHT, self.high - 14.0], DT_LEFT);
        Some(c)
    }

    /// The last line, with the buttons of the controller.
    fn draw_buttons(&self, c: &mut Canvas, scale: f32, kind: Kind) {
        const SIZE: f32 = 22.0;
        let look = self.theme.look();
        let (font, y) = (Font(15.0, false), self.high - 32.0);
        let xbox = kind == Kind::Xbox;
        let mut left = LEFT;
        let word = |c: &mut Canvas, left: &mut f32, text: &str| {
            let end = *left + 8.0 + font.width(text, scale) + 1.0;
            c.text(text, font, look.grey, [*left + 8.0, y - 18.0, end, y + 18.0], DT_LEFT);
            *left = end + 20.0;
        };
        for name in if xbox { ["LB", "RB"] } else { ["L1", "R1"] } {
            let area = [left, y - 9.0, left + 28.0, y + 9.0];
            c.round_box(area, self.theme.corner(5.0), look.grey, 1.0);
            c.text(name, Font(13.0, true), BLACK, area, DT_CENTER);
            left += 32.0;
        }
        left -= 4.0;
        word(c, &mut left, "tabs");
        let settings = self.tab() == Tab::Settings;
        if settings || self.end() > 0 {
            c.up_down([left + SIZE / 2.0, y], SIZE, BUTTON, WHITE);
            left += SIZE;
            word(c, &mut left, if settings { "choose" } else { "scroll" });
        }
        if settings {
            let middle = [left + SIZE / 2.0, y];
            if xbox { c.button(middle, SIZE, "A", CHOSEN) } else { c.cross_button(middle, SIZE, BUTTON) }
            left += SIZE;
            word(c, &mut left, "select");
        }
        let middle = [left + SIZE / 2.0, y];
        if xbox { c.button(middle, SIZE, "B", rgb(0xC4, 0x2B, 0x1C)) } else { c.circle_button(middle, SIZE, BUTTON) }
        left += SIZE;
        word(c, &mut left, "close");
    }

    /// The head of the list, with Gamerscore.
    fn draw_count(&self, c: &mut Canvas, scale: f32) {
        let look = self.theme.look();
        let (big, number) = (Font(52.0, true), self.count(Tab::Unlocked).to_string());
        let after = LEFT + big.width(&number, scale) + 10.0;
        c.text(&number, big, WHITE, [LEFT, 22.0, after, 84.0], DT_LEFT);
        let line = format!("of {} {}", self.rows.len(), self.theme.done());
        c.text(&line, Font(20.0, false), look.grey, [after, 42.0, RIGHT, 78.0], DT_LEFT);
        let score = |tab| self.rows.iter().filter(|r| r.is_in(tab)).map(|r| r.gamerscore).sum::<u32>();
        let line = format!("{} of {}G", score(Tab::Unlocked), score(Tab::All));
        c.text(&line, SMALL, look.grey, [LEFT, 86.0, RIGHT, 112.0], DT_LEFT);
    }

    /// The head as in the guide of the Xbox: a ring for each of the two counts.
    fn draw_rings(&self, c: &mut Canvas, scale: f32) {
        let look = self.theme.look();
        c.text("Achievements", Font(22.0, false), WHITE, [LEFT, 18.0, RIGHT, 46.0], DT_LEFT);
        c.text("Grand Theft Auto VI", Font(15.0, false), look.grey, [LEFT, 44.0, RIGHT, 64.0], DT_LEFT);
        let score = |tab| self.rows.iter().filter(|r| r.is_in(tab)).map(|r| r.gamerscore as usize).sum::<usize>();
        let counts = [
            (score(Tab::Unlocked), score(Tab::All)),
            (self.count(Tab::Unlocked), self.rows.len()),
        ];
        let mut left = LEFT;
        for (i, (done, all)) in counts.into_iter().enumerate() {
            let middle = [left + 20.0, 95.0];
            c.ring(middle, 18.5, 2.5, 1.0, look.track);
            c.ring(middle, 18.5, 2.5, done as f32 / all.max(1) as f32, look.accent);
            if i == 0 { c.gamerscore(middle, 16.0, look.back) } else { c.cup(middle, 18.0, WHITE) }
            let (done, all) = (done.to_string(), format!("/{all}"));
            let first = left + 50.0 + SMALL.width(&done, scale);
            let end = first + SMALL.width(&all, scale) + 1.0;
            c.text(&done, SMALL, WHITE, [left + 50.0, 83.0, first + 1.0, 107.0], DT_LEFT);
            c.text(&all, SMALL, look.grey, [first, 83.0, end, 107.0], DT_LEFT);
            left = end + 30.0;
        }
    }

    /// The head as on the PS5: progress, how many are earned, and of which grades.
    fn draw_trophies(&self, c: &mut Canvas, scale: f32) {
        let look = self.theme.look();
        let points = |tab| self.rows.iter().filter(|r| r.is_in(tab)).map(|r| Grade::of(r.gamerscore).points()).sum::<u32>();
        let percent = points(Tab::Unlocked) * 100 / points(Tab::All).max(1);
        // The platinum counts too.
        let whole = self.whole();
        let trophies = || self.rows.iter().chain(&whole);
        let half = (LEFT + RIGHT) / 2.0;
        let (label, value) = (Font(15.0, false), Font(25.0, false));
        for (name, text, side) in [
            ("Progress", format!("{percent}%"), DT_LEFT),
            ("Earned", format!("{}/{}", trophies().filter(|r| r.is_in(Tab::Unlocked)).count(), trophies().count()), DT_RIGHT),
        ] {
            c.text(name, label, look.grey, [LEFT, 24.0, RIGHT, 44.0], side);
            c.text(&text, value, WHITE, [LEFT, 43.0, RIGHT, 73.0], side);
        }
        c.round_box([LEFT, 79.0, half, 82.0], 1.5, look.track, 1.0);
        if percent > 0 {
            c.round_box([LEFT, 79.0, LEFT + ((half - LEFT) * percent as f32 / 100.0).max(3.0), 82.0], 1.5, look.accent, 1.0);
        }
        let mut left = LEFT;
        for grade in Grade::ALL {
            let is = |r: &Row| if r.whole { grade == Grade::Platinum } else { Grade::of(r.gamerscore) == grade };
            let of = |tab| trophies().filter(|r| r.is_in(tab) && is(r)).count();
            let line = format!("{}/{}", of(Tab::Unlocked), of(Tab::All));
            c.trophy([left + 9.0, 104.0], 24.0, grade.color());
            let end = left + 26.0 + SMALL.width(&line, scale) + 1.0;
            c.text(&line, SMALL, WHITE, [left + 26.0, 92.0, end, 116.0], DT_LEFT);
            left = end + 24.0;
        }
    }

    /// The first tab: what is nearest to done, and the last ones unlocked.
    fn draw_next(&self, c: &mut Canvas, start: f32, scale: f32, icons: &mut Icons) {
        let look = self.theme.look();
        let (going, last) = (self.of(Tab::Going), self.of(Tab::Unlocked));
        let fits = self.fits(2);
        let below = last.len().min(fits / 3);
        let above = going.len().min(fits - below);
        let mut top = start;
        for (title, rows) in [("Closest to done", &going[..above]), (if self.theme.has_grades() { "Last earned" } else { "Last unlocked" }, &last[..below])] {
            if rows.is_empty() {
                continue;
            }
            c.text(title, Font(15.0, self.theme == Theme::Trophycase), look.title, [LEFT, top + 8.0, RIGHT, top + 32.0], DT_LEFT);
            top += TITLE;
            for row in rows {
                draw_row(c, row, top, scale, icons, self.theme);
                top += ROW;
            }
        }
        if above + below == 0 {
            c.text("Load a save to see your progress", NAME, look.grey, [LEFT, start, RIGHT, start + ROW], DT_CENTER);
        }
    }

    /// The themes, then the key. `chosen` counts through them all.
    fn draw_settings(&self, c: &mut Canvas, start: f32, key: &str) {
        let look = self.theme.look();
        let mut top = start;
        let title = |c: &mut Canvas, text, top: &mut f32| {
            c.text(text, Font(15.0, self.theme == Theme::Trophycase), look.title, [LEFT, *top + 8.0, RIGHT, *top + 32.0], DT_LEFT);
            *top += TITLE;
        };
        let xbox = self.theme == Theme::Xbox;
        let line = |c: &mut Canvas, i, top: f32, left: f32, name, about| {
            let (chosen, square) = (i == self.chosen, self.theme.is_square());
            let area = [LEFT - 12.0, top, RIGHT + 8.0, top + CHOICE - 4.0];
            if let Some(card) = look.card {
                // The chosen one has a white line around it.
                if i == self.chosen {
                    c.round_box(area, 9.0, WHITE, 1.0);
                }
                c.round_box([area[0] + 2.0, area[1] + 2.0, area[2] - 2.0, area[3] - 2.0], 7.0, card, 1.0);
            } else if chosen {
                c.round_box(area, 0.0, if xbox { CHOSEN } else { WHITE }, 1.0);
            }
            // Black on white in the square look.
            let (first, second) = match (chosen, square) {
                (true, true) => (BLACK, BLACK),
                (true, false) if xbox => (WHITE, WHITE),
                _ => (WHITE, look.grey),
            };
            c.text(name, name_font(self.theme), first, [left, top + 8.0, RIGHT - 90.0, top + 33.0], DT_LEFT);
            c.text(about, GOAL, second, [left, top + 32.0, RIGHT, top + 53.0], DT_LEFT);
        };
        title(c, "Theme", &mut top);
        for (i, theme) in Theme::ALL.into_iter().enumerate() {
            line(c, i, top, LEFT + 58.0, theme.name(), theme.about());
            let own = theme.look();
            let middle = [LEFT + 21.0, top + 31.0];
            if let Some(logo) = theme.logo() {
                c.round_box([LEFT, top + 10.0, LEFT + 42.0, top + 52.0], 9.0, own.track, 1.0);
                let back = if theme == Theme::Xbox { CHOSEN } else { own.back };
                c.round_box([LEFT + 1.5, top + 11.5, LEFT + 40.5, top + 50.5], 7.5, back, 1.0);
                c.logo(middle, 28.0, logo);
            } else {
                c.own_logo([LEFT, top + 10.0], 42.0);
            }
            if theme == self.theme {
                let dot = [RIGHT - 12.0, top + 31.0];
                // It must show on the chosen line too.
                let (disc, tick) = match self.theme {
                    Theme::Xbox => (WHITE, CHOSEN),
                    Theme::Trophycase if i == self.chosen => (BLACK, WHITE),
                    _ => (look.accent, look.tick),
                };
                dot_of(c, self.theme, dot, 10.0, disc);
                c.lines(dot, 22.0, &CHECK, 2.4, tick);
            }
            top += CHOICE;
        }
        top += 14.0;
        title(c, "Key", &mut top);
        let about = if self.pad.is_some() && self.about_key == CHANGE_KEY { CHANGE_KEY_PAD } else { self.about_key };
        line(c, Theme::ALL.len(), top, LEFT, "Open and close the list", about);
        let shown = if self.about_key == PRESS_KEY { "?" } else { key };
        let color = if self.theme.is_square() && self.chosen == Theme::ALL.len() { BLACK } else { look.title };
        c.text(shown, NAME, color, [RIGHT - 88.0, top + 8.0, RIGHT, top + 33.0], DT_RIGHT);
    }

    fn draw_all(&self, c: &mut Canvas, start: f32, scale: f32, icons: &mut Icons) {
        let look = self.theme.look();
        let (rows, fits) = (self.of(self.tab()), self.fits(0));
        for (i, row) in rows.iter().skip(self.top).take(fits).enumerate() {
            draw_row(c, row, start + ROW * i as f32, scale, icons, self.theme);
        }
        if rows.is_empty() {
            c.text("Nothing here yet", NAME, look.grey, [LEFT, start, RIGHT, start + ROW], DT_CENTER);
        }
        if rows.len() > fits {
            let (high, all) = (ROW * fits as f32, rows.len() as f32);
            let bar = |from: f32, to: f32| [RIGHT + 10.0, start + high * from, RIGHT + 14.0, start + high * to];
            c.round_box(bar(0.0, 1.0), self.theme.corner(2.0), look.track, 0.6);
            c.round_box(bar(self.top as f32 / all, (self.top + fits) as f32 / all), self.theme.corner(2.0), look.grey, 1.0);
        }
    }
}

/// The chosen line on the Xbox, and behind its logo.
const CHOSEN: Color = rgb(0x10, 0x7C, 0x10);

/// A button of a controller that has no color of its own.
const BUTTON: Color = rgb(0x48, 0x4C, 0x55);

/// A filled dot, square in the square look.
fn dot_of(c: &mut Canvas, theme: Theme, [x, y]: Point, radius: f32, color: Color) {
    c.round_box([x - radius, y - radius, x + radius, y + radius], theme.corner(radius), color, 1.0);
}

/// The Xbox has light names.
fn name_font(theme: Theme) -> Font {
    Font(NAME.0, theme != Theme::Xbox)
}

/// On a field of 24 by 24.
const CHECK: [[[f32; 2]; 2]; 2] = [[[7.5, 12.5], [10.7, 15.7]], [[10.7, 15.7], [16.5, 9.0]]];

fn draw_row(c: &mut Canvas, row: &Row, top: f32, scale: f32, icons: &mut Icons, theme: Theme) {
    let look = theme.look();
    let place = [LEFT, top + (ROW - PICTURE) / 2.0];
    let middle = place.map(|v| v + PICTURE / 2.0);
    let done = row.percent == Some(100);
    let grade = row.grade().filter(|_| theme.has_grades());
    if let Some(card) = look.card {
        c.round_box([LEFT - 8.0, top + 3.0, RIGHT + 8.0, top + ROW - 3.0], 8.0, card, 1.0);
    }
    let icon = row.id.filter(|_| !row.secret).and_then(|id| icons.get(id, (PICTURE * scale).round() as i32, 100));
    if let Some(icon) = icon {
        c.icon(place, &icon, theme.corner(9.0), row.percent.is_none());
    } else if theme.has_grades() && row.secret {
        let navy = rgb(0x18, 0x1E, 0x2C);
        c.disc(middle, PICTURE / 2.0, navy);
        c.trophy(middle, 34.0, WHITE);
        let corner = middle.map(|v| v + 10.0);
        c.disc(corner, 10.0, navy);
        c.lock(corner, 17.0, WHITE);
    } else if let Some(grade) = grade {
        c.trophy(middle, 44.0, grade.color());
    } else if row.whole {
        c.disc(middle, PICTURE / 2.0, CHOSEN);
        c.logo(middle, 44.0, logos::MYTHIC);
    } else {
        c.round_box([place[0], place[1], place[0] + PICTURE, place[1] + PICTURE], theme.corner(9.0), look.track, 0.55);
        if row.secret { c.lock(middle, 30.0, look.grey) } else { c.cup(middle, 30.0, WHITE) }
    }
    // On the PS5 the day says it.
    if done && !theme.has_grades() {
        let dot = place.map(|v| v + PICTURE - 5.0);
        dot_of(c, theme, dot, 11.5, look.back);
        dot_of(c, theme, dot, 9.5, look.accent);
        c.lines(dot, 21.0, &CHECK, 2.4, look.tick);
    }

    // Two lines with the bar or the day below, or the two in the middle.
    let going = row.percent.filter(|&p| p < 100);
    let line = top + if row.percent.is_some() { 7.0 } else { 16.0 };
    let xbox = theme == Theme::Xbox;
    let note = match going {
        _ if xbox => if row.gamerscore > 0 { row.gamerscore.to_string() } else { String::new() },
        Some(p) => format!("{p}%"),
        None if row.gamerscore > 0 && !theme.has_grades() => format!("{}G", row.gamerscore),
        None => String::new(),
    };
    let color = if row.percent.is_some() { WHITE } else { look.grey };
    let name = if row.secret { theme.secret(row.count) } else { row.name.clone() };
    // Its cup, but no hint which of the secrets are worth more.
    let mut left = TEXT;
    if let Some(grade) = grade {
        c.trophy([TEXT + 7.0, line + 13.0], 20.0, grade.color());
        left += CUP;
    }
    let font = Font(16.0, going.is_some() && !xbox);
    let mut end = RIGHT - NOTE;
    if xbox && !note.is_empty() {
        let sign = RIGHT - font.width(&note, scale) - 13.0;
        c.gamerscore([sign, line + 13.0], 16.0, look.back);
        end = sign - 12.0;
    }
    c.text(&name, name_font(theme), color, [left, line, end, line + 25.0], DT_LEFT);
    c.text(&note, font, color, [RIGHT - NOTE, line, RIGHT, line + 25.0], DT_RIGHT);
    c.text(row.goal, GOAL, look.grey, [TEXT, line + 24.0, RIGHT, line + 45.0], DT_LEFT);
    if let Some(percent) = going {
        let y = line + 53.0;
        // The Xbox has the score above, so the percent is after its bar.
        let (right, high) = if xbox { (RIGHT - 42.0, 3.0) } else { (RIGHT, 5.0) };
        if xbox {
            c.text(&format!("{percent}%"), Font(13.0, false), look.grey, [right, y - 8.0, RIGHT, y + 11.0], DT_RIGHT);
        }
        c.round_box([TEXT, y, right, y + high], theme.corner(high / 2.0), look.track, 1.0);
        if percent > 0 {
            let long = ((right - TEXT) * percent as f32 / 100.0).max(high);
            c.round_box([TEXT, y, TEXT + long, y + high], theme.corner(high / 2.0), look.accent, 1.0);
        }
    } else if done {
        let day = row.when.split(' ').next().unwrap_or_default();
        let day = if theme.has_grades() && !day.is_empty() { &format!("Earned {day}") } else { day };
        c.text(day, Font(13.0, false), look.grey, [TEXT, line + 45.0, RIGHT, line + 64.0], DT_LEFT);
    }
}

/// Used by one thread, which calls [`List::tick`] all the time.
pub struct List {
    layer: Layer,
    keys: Keys,
    /// From the controller, for the next tick, and which it is.
    buttons: Vec<Press>,
    kind: Kind,
    view: Option<View>,
    changed: bool,
    tab: usize,
}

impl List {
    /// Without a key, only the controller opens it.
    pub fn new(module: usize, key: Option<u16>) -> List {
        let keys = Keys::new(module, key.unwrap_or(0));
        List { layer: Layer::new(module), keys, buttons: Vec::new(), kind: Kind::Xbox, view: None, changed: false, tab: 0 }
    }

    /// `pad`: opened with the controller. False if Windows refuses.
    pub fn open(&mut self, progress: &Progress, icons: &mut Icons, theme: Theme, pad: Option<Kind>) -> bool {
        if !self.keys.open() {
            return false;
        }
        icons.look_again();
        let mut view = View::new(progress);
        (view.tab, view.theme, view.pad) = (self.tab, theme, pad);
        self.buttons.clear();
        self.view = Some(view);
        self.changed = true;
        true
    }

    pub fn is_open(&self) -> bool {
        self.view.is_some()
    }

    /// Pressed on the controller.
    pub fn press(&mut self, buttons: Vec<Press>, kind: Kind) {
        self.buttons.extend(buttons);
        self.kind = kind;
    }

    /// Something was unlocked or went on while the list may be open.
    pub fn refresh(&mut self, progress: &Progress) {
        if let Some(view) = &mut self.view {
            view.rows = View::new(progress).rows;
            view.top = view.top.min(view.end());
            self.changed = true;
        }
    }

    /// `game` is the game's window if the player is in it: the list closes when
    /// they leave. True if the player changed a setting.
    pub fn tick(&mut self, icons: &mut Icons, settings: &mut Settings, game: impl FnOnce() -> Option<HWND>) -> bool {
        let mut pressed = self.keys.take();
        let buttons = std::mem::take(&mut self.buttons);
        let Some(view) = &mut self.view else { return false };
        let mut set = false;
        if !pressed.is_empty() {
            view.pad = None;
        }
        if !buttons.is_empty() {
            view.pad = Some(self.kind);
            self.changed = true;
            if view.about_key == PRESS_KEY {
                // Any button is a no: it cannot be the new key.
                view.about_key = CHANGE_KEY;
                self.keys.stop_asking();
            } else {
                pressed.extend(buttons);
            }
        }
        for &press in &pressed {
            if press != Press::Enter || view.tab() != Tab::Settings {
                view.press(press);
            } else if let Some(&theme) = Theme::ALL.get(view.chosen) {
                set |= settings.theme != theme;
                (settings.theme, view.theme) = (theme, theme);
            } else {
                view.about_key = PRESS_KEY;
                self.keys.ask();
            }
        }
        let answer = self.keys.answer();
        if let Some(key) = answer {
            if key == VK_ESCAPE {
                view.about_key = CHANGE_KEY;
            } else if settings::key_name(key).is_some() {
                self.keys.set_toggle(key);
                set |= settings.list_key != Some(key);
                settings.list_key = Some(key);
                view.about_key = if settings::is_vodkas(key) { VODKAS_KEY } else { CHANGE_KEY };
            } else {
                view.about_key = BAD_KEY;
            }
        }
        self.changed |= !pressed.is_empty() || answer.is_some();
        self.tab = view.tab;
        let game = if pressed.contains(&Press::Close) { None } else { game() };
        let Some((corner, size)) = game.and_then(game_area) else {
            self.close();
            return set;
        };
        if !self.changed {
            return set;
        }
        self.changed = false;
        // As large as in the design. A small window shows fewer rows, not
        // letters too small to read.
        let scale = (size.cy as f32 / 1080.0).clamp(0.7, 4.0).min(size.cx as f32 / WIDTH);
        view.high = size.cy as f32 / scale;
        view.top = view.top.min(view.end());
        let key = settings.list_key.and_then(settings::key_name).unwrap_or(NO_KEY.into());
        let put = view.draw(scale, &key, icons).is_some_and(|mut picture| {
            let own = picture.size;
            let place = POINT { x: corner.x + size.cx - own.cx, y: corner.y };
            self.layer.put(picture.finish(), own, place, 255)
        });
        if put { self.layer.show() } else { self.close() }
        set
    }

    fn close(&mut self) {
        self.view = None;
        self.keys.close();
        self.layer.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As in the real log of 2026-12-22.
    fn progress() -> Progress {
        let mut p = Progress::load(std::path::Path::new("no such folder/progress.txt")).0;
        let going = [(13, 26), (14, 0), (15, 66), (16, 57), (17, 7), (18, 25), (27, 5), (31, 14), (34, 97), (41, 13)];
        let done = [1, 2, 7, 45].map(|id| (id, 100));
        for (id, percent) in going.into_iter().chain([(42, 33), (47, 30), (52, 20), (53, 12), (54, 10)]).chain(done) {
            p.report(id, percent, "2026-12-22 22:49:37");
        }
        p
    }

    fn on(tab: Tab) -> View {
        let mut v = View::new(&progress());
        while v.tab() != tab {
            v.press(Press::Right);
        }
        v
    }

    #[test]
    fn tabs_split_the_whole_list() {
        let v = View::new(&progress());
        assert_eq!([Tab::Going, Tab::Unlocked, Tab::Untouched, Tab::All].map(|t| v.count(t)), [15, 4, 35, 54]);
        let ids = |tab| v.of(tab).iter().map(|r| r.id).collect::<Vec<_>>();
        assert_eq!(ids(Tab::Going)[..2], [Some(34), Some(15)], "nearest to done first");
        assert_eq!(ids(Tab::Unlocked), [45, 7, 2, 1].map(Some), "the last one first");
        let mut v = v;
        v.press(Press::Left);
        assert_eq!(v.tab(), Tab::Settings);
    }

    #[test]
    fn untouched_secrets_share_a_row_and_give_nothing_away() {
        let v = View::new(&progress());
        let (rows, hidden) = (v.of(Tab::Untouched), v.rows.iter().filter(|r| r.is_hidden()).count());
        assert_eq!(rows.len(), v.count(Tab::Untouched) - hidden + 1);
        let last = rows.last().unwrap();
        assert_eq!((last.id, last.count, last.name.as_str()), (None, hidden, ""));
        let going = v.of(Tab::Going);
        let started = going.iter().find(|r| r.id == Some(47)).unwrap();
        assert!(started.secret && started.name == "Secret achievement", "started, but still a secret");
    }

    #[test]
    fn scrolling_stops_at_the_ends() {
        let mut v = on(Tab::All);
        let (page, rows) = (v.fits(0), v.of(Tab::All).len());
        v.press(Press::Up);
        assert_eq!(v.top, 0);
        v.press(Press::PageDown);
        v.press(Press::Down);
        assert_eq!(v.top, page + 1);
        v.press(Press::Last);
        v.press(Press::Down);
        assert_eq!(v.top, rows - page);
        v.press(Press::Right); // the settings
        for _ in 0..9 {
            v.press(Press::Down);
        }
        assert_eq!((v.top, v.chosen), (0, Theme::ALL.len()), "it stops at the key");
        v.press(Press::Right); // the first tab: nothing to scroll
        v.press(Press::PageDown);
        assert_eq!((v.tab(), v.top), (Tab::Next, 0));
    }

    #[test]
    fn every_name_and_goal_fits() {
        for note in ["99%", "100G"] {
            assert!(Font(16.0, true).width(note, 1.0) <= NOTE - 4.0, "{note}");
        }
        for id in 1..=TOTAL as u32 {
            let (name, goal) = achievements::shown(id, true);
            assert!(NAME.width(&name, 1.0) <= RIGHT - NOTE - TEXT - CUP, "{name}");
            assert!(name_font(Theme::Xbox).width(&name, 1.0) <= RIGHT - TEXT - 56.0, "{name}");
            assert!(GOAL.width(goal, 1.0) <= RIGHT - TEXT, "{goal}");
        }
    }

    #[test]
    fn the_whole_ones_fit() {
        for (name, goal) in Theme::ALL.into_iter().filter_map(Theme::whole) {
            assert!(NAME.width(name, 1.0) <= RIGHT - NOTE - TEXT - CUP && GOAL.width(goal, 1.0) <= RIGHT - TEXT, "{name}");
        }
    }

    #[test]
    fn an_unexpected_achievement_is_listed_too() {
        let mut p = progress();
        p.report(60, 40, "x");
        assert!(View::new(&p).of(Tab::Going).iter().any(|r| (r.id, r.percent) == (Some(60), Some(40))));
    }

    #[test]
    fn trophies_have_the_grades_of_the_real_list() {
        let rows = View::new(&progress()).rows;
        let count = |g| rows.iter().filter(|r| Grade::of(r.gamerscore) == g).count();
        assert_eq!(Grade::ALL.map(count), [0, 2, 6, 46]);
    }

    #[test]
    fn the_consoles_have_one_for_having_all() {
        let mut p = progress();
        let of = |p: &Progress, theme, tab| {
            let mut v = View::new(p);
            v.theme = theme;
            v.of(tab)
        };
        for theme in Theme::ALL {
            let has = usize::from(theme != Theme::Trophycase);
            assert_eq!(of(&p, theme, Tab::Going).iter().filter(|r| r.whole && r.percent == Some(7)).count(), has, "4 of 54");
        }
        (1..TOTAL as u32).for_each(|id| _ = p.report(id, 100, "2026-12-23 10:00:00"));
        assert!(of(&p, Theme::PlayStation, Tab::Unlocked).iter().all(|r| !r.whole), "one is missing");
        p.report(TOTAL as u32, 100, "2026-12-24 10:00:00");
        for theme in [Theme::PlayStation, Theme::Xbox] {
            let first = &of(&p, theme, Tab::Unlocked)[0];
            assert!(first.whole && first.when.starts_with("2026-12-24"), "it comes last, so it is at the top");
        }
        assert_eq!(of(&p, Theme::Trophycase, Tab::Unlocked).len(), TOTAL);
    }

    /// The real window and the real keyboard hook, for a moment.
    #[test]
    fn it_opens_and_closes_when_the_player_leaves() {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetDesktopWindow;
        // SAFETY: plain calls.
        let (module, desktop) = unsafe { (GetModuleHandleW(std::ptr::null()) as usize, GetDesktopWindow()) };
        let icons = &mut Icons::new("no such folder".into());
        let mut list = List::new(module, Some(0x72));
        let path = std::env::temp_dir().join(format!("trophycase-list-{}.ini", std::process::id()));
        let settings = &mut Settings::load(&path);
        assert!(list.open(&progress(), icons, Theme::Xbox, None));
        assert!(!list.tick(icons, settings, || Some(desktop)));
        assert!(list.is_open() && list.layer.visible());

        // On the settings page: another theme, then another key.
        use crate::keys::press;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_LEFT, VK_RETURN, VK_SPACE};
        const K: u16 = b'K' as u16;
        let mut after = |list: &mut List, keys: &[u16]| {
            keys.iter().for_each(|&key| press(key));
            let set = list.tick(icons, settings, || Some(desktop));
            (set, settings.theme, settings.list_key)
        };
        let f3 = Some(0x72);
        assert_eq!(after(&mut list, &[VK_LEFT, VK_DOWN, VK_RETURN]), (true, Theme::PlayStation, f3));
        assert!(!after(&mut list, &[VK_RETURN]).0, "it is that theme already");
        assert!(!after(&mut list, &[VK_DOWN, VK_DOWN, VK_RETURN]).0, "it asks for a key");
        assert_eq!(after(&mut list, &[VK_ESCAPE]), (false, Theme::PlayStation, f3));
        assert!(list.is_open(), "Esc only stopped asking");
        after(&mut list, &[VK_RETURN]);
        assert_eq!(after(&mut list, &[VK_SPACE]).2, f3, "not a key for this");
        after(&mut list, &[VK_RETURN]);
        assert_eq!(after(&mut list, &[K]), (true, Theme::PlayStation, Some(K)));
        assert!(list.is_open());
        after(&mut list, &[K]);
        assert!(!list.is_open(), "the new key closes it");

        // The same with the controller, but for the key.
        assert!(list.open(&progress(), icons, Theme::PlayStation, Some(Kind::Xbox)));
        let mut about = |list: &mut List, buttons: &[Press]| {
            list.press(buttons.to_vec(), Kind::PlayStation);
            list.tick(icons, settings, || Some(desktop));
            list.view.as_ref().map(|v| v.about_key)
        };
        assert_eq!(about(&mut list, &[Press::Enter]), Some(CHANGE_KEY), "the first line is a theme");
        assert_eq!(about(&mut list, &[Press::Down, Press::Down, Press::Down, Press::Enter]), Some(PRESS_KEY));
        assert_eq!(about(&mut list, &[Press::Close]), Some(CHANGE_KEY), "it only stopped asking");
        assert_eq!(about(&mut list, &[Press::Close]), None);

        assert!(list.open(&progress(), icons, Theme::Xbox, None));
        list.tick(icons, settings, || Some(desktop));
        list.tick(icons, settings, || None);
        assert!(!list.is_open() && !list.layer.visible());
        list.tick(icons, settings, || None);
        let _ = std::fs::remove_file(&path);
    }

    /// Writes pictures to look at: set TROPHYCASE_PICTURES to a folder, and
    /// TROPHYCASE_ICONS to one with the achievements' pictures.
    #[test]
    #[ignore = "writes pictures"]
    fn pictures() {
        let mut icons = Icons::new(std::env::var("TROPHYCASE_ICONS").unwrap_or_default().into());
        for theme in Theme::ALL {
            for (tab, name) in ALL_TABS {
                let mut v = on(tab);
                (v.theme, v.chosen) = (theme, Theme::ALL.iter().position(|&t| t == theme).unwrap());
                if theme == Theme::Xbox && tab == Tab::Settings {
                    (v.chosen, v.about_key) = (Theme::ALL.len(), PRESS_KEY);
                }
                let name = format!("list-{}-{}", theme.name(), name.replace(' ', "-"));
                v.draw(1.0, "F3", &mut icons).unwrap().write_picture(&name);
            }
        }
        for theme in Theme::ALL {
            for kind in [Kind::Xbox, Kind::PlayStation] {
                for (tab, name) in [(Tab::Settings, "settings"), (Tab::All, "all")] {
                    let mut v = on(tab);
                    (v.theme, v.pad, v.chosen) = (theme, Some(kind), Theme::ALL.len());
                    let name = format!("list-{}-{kind:?}-controller-{name}", theme.name());
                    v.draw(1.0, "F3", &mut icons).unwrap().write_picture(&name);
                }
            }
        }
        let mut all = progress();
        (1..=TOTAL as u32).for_each(|id| _ = all.report(id, 100, "2026-12-24 10:00:00"));
        for theme in Theme::ALL {
            let mut v = View::new(&all);
            v.theme = theme;
            v.draw(1.0, "F3", &mut icons).unwrap().write_picture(&format!("list-{}-whole", theme.name()));
        }
        let mut small = on(Tab::Next);
        small.high = 720.0 / 0.7;
        small.draw(0.7, "F3", &mut icons).unwrap().write_picture("list-small");
        for _ in 0..2 {
            let start = std::time::Instant::now();
            on(Tab::All).draw(2.0, "F3", &mut icons).unwrap().finish();
            println!("4K takes {:?}", start.elapsed());
        }
    }
}
