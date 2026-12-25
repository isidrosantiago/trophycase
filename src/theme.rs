//! How the list and the pop-up look, and the words they use.

use crate::achievements::TOTAL;
use crate::canvas::{BLACK, Color, WHITE, rgb};
use crate::logos::{self, Logo};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Trophycase,
    PlayStation,
    Xbox,
}

pub struct Look {
    pub back: Color,
    /// The same at the bottom of the list.
    pub low: Color,
    /// Behind each row, if rows have their own boxes.
    pub card: Option<Color>,
    /// What is not filled yet of a ring or a bar.
    pub track: Color,
    /// Fills rings, bars and ticks.
    pub accent: Color,
    /// The same for letters, bright enough to read.
    pub title: Color,
    /// The tick on the accent.
    pub tick: Color,
    pub grey: Color,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Trophycase, Theme::PlayStation, Theme::Xbox];

    /// PlayStation has the colors of the trophy screens of the PS5, Xbox those of
    /// the achievements in the guide of the console, both measured on screenshots.
    pub fn look(self) -> Look {
        match self {
            Theme::Trophycase => Look {
                back: BLACK,
                low: BLACK,
                card: None,
                track: rgb(70, 70, 70),
                accent: WHITE,
                title: WHITE,
                tick: BLACK,
                grey: rgb(184, 184, 184),
            },
            Theme::PlayStation => Look {
                back: rgb(0x16, 0x19, 0x1E),
                low: rgb(0x26, 0x2A, 0x2D),
                card: Some(rgb(0x0C, 0x0D, 0x12)),
                track: rgb(0x3A, 0x3B, 0x3F),
                accent: rgb(230, 230, 232),
                title: rgb(200, 201, 204),
                tick: rgb(0x16, 0x19, 0x1E),
                grey: rgb(172, 173, 177),
            },
            Theme::Xbox => Look {
                back: rgb(0x1F, 0x1F, 0x1F),
                low: rgb(0x1F, 0x1F, 0x1F),
                card: None,
                track: rgb(0x0C, 0x43, 0x0C),
                accent: rgb(0x00, 0x86, 0x03),
                title: WHITE,
                tick: WHITE,
                grey: rgb(200, 200, 200),
            },
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Theme::Trophycase => "Trophycase",
            Theme::PlayStation => "PlayStation",
            Theme::Xbox => "Xbox",
        }
    }

    /// None: our own, which is a picture.
    pub fn logo(self) -> Option<Logo> {
        match self {
            Theme::Trophycase => None,
            Theme::PlayStation => Some(logos::PLAYSTATION),
            Theme::Xbox => Some(logos::XBOX),
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Theme::Trophycase => "Black and white, with Gamerscore",
            Theme::PlayStation => "As on the PS5, with trophies from bronze to platinum",
            Theme::Xbox => "As in the Xbox guide, with Gamerscore",
        }
    }

    pub fn from_name(name: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|t| t.name().eq_ignore_ascii_case(name))
    }

    /// Trophycase's own look has only straight corners.
    pub fn is_square(self) -> bool {
        self == Theme::Trophycase
    }

    /// How round a corner is that others draw this round.
    pub fn corner(self, round: f32) -> f32 {
        if self.is_square() { 0.0 } else { round }
    }

    /// Bronze, silver and gold instead of Gamerscore.
    pub fn has_grades(self) -> bool {
        self == Theme::PlayStation
    }

    pub fn done(self) -> &'static str {
        if self.has_grades() { "earned" } else { "unlocked" }
    }

    /// The name and goal of the one for having all others. The game does not
    /// report it: the consoles give it themselves.
    pub fn whole(self) -> Option<(&'static str, &'static str)> {
        match self {
            Theme::Trophycase => None,
            Theme::PlayStation => Some(("Vice Got a Price!", "Earn all other trophies")),
            Theme::Xbox => Some(("Mythic achievement", "Unlock all 54 achievements in the original game")),
        }
    }

    /// How many there are to get. The platinum is a trophy like the others;
    /// the Xbox does not count its Mythic one.
    pub fn total(self) -> usize {
        TOTAL + usize::from(self.has_grades())
    }

    /// For `count` secrets.
    pub fn secret(self, count: usize) -> String {
        match (self.has_grades(), count) {
            (true, 1) => "Hidden trophy".into(),
            (true, _) => format!("Hidden trophies: {count}"),
            (false, 1) => "Secret achievement".into(),
            (false, _) => format!("Secret achievements: {count}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    Bronze,
    Silver,
    Gold,
    /// Only for having all others.
    Platinum,
}

impl Grade {
    pub const ALL: [Grade; 4] = [Grade::Platinum, Grade::Gold, Grade::Silver, Grade::Bronze];

    /// The grades follow the Gamerscore: this gives the same as the list of
    /// trophies on GTA Wiki for all 54.
    pub fn of(gamerscore: u32) -> Grade {
        match gamerscore {
            50.. => Grade::Gold,
            30.. => Grade::Silver,
            _ => Grade::Bronze,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Grade::Bronze => "Bronze",
            Grade::Silver => "Silver",
            Grade::Gold => "Gold",
            Grade::Platinum => "Platinum",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Grade::Bronze => rgb(196, 116, 92),
            Grade::Silver => rgb(166, 172, 178),
            Grade::Gold => rgb(214, 158, 62),
            Grade::Platinum => rgb(150, 192, 226),
        }
    }

    /// What it counts for in the progress of the whole set.
    pub fn points(self) -> u32 {
        match self {
            Grade::Bronze => 15,
            Grade::Silver => 30,
            Grade::Gold => 90,
            // It comes by itself when the progress is 100%.
            Grade::Platinum => 0,
        }
    }
}
