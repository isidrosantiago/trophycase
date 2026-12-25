//! Trophycase: an achievement tracker for GTA VI on VODKA.
//!
//! It listens to what the game reports to Xbox, keeps the progress in a file
//! of its own, shows a pop-up for each unlock, and has a list of them all. The
//! game's calls go through unchanged.

mod achievements;
mod canvas;
pub mod game;
pub mod hook;
mod icons;
mod log;
mod logos;
mod progress;
mod runs;
mod theme;
