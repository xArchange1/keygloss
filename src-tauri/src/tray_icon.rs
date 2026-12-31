//! Tray icons that show the current layout: its flag, or its language code on a badge.

use keygloss_core::settings::TrayLayoutStyle;
use tauri::image::Image;
use tauri::include_image;

/// A–Z in cells of `CELL_W` pixels; only the alpha channel is used.
const LETTERS: Image<'_> = include_image!("icons/tray/letters.png");
const CELL_W: usize = 14;
/// Top left corner of the first letter on the badge.
const LETTERS_AT: (usize, usize) = (2, 6);
const INK: [u8; 3] = [0x17, 0x18, 0x19];

/// The icon for a two-letter language code. A language without a flag gets its letters; `None`
/// if the code is not two letters.
pub fn layout_icon(lang: &str, style: TrayLayoutStyle) -> Option<Image<'static>> {
    match style {
        TrayLayoutStyle::Flag => flag(lang).or_else(|| letters(lang)),
        TrayLayoutStyle::Letters => letters(lang),
    }
}

fn flag(lang: &str) -> Option<Image<'static>> {
    Some(match lang {
        "en" => include_image!("icons/tray/en.png"),
        "ru" => include_image!("icons/tray/ru.png"),
        "de" => include_image!("icons/tray/de.png"),
        "fr" => include_image!("icons/tray/fr.png"),
        "es" => include_image!("icons/tray/es.png"),
        _ => return None,
    })
}

fn letters(lang: &str) -> Option<Image<'static>> {
    let code = lang.as_bytes();
    if code.len() != 2 || !code.iter().all(u8::is_ascii_lowercase) {
        return None;
    }
    let badge = include_image!("icons/tray/badge.png");
    let (width, height) = (badge.width() as usize, LETTERS.height() as usize);
    let mut rgba = badge.rgba().to_vec();
    for (n, c) in code.iter().enumerate() {
        let cell = usize::from(c - b'a') * CELL_W;
        for y in 0..height {
            for x in 0..CELL_W {
                let alpha = u16::from(LETTERS.rgba()[(y * LETTERS.width() as usize + cell + x) * 4 + 3]);
                let at = ((LETTERS_AT.1 + y) * width + LETTERS_AT.0 + n * CELL_W + x) * 4;
                for (out, ink) in rgba[at..at + 3].iter_mut().zip(INK) {
                    *out = ((u16::from(*out) * (255 - alpha) + u16::from(ink) * alpha) / 255) as u8;
                }
            }
        }
    }
    Some(Image::new_owned(rgba, badge.width(), badge.height()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_gets_an_icon() {
        let rgba = |lang, style| layout_icon(lang, style).map(|i| i.rgba().to_vec());
        for lang in ["en", "ru", "de", "fr", "es"] {
            assert_ne!(rgba(lang, TrayLayoutStyle::Flag), rgba(lang, TrayLayoutStyle::Letters), "{lang}");
        }
        // No flag: letters.
        assert!(rgba("uk", TrayLayoutStyle::Flag).is_some());
        assert_eq!(rgba("uk", TrayLayoutStyle::Flag), rgba("uk", TrayLayoutStyle::Letters));
        // The last cell of the letter sheet, and a code that is not two letters.
        assert!(rgba("zz", TrayLayoutStyle::Letters).is_some());
        assert!(rgba("", TrayLayoutStyle::Flag).is_none());
    }
}
