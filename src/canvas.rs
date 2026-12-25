//! Drawing for see-through windows.
//!
//! Shapes are worked out per pixel from their distance, for smooth edges;
//! Windows only draws the letters. Everything is measured in units: `unit`
//! pixels each, so one design fits every resolution.

use std::f32::consts::{PI, TAU};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateFontW, DIB_RGB_COLORS,
    DT_CALCRECT, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FW_NORMAL,
    FW_SEMIBOLD, GdiFlush, HBITMAP, HDC, HGDIOBJ, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
pub use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT};
use windows_sys::w;

use crate::icons::Icon;
use crate::logos::{self, Logo};

pub type Color = [f32; 3];
/// Left, top, right, bottom.
pub type Area = [f32; 4];
pub type Point = [f32; 2];

pub const WHITE: Color = rgb(255, 255, 255);
pub const BLACK: Color = rgb(0, 0, 0);

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// Letters: the height in units, and heavy or not.
#[derive(Clone, Copy)]
pub struct Font(pub f32, pub bool);

impl Font {
    /// Draws or measures one line.
    ///
    /// # Safety
    /// `dc` is a device context of ours.
    unsafe fn write(self, dc: HDC, unit: f32, text: &str, place: &mut RECT, how: u32) {
        // Ended by a 0, so it is real memory even when empty: Windows reads it.
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let size = (self.0 * unit).round() as i32;
        let weight = if self.1 { FW_SEMIBOLD } else { FW_NORMAL } as i32;
        let smooth = ANTIALIASED_QUALITY as u32;
        // SAFETY: the caller's device context; the font is freed.
        unsafe {
            let font = CreateFontW(-size, 0, 0, 0, weight, 0, 0, 0, 0, 0, 0, smooth, 0, w!("Segoe UI"));
            let old = SelectObject(dc, font);
            DrawTextW(dc, text.as_ptr(), -1, place, how | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dc, old);
            DeleteObject(font);
        }
    }

    /// The width of a line, in units.
    pub fn width(self, text: &str, unit: f32) -> f32 {
        let mut need = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: a device context of our own, freed.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            self.write(dc, unit, text, &mut need, DT_CALCRECT);
            DeleteDC(dc);
        }
        need.right as f32 / unit
    }
}

pub struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    /// `size.cx * size.cy` pixels of the bitmap.
    bits: *mut [u8; 4],
    pub size: SIZE,
    unit: f32,
    /// Red, green, blue and alpha, the colors multiplied by the alpha.
    pub paint: Vec<[f32; 4]>,
}

impl Canvas {
    /// Clear, `size` pixels large. None if Windows refuses.
    pub fn new(size: SIZE, unit: f32) -> Option<Canvas> {
        if size.cx <= 0 || size.cy <= 0 {
            return None;
        }
        // SAFETY: plain calls; the canvas frees what it holds when dropped.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let paint = vec![[0.0; 4]; size.cx as usize * size.cy as usize];
            let mut canvas = Canvas { dc, bitmap: null_mut(), old: null_mut(), bits: null_mut(), size, unit, paint };
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.cx,
                biHeight: -size.cy, // the top row first
                biPlanes: 1,
                biBitCount: 32,
                ..std::mem::zeroed()
            };
            let mut bits = null_mut();
            canvas.bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if canvas.bitmap.is_null() || bits.is_null() {
                return None;
            }
            canvas.bits = bits.cast();
            canvas.old = SelectObject(dc, canvas.bitmap);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00ff_ffff);
            Some(canvas)
        }
    }

    /// Paints the shape whose edge is `distance` units from a point (less than
    /// 0 inside). `area` holds all of it.
    pub fn shape(&mut self, area: Area, color: Color, alpha: f32, distance: impl Fn(Point) -> f32) {
        self.fill(area, |_, _| (color, alpha), distance);
    }

    /// The same with a color and alpha for each pixel.
    fn fill(&mut self, area: Area, look: impl Fn(i32, i32) -> (Color, f32), distance: impl Fn(Point) -> f32) {
        let (width, unit) = (self.size.cx, self.unit);
        let [left, top, right, bottom] = area.map(|v| v * unit);
        let columns = (left.floor() as i32 - 1).max(0)..(right.ceil() as i32 + 1).min(width);
        for y in (top.floor() as i32 - 1).max(0)..(bottom.ceil() as i32 + 1).min(self.size.cy) {
            for x in columns.clone() {
                let away = distance([(x as f32 + 0.5) / unit, (y as f32 + 0.5) / unit]);
                let cover = (0.5 - away * unit).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let (color, alpha) = look(x, y);
                    over(&mut self.paint[(y * width + x) as usize], color, alpha * cover);
                }
            }
        }
    }

    pub fn round_box(&mut self, area: Area, corner: f32, color: Color, alpha: f32) {
        self.shape(area, color, alpha, to_box(area, corner));
    }

    /// A box with round corners that goes from one color at the top to another.
    pub fn shaded_box(&mut self, area: Area, corner: f32, [high, low]: [Color; 2], alpha: f32) {
        let (top, all) = (area[1] * self.unit, (area[3] - area[1]) * self.unit);
        let look = |_, y: i32| {
            let down = ((y as f32 - top) / all).clamp(0.0, 1.0);
            ([0, 1, 2].map(|i| high[i] + (low[i] - high[i]) * down), alpha)
        };
        self.fill(area, look, to_box(area, corner));
    }

    /// A picture with round corners, its left top at `place`. `faint` takes
    /// the color away, for what is not started.
    pub fn icon(&mut self, place: Point, icon: &Icon, corner: f32, faint: bool) {
        let [left, top] = place.map(|v| (v * self.unit).round() as i32);
        let last = icon.side - 1;
        let look = |x: i32, y: i32| {
            let (x, y) = ((x - left).clamp(0, last), (y - top).clamp(0, last));
            let [b, g, r, a] = icon.pixels[(y * icon.side + x) as usize].map(|v| f32::from(v) / 255.0);
            // It is multiplied by the alpha again when painted.
            let color = [r, g, b].map(|v| if a > 0.0 { v / a } else { 0.0 });
            let grey = (color[0] * 0.3 + color[1] * 0.59 + color[2] * 0.11) * 0.8;
            (if faint { [grey; 3] } else { color }, a)
        };
        let area = [left, top, left + icon.side, top + icon.side].map(|v| v as f32 / self.unit);
        self.fill(area, look, to_box(area, corner));
    }

    /// The whole canvas as the panel at the right of the screen, a little
    /// clearer towards the game.
    pub fn panel(&mut self, color: Color) {
        let (width, edge) = (self.size.cx as usize, 90.0 * self.unit);
        for (i, under) in self.paint.iter_mut().enumerate() {
            over(under, color, 0.86 + 0.11 * ((i % width) as f32 / edge).min(1.0));
        }
    }

    /// A ring filled clockwise from the top, `full` from 0 to 1, with round ends.
    pub fn ring(&mut self, middle: Point, radius: f32, width: f32, full: f32, color: Color) {
        if full <= 0.0 {
            return;
        }
        let end = full.min(1.0) * TAU;
        self.shape(around(middle, radius + width), color, 1.0, |p| {
            let v = [p[0] - middle[0], p[1] - middle[1]];
            let to_middle = if v[0].atan2(-v[1]).rem_euclid(TAU) <= end {
                (length(v) - radius).abs()
            } else {
                let to = |angle: f32| length([v[0] - radius * angle.sin(), v[1] + radius * angle.cos()]);
                to(0.0).min(to(end))
            };
            to_middle - width / 2.0
        });
    }

    pub fn disc(&mut self, middle: Point, radius: f32, color: Color) {
        self.shape(around(middle, radius), color, 1.0, |p| length([p[0] - middle[0], p[1] - middle[1]]) - radius);
    }

    /// Straight lines with round ends, given on a field of 24 by 24 that is
    /// drawn `size` large.
    pub fn lines(&mut self, middle: Point, size: f32, lines: &[[Point; 2]], width: f32, color: Color) {
        let scale = size / 24.0;
        let place = |p: Point| [(p[0] - 12.0) * scale + middle[0], (p[1] - 12.0) * scale + middle[1]];
        let lines: Vec<_> = lines.iter().map(|&[a, b]| [place(a), place(b)]).collect();
        self.shape(around(middle, size / 2.0), color, 1.0, |p| {
            lines.iter().map(|&[a, b]| to_line(p, a, b)).fold(f32::MAX, f32::min) - width * scale / 2.0
        });
    }

    /// A lock, for what is still secret.
    pub fn lock(&mut self, middle: Point, size: f32, color: Color) {
        let arch = |i: i32| {
            let angle = PI + PI * i as f32 / 8.0;
            [12.0 + 3.5 * angle.cos(), 8.0 + 3.5 * angle.sin()]
        };
        let rest = [
            [[8.5, 8.0], [8.5, 11.0]],
            [[15.5, 8.0], [15.5, 11.0]],
            [[6.0, 11.0], [18.0, 11.0]],
            [[18.0, 11.0], [18.0, 19.5]],
            [[18.0, 19.5], [6.0, 19.5]],
            [[6.0, 19.5], [6.0, 11.0]],
        ];
        let lines: Vec<_> = (0..8).map(|i| [arch(i), arch(i + 1)]).chain(rest).collect();
        self.lines(middle, size, &lines, 1.7, color);
    }

    /// The cup that stands for achievements.
    pub fn cup(&mut self, middle: Point, size: f32, color: Color) {
        self.lines(middle, size, &cup(), 1.8, color);
    }

    /// A solid cup of shining metal, for the grades of trophies.
    pub fn trophy(&mut self, middle: Point, size: f32, color: Color) {
        let (scale, unit) = (size / 24.0, self.unit);
        let shine = |x: i32, _| {
            let across = ((x as f32 + 0.5) / unit - middle[0]) / (5.2 * scale);
            let near = |at: f32, wide: f32| (-((across - at) / wide).powi(2)).exp();
            let (light, white) = (0.72 + 0.4 * near(-0.35, 0.45) + 0.2 * near(0.75, 0.2), 0.45 * near(-0.35, 0.22));
            (color.map(|v| (v * light).min(1.0) * (1.0 - white) + white), 1.0)
        };
        let handles: Vec<_> = cup().into_iter().filter(|line| line.iter().all(|p| (p[0] - 12.0).abs() >= 5.0 && p[1] >= 5.0 && p[1] <= 10.0)).collect();
        let foot = to_box([7.6, 20.0, 16.4, 22.2], 0.6);
        self.fill(around(middle, size / 2.0), shine, |p| {
            let p = [0, 1].map(|i| (p[i] - middle[i]) / scale + 12.0);
            let (x, y) = ((p[0] - 12.0).abs(), p[1]);
            let bowl = (x - 5.2 * (1.0 - ((y - 2.0) / 13.5).clamp(0.0, 1.0).powf(2.4)).sqrt()).max(2.0 - y).max(y - 15.5);
            let stem = (x - 0.9 - 3.2 * ((y - 15.0) / 5.5).clamp(0.0, 1.0).powi(3)).max(14.0 - y).max(y - 20.5);
            let handle = handles.iter().map(|&[a, b]| to_line(p, a, b)).fold(f32::MAX, f32::min) - 0.75;
            bowl.min(stem).min(handle).min(foot(p)) * scale
        });
    }

    /// Our own logo, `size` large, its left top at `place`.
    pub fn own_logo(&mut self, place: Point, size: f32) {
        self.icon(place, &logos::own((size * self.unit).round() as i32), 0.0, false);
    }

    /// A logo, `size` large.
    pub fn logo(&mut self, middle: Point, size: f32, logo: Logo) {
        let scale = size / 24.0;
        for &(color, shape) in logo {
            self.shape(around(middle, size / 2.0), color, 1.0, |p| {
                let p = [0, 1].map(|i| (p[i] - middle[i]) / scale + 12.0);
                let (mut near, mut inside) = (f32::MAX, false);
                for line in shape {
                    for (i, &a) in line.iter().enumerate() {
                        let b = line[(i + 1) % line.len()];
                        near = near.min(to_line(p, a, b));
                        // Inside if a line to the right crosses an odd number of edges.
                        let crosses = (a[1] > p[1]) != (b[1] > p[1]);
                        inside ^= crosses && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                    }
                }
                if inside { -near * scale } else { near * scale }
            });
        }
    }

    /// The sign for Gamerscore: a G cut out of a white disc.
    pub fn gamerscore(&mut self, middle: Point, size: f32, back: Color) {
        self.disc(middle, size / 2.0, WHITE);
        self.text("G", Font(size * 0.7, true), back, around(middle, size), DT_CENTER);
    }

    /// A button of a controller, with a letter.
    pub fn button(&mut self, middle: Point, size: f32, letter: &str, color: Color) {
        self.disc(middle, size / 2.0, color);
        self.text(letter, Font(size * 0.66, true), WHITE, around(middle, size / 2.0), DT_CENTER);
    }

    /// The cross of the PlayStation's controller.
    pub fn cross_button(&mut self, middle: Point, size: f32, back: Color) {
        self.disc(middle, size / 2.0, back);
        let lines = [[[7.5, 7.5], [16.5, 16.5]], [[16.5, 7.5], [7.5, 16.5]]];
        self.lines(middle, size, &lines, 2.0, rgb(0x8F, 0xB4, 0xF0));
    }

    /// Its circle.
    pub fn circle_button(&mut self, middle: Point, size: f32, back: Color) {
        self.disc(middle, size / 2.0, back);
        self.ring(middle, size * 0.23, size / 12.0, 1.0, rgb(0xF0, 0x7C, 0x86));
    }

    /// The D-pad, with up and down lit.
    pub fn up_down(&mut self, middle: Point, size: f32, dark: Color, lit: Color) {
        let ([x, y], half, arm) = (middle, size / 2.0, size / 6.0);
        self.round_box([x - half, y - arm, x + half, y + arm], 1.5, dark, 1.0);
        self.round_box([x - arm, y - half, x + arm, y + half], 1.5, lit, 1.0);
        self.round_box([x - arm, y - arm, x + arm, y + arm], 0.0, dark, 1.0);
    }

    /// A gear, for the settings.
    pub fn gear(&mut self, middle: Point, size: f32, color: Color) {
        let radius = size / 2.0;
        self.shape(around(middle, radius), color, 1.0, |p| {
            let v = [p[0] - middle[0], p[1] - middle[1]];
            // Eight teeth, all like the one at the right.
            let turn = (v[1].atan2(v[0]) + PI / 8.0).rem_euclid(PI / 4.0) - PI / 8.0;
            let (along, across) = (length(v) * turn.cos(), length(v) * turn.sin());
            let tooth = (along - radius).max(across.abs() - radius * 0.2).max(-along);
            tooth.min(length(v) - radius * 0.76).max(radius * 0.36 - length(v))
        });
    }

    /// One line of text in the middle of the area's height, cut off with dots
    /// if it is too long.
    pub fn text(&mut self, text: &str, font: Font, color: Color, area: Area, side: u32) {
        let [left, top, right, bottom] = area.map(|v| (v * self.unit).round() as i32);
        let (left, top) = (left.max(0), top.max(0));
        let (right, bottom) = (right.min(self.size.cx), bottom.min(self.size.cy));
        if left >= right || top >= bottom {
            return;
        }
        let width = self.size.cx as usize;
        let rows = (top as usize..bottom as usize).map(|y| y * width + left as usize..y * width + right as usize);
        // White on black: how bright a pixel is, is how much it is covered.
        for row in rows.clone() {
            self.pixels()[row].fill([0; 4]);
        }
        let mut place = RECT { left, top, right, bottom };
        // SAFETY: our own device context.
        unsafe {
            font.write(self.dc, self.unit, text, &mut place, side | DT_VCENTER | DT_END_ELLIPSIS);
            GdiFlush();
        }
        for i in rows.flatten() {
            let covered = self.pixels()[i][1];
            if covered > 0 {
                over(&mut self.paint[i], color, f32::from(covered) / 255.0);
            }
        }
    }

    /// Puts what was painted in the bitmap, ready for a layered window.
    pub fn finish(&mut self) -> HDC {
        let paint = std::mem::take(&mut self.paint);
        let byte = |v: f32| (v * 255.0 + 0.5) as u8;
        for (pixel, c) in self.pixels().iter_mut().zip(&paint) {
            *pixel = [byte(c[2]), byte(c[1]), byte(c[0]), byte(c[3])];
        }
        self.paint = paint;
        self.dc
    }

    pub fn pixels(&mut self) -> &mut [[u8; 4]] {
        // SAFETY: the bitmap's own memory, which lives as long as the canvas.
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.size.cx * self.size.cy) as usize) }
    }

    /// For looking at in tests: the size, then blue, green, red and alpha.
    #[cfg(test)]
    pub fn write_picture(&mut self, name: &str) {
        let dir = std::path::PathBuf::from(std::env::var("TROPHYCASE_PICTURES").expect("a folder"));
        self.finish();
        let mut file = format!("{} {}\n", self.size.cx, self.size.cy).into_bytes();
        file.extend(self.pixels().iter().flatten());
        std::fs::write(dir.join(format!("{name}.bgra")), file).unwrap();
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: made in `new`; null is ignored.
        unsafe {
            if !self.old.is_null() {
                SelectObject(self.dc, self.old);
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn around(middle: Point, radius: f32) -> Area {
    [middle[0] - radius, middle[1] - radius, middle[0] + radius, middle[1] + radius]
}

/// The distance to a box with round corners.
fn to_box(area: Area, corner: f32) -> impl Fn(Point) -> f32 {
    let [left, top, right, bottom] = area;
    let (middle, half) = ([(left + right) / 2.0, (top + bottom) / 2.0], [(right - left) / 2.0, (bottom - top) / 2.0]);
    move |p| {
        let q = [0, 1].map(|i| (p[i] - middle[i]).abs() - half[i] + corner);
        length(q.map(|v| v.max(0.0))) + q[0].max(q[1]).min(0.0) - corner
    }
}

fn length(v: Point) -> f32 {
    v[0].hypot(v[1])
}

/// Paints a color over what is there.
fn over(under: &mut [f32; 4], color: Color, alpha: f32) {
    let source = [color[0], color[1], color[2], 1.0];
    for (u, s) in under.iter_mut().zip(source) {
        *u = s * alpha + *u * (1.0 - alpha);
    }
}

/// The distance from `p` to the line from `a` to `b`.
fn to_line(p: Point, a: Point, b: Point) -> f32 {
    let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let along = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1])).clamp(0.0, 1.0);
    length([ap[0] - ab[0] * along, ap[1] - ab[1] * along])
}

fn cup() -> Vec<[Point; 2]> {
    let bend = |x: f32, y: f32, r: f32, from: f32, to: f32| {
        (0..=8).map(move |i| {
            let angle = from + (to - from) * i as f32 / 8.0;
            [x + r * angle.cos(), y + r * angle.sin()]
        })
    };
    let bowl: Vec<Point> =
        [[7.0, 10.0], [7.0, 3.0], [17.0, 3.0]].into_iter().chain(bend(12.0, 10.0, 5.0, 0.0, PI)).collect();
    let left: Vec<Point> = [[7.0, 5.0], [3.5, 5.0]].into_iter().chain(bend(7.0, 6.5, 3.5, PI, PI / 2.0)).collect();
    let right: Vec<Point> = left.iter().map(|&[x, y]| [24.0 - x, y]).collect();
    let foot = [[[12.0, 15.0], [12.0, 19.0]], [[9.5, 19.0], [14.5, 19.0]], [[8.0, 21.0], [16.0, 21.0]]];
    [bowl, left, right].iter().flat_map(|line| line.windows(2).map(|w| [w[0], w[1]])).chain(foot).collect()
}
