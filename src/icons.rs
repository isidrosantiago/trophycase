//! The pictures of the achievements, from files the player puts in the mod's
//! `icons` folder: 50.png for ID 50. The mod brings none, as they are Rockstar's.

use std::collections::HashMap;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::rc::Rc;

use windows_sys::Win32::Graphics::GdiPlus::{
    GdipCreateBitmapFromFile, GdipCreateBitmapFromScan0, GdipDeleteGraphics, GdipDisposeImage, GdipDrawImageRectRectI,
    GdipGetImageGraphicsContext, GdipGetImageHeight, GdipGetImageWidth, GdipSetInterpolationMode, GdipSetPixelOffsetMode,
    GdiplusStartup, GdiplusStartupInput, InterpolationModeHighQualityBicubic, PixelOffsetModeHighQuality, UnitPixel,
};

/// 32 bits a pixel, the colors multiplied by the alpha.
const PREMULTIPLIED: i32 = 0x000E_200B;

/// A square picture.
pub struct Icon {
    pub side: i32,
    /// Blue, green, red and alpha, the colors multiplied by the alpha.
    pub pixels: Vec<[u8; 4]>,
}

/// Used by one thread.
pub struct Icons {
    dir: PathBuf,
    ready: bool,
    /// By ID, side in pixels and part shown. None: there is no usable file.
    seen: HashMap<(u32, i32, u32), Option<Rc<Icon>>>,
}

impl Icons {
    pub fn new(dir: PathBuf) -> Icons {
        Icons { dir, ready: false, seen: HashMap::new() }
    }

    /// Lets it look again for files that were not there.
    pub fn look_again(&mut self) {
        self.seen.retain(|_, icon| icon.is_some());
    }

    /// The middle `percent` of the picture, `side` pixels large.
    pub fn get(&mut self, id: u32, side: i32, percent: u32) -> Option<Rc<Icon>> {
        let key = (id, side, percent);
        if !self.seen.contains_key(&key) {
            let icon = self.load(id, side, percent).map(Rc::new);
            self.seen.insert(key, icon);
        }
        self.seen[&key].clone()
    }

    fn load(&mut self, id: u32, side: i32, percent: u32) -> Option<Icon> {
        let path = ["png", "jpg"].map(|end| self.dir.join(format!("{id}.{end}"))).into_iter().find(|p| p.is_file())?;
        if side <= 0 {
            return None;
        }
        if !self.ready {
            let mut token = 0;
            // SAFETY: a plain call. It stays on as long as the game runs.
            self.ready = unsafe {
                let mut input: GdiplusStartupInput = std::mem::zeroed();
                input.GdiplusVersion = 1;
                GdiplusStartup(&mut token, &input, null_mut()) == 0
            };
        }
        if self.ready { read(&path, side, percent) } else { None }
    }
}

fn read(path: &Path, side: i32, percent: u32) -> Option<Icon> {
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut pixels = vec![[0u8; 4]; side as usize * side as usize];
    let (mut from, mut to, mut pen) = (null_mut(), null_mut(), null_mut());
    let (mut width, mut height) = (0, 0);
    // SAFETY: our own buffers, which outlive the objects freed here; each call
    // is made only if the ones before it worked.
    let drawn = unsafe {
        let ready = GdipCreateBitmapFromFile(name.as_ptr(), &mut from) == 0
            && GdipGetImageWidth(from.cast(), &mut width) == 0
            && GdipGetImageHeight(from.cast(), &mut height) == 0
            && GdipCreateBitmapFromScan0(side, side, side * 4, PREMULTIPLIED, pixels.as_mut_ptr().cast(), &mut to) == 0
            && GdipGetImageGraphicsContext(to.cast(), &mut pen) == 0;
        let drawn = ready && {
            GdipSetInterpolationMode(pen, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(pen, PixelOffsetModeHighQuality);
            let part = (u64::from(width.min(height)) * u64::from(percent) / 100).max(1) as i32;
            let (x, y) = ((width as i32 - part) / 2, (height as i32 - part) / 2);
            let image = from.cast();
            GdipDrawImageRectRectI(pen, image, 0, 0, side, side, x, y, part, part, UnitPixel, null(), 0, null_mut()) == 0
        };
        if !pen.is_null() {
            GdipDeleteGraphics(pen);
        }
        for image in [to, from] {
            if !image.is_null() {
                GdipDisposeImage(image.cast());
            }
        }
        drawn
    };
    drawn.then_some(Icon { side, pixels })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_come_from_the_folder() {
        let dir = std::env::temp_dir().join(format!("trophycase-icons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("7.png"), b"not a picture").unwrap();
        let mut icons = Icons::new(dir.clone());
        assert!(icons.get(50, 40, 100).is_none() && icons.get(7, 40, 100).is_none());
        // 2 by 2 pixels: red and green, blue and white below.
        std::fs::write(dir.join("50.png"), include_bytes!("../tests/four.png")).unwrap();
        assert!(icons.get(50, 40, 100).is_none(), "it looks once");
        icons.look_again();
        let icon = icons.get(50, 40, 100).unwrap();
        let at = |x: usize, y: usize| icon.pixels[y * 40 + x];
        assert_eq!((icon.side, icon.pixels.len()), (40, 1600));
        assert!(at(12, 12)[2] > 150 && at(12, 12)[1] < 90, "red: {:?}", at(12, 12));
        assert!(at(12, 28)[0] > 150 && at(12, 28)[2] < 90, "blue: {:?}", at(12, 28));
        assert!(icons.get(50, 0, 100).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
