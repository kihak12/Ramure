//! The icon of the application that the user chose in the settings (guidelines, 13.7 and 9.18): an
//! image of theirs, which the interface fits in its square at every size.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

/// The sizes that the interface draws, in pixels.
pub const SIZES: [u32; 7] = [16, 32, 48, 64, 128, 256, 512];
/// The size given to the windows: the system scales it down for the title bar and the taskbar.
pub const WINDOW_SIZE: u32 = 256;
/// The size of the preview of the settings, drawn twice as fine as it shows.
pub const PREVIEW_SIZE: u32 = 64;
/// The size of the icon of the start page, 62 px, drawn twice as fine as it shows.
pub const MARK_SIZE: u32 = 128;
/// An image file larger than this is refused (9.18).
pub const MAX_FILE: u64 = 20 * 1024 * 1024;

/// One size of the image, as the interface drew it: a PNG, in base64.
#[derive(Clone, Serialize, Deserialize)]
pub struct Drawn {
    pub size: u32,
    pub png: String,
}

/// One size of the image, as it is kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Png {
    pub size: u32,
    pub bytes: Vec<u8>,
}

/// The image as a window takes it: four bytes per pixel, red, green, blue and alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    /// The width and the height.
    pub side: u32,
    pub rgba: Vec<u8>,
}

/// The icon in use, for the interface: the name of the image, its preview in the settings, and
/// the icon of the start page, as PNG data URLs.
#[derive(Debug, PartialEq, Serialize)]
pub struct InUse {
    pub name: String,
    pub preview: String,
    pub mark: String,
}

/// What an icon applied could not reach: on Linux, the launcher, and why.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Applied {
    pub launcher: Option<String>,
}

/// A PNG as a URL that an `<img>` reads.
pub fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

/// The image at every size, in the order of `SIZES`, or what to do when one is missing.
pub fn every_size(images: &[Drawn]) -> Result<Vec<Png>, String> {
    let png = |size| {
        let drawn = images.iter().find(|d| d.size == size).ok_or_else(|| format!("The image could not be prepared at {size} px. Choose it again."))?;
        let bytes = STANDARD.decode(&drawn.png).map_err(|e| format!("The image could not be prepared. Choose it again. ({e})"))?;
        Ok(Png { size, bytes })
    };
    SIZES.into_iter().map(png).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_reads_sizes_that_are_kept() {
        for size in [WINDOW_SIZE, PREVIEW_SIZE, MARK_SIZE] {
            assert!(SIZES.contains(&size), "{size} px is not drawn");
        }
    }

    #[test]
    fn an_image_is_needed_at_every_size() {
        // As the interface sends them, in any order.
        let mut images: Vec<Drawn> = SIZES.iter().rev().map(|&size| Drawn { size, png: STANDARD.encode(size.to_string()) }).collect();
        let kept = every_size(&images).unwrap();
        assert_eq!(kept.iter().map(|png| png.size).collect::<Vec<_>>(), SIZES);
        assert_eq!(kept[0].bytes, b"16");
        images[2].png = "?".into();
        assert!(every_size(&images).unwrap_err().starts_with("The image could not be prepared. Choose it again. ("));
        images.remove(2);
        assert_eq!(every_size(&images), Err("The image could not be prepared at 128 px. Choose it again.".into()));
    }
}
