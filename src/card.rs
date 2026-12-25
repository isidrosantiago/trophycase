//! The picture of the pop-up: the achievement's picture, or a cup, and two lines
//! of text. Trophycase's own is a black rectangle with a bar that shows how much of
//! the whole set is unlocked; PlayStation has a round box and Xbox a green pill.

use windows_sys::Win32::Foundation::SIZE;

use crate::canvas::{Canvas, Color, DT_LEFT, Font, Point, WHITE, rgb};
use crate::icons::Icons;
use crate::logos;
use crate::theme::{Grade, Theme};

/// The design is 72 units high; this many pixels a unit in a window 1080 high.
const UNIT: f32 = 1.25;
const HEIGHT: f32 = 72.0;
const MIDDLE: Point = [HEIGHT / 2.0, HEIGHT / 2.0];
/// How high the bar at the bottom is.
const BAR: f32 = 4.0;
const PICTURE: f32 = 48.0;
/// Only this much of the middle: the round cut would spoil the frame around it.
const PART: u32 = 78;
const TEXT_LEFT: f32 = 78.0;
const TEXT_RIGHT: f32 = 24.0;
const TITLE: Font = Font(17.0, true);
const LINE: Font = Font(13.0, false);
/// Both lines of the Xbox, and its colors, measured on a screenshot.
const XBOX: Font = Font(16.0, false);
const PILL: Color = rgb(0x03, 0x52, 0x03);
const CIRCLE: Color = rgb(0x00, 0x7C, 0x00);
/// The Xbox's is wide, also for a short name.
const XBOX_WIDTH: f32 = 270.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Message {
    /// Whose picture it shows; None for the cup.
    pub id: Option<u32>,
    pub theme: Theme,
    /// A small cup of its color before the second line.
    pub grade: Option<Grade>,
    /// The sign for Gamerscore before the second line.
    pub score: bool,
    /// For having all: the platinum trophy or the Mythic achievement.
    pub whole: bool,
    pub title: String,
    pub line: String,
    /// How full the bar is when it appears and when it has filled, 0 to 1.
    pub from: f32,
    pub to: f32,
}

/// One message drawn, all but the bar's filling, which moves.
pub struct Card {
    pub canvas: Canvas,
    still: Vec<[f32; 4]>,
    theme: Theme,
    width: f32,
}

impl Card {
    /// `scale` is 1 in a window 1080 pixels high. None if Windows refuses.
    pub fn new(message: &Message, scale: f32, widest: i32, icons: &mut Icons) -> Option<Card> {
        let unit = UNIT * scale;
        let (look, square) = (message.theme.look(), message.theme.is_square());
        let start = TEXT_LEFT + if square { 6.0 } else { 0.0 };
        let xbox = message.theme == Theme::Xbox;
        let (title, line, least) = if xbox { (XBOX, XBOX, XBOX_WIDTH) } else { (TITLE, LINE, HEIGHT * 2.0) };
        let sign = if message.grade.is_some() || message.score { 20.0 } else { 0.0 };
        let text = title.width(&message.title, unit).max(sign + line.width(&message.line, unit));
        let width = (start + text + 1.0 + TEXT_RIGHT).max(least).min(widest as f32 / unit);
        let size = SIZE { cx: (width * unit) as i32, cy: (HEIGHT * unit).round() as i32 };
        let mut canvas = Canvas::new(size, unit)?;
        let corner = match message.theme {
            Theme::Trophycase => 0.0,
            Theme::PlayStation => 12.0,
            Theme::Xbox => HEIGHT / 2.0,
        };
        let colors = if xbox { [PILL; 2] } else { [look.back, look.low] };
        canvas.shaded_box([0.0, 0.0, size.cx as f32 / unit, HEIGHT], corner, colors, 0.97);
        if square {
            canvas.round_box([0.0, HEIGHT - BAR, width, HEIGHT], 0.0, look.track, 1.0);
        }
        if xbox {
            canvas.disc(MIDDLE, HEIGHT / 2.0, CIRCLE);
        }
        // The whole picture in a box, its middle in the circle.
        let (side, part, corner) = match message.theme {
            Theme::Trophycase => (HEIGHT - BAR, 100, 0.0),
            Theme::PlayStation => (54.0, 100, 7.0),
            Theme::Xbox => (PICTURE, PART, PICTURE / 2.0),
        };
        let middle = if square { [side / 2.0; 2] } else { MIDDLE };
        match message.id.and_then(|id| icons.get(id, (side * unit).round() as i32, part)) {
            Some(icon) => canvas.icon(middle.map(|m| m - side / 2.0), &icon, corner, false),
            None if square => canvas.cup(middle, 34.0, WHITE),
            None if message.whole && xbox => canvas.logo(MIDDLE, 52.0, logos::MYTHIC),
            None if message.whole => canvas.trophy(MIDDLE, 48.0, Grade::Platinum.color()),
            None => canvas.trophy(MIDDLE, 36.0, WHITE),
        }
        let right = width - TEXT_RIGHT;
        canvas.text(&message.title, title, WHITE, [start, 14.0, right, 38.0], DT_LEFT);
        let color = if xbox { WHITE } else { look.grey };
        canvas.text(&message.line, line, color, [start + sign, 37.0, right, 57.0], DT_LEFT);
        if let Some(grade) = message.grade {
            canvas.trophy([start + 7.0, 47.0], 18.0, grade.color());
        }
        if message.score {
            canvas.gamerscore([start + 8.0, 47.0], 16.0, PILL);
        }
        let still = canvas.paint.clone();
        Some(Card { canvas, still, theme: message.theme, width })
    }

    /// Paints it with the bar this full.
    pub fn fill(&mut self, full: f32) {
        if self.theme.is_square() {
            self.canvas.paint.copy_from_slice(&self.still);
            let area = [0.0, HEIGHT - BAR, self.width * full, HEIGHT];
            self.canvas.round_box(area, 0.0, self.theme.look().accent, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none() -> Icons {
        Icons::new("no such folder".into())
    }

    #[test]
    fn corners_fit_the_theme_and_the_bar_fills() {
        let mut card = Card::new(&Message { title: "Title".into(), ..Default::default() }, 1.0, 1000, &mut none()).unwrap();
        let width = card.canvas.size.cx as usize;
        let look = |card: &mut Card, full: f32, p: Point| {
            card.fill(full);
            card.canvas.finish();
            card.canvas.pixels()[(p[1] * UNIT) as usize * width + (p[0] * UNIT) as usize]
        };
        let filled = |p: [u8; 4]| p[2] > 220;
        let (left, right) = ([4.0, HEIGHT - 2.0], [card.width - 4.0, HEIGHT - 2.0]);
        assert!(look(&mut card, 0.0, [0.0, 0.0])[3] > 200, "a straight corner");
        assert!(!filled(look(&mut card, 0.0, left)));
        assert!(filled(look(&mut card, 0.5, left)) && !filled(look(&mut card, 0.5, right)));
        assert!(filled(look(&mut card, 1.0, right)));
        // A layered window wants no color brighter than its alpha.
        assert!(card.canvas.pixels().iter().all(|p| p[..3].iter().all(|&c| c <= p[3])));
        for theme in [Theme::PlayStation, Theme::Xbox] {
            let mut card = Card::new(&Message { theme, ..Default::default() }, 1.0, 1000, &mut none()).unwrap();
            card.canvas.finish();
            assert_eq!(card.canvas.pixels()[0], [0; 4], "a round corner");
        }
    }

    #[test]
    fn long_and_empty_texts_fit() {
        let long = Message { title: "Long ".repeat(100), ..Default::default() };
        let width = Card::new(&long, 1.0, 700, &mut none()).unwrap().canvas.size.cx;
        assert!((699..=700).contains(&width));
        assert!(Card::new(&Message::default(), 0.7, 700, &mut none()).unwrap().canvas.size.cx > 0);
    }

    /// Writes pictures to look at: set TROPHYCASE_PICTURES to a folder.
    #[test]
    #[ignore = "writes pictures"]
    fn pictures() {
        let mut icons = Icons::new(std::env::var("TROPHYCASE_ICONS").unwrap_or_default().into());
        for theme in Theme::ALL {
            for (name, message) in [("pop-named", crate::unlocked(50, 5, theme)), ("pop-start", crate::loaded(4, theme))].into_iter().chain(crate::finished(theme).map(|m| ("pop-whole", m))) {
                let mut card = Card::new(&message, 1.0, 2000, &mut icons).unwrap();
                card.fill(message.to);
                card.canvas.write_picture(&format!("{name}-{}", theme.name()));
            }
        }
    }
}
