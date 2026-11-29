use windows_core::PCWSTR;

use crate::ICON_SIZE;
use crate::bindings::{DestroyIcon, HICON, PrivateExtractIconsW};

use super::bitmap::{RgbaImage, hicon_to_rgba};

pub fn extract_icon_rgba(path: &str) -> Option<RgbaImage> {
    unsafe {
        let path_wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut icon = HICON::default();
        let count = PrivateExtractIconsW(
            PCWSTR(path_wide.as_ptr()),
            0,
            ICON_SIZE,
            ICON_SIZE,
            Some(&mut icon),
            None,
            1,
            0,
        );

        if icon.0.is_null() {
            return None;
        }

        let img = (count == 1).then(|| hicon_to_rgba(icon)).flatten();
        let _ = DestroyIcon(icon);
        img
    }
}

pub fn has_own_icon(exe_path: &str) -> bool {
    let path: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();
    let count = unsafe { PrivateExtractIconsW(PCWSTR(path.as_ptr()), 0, 0, 0, None, None, 0, 0) };

    count != u32::MAX && count > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPLORER: &str = r"C:\Windows\explorer.exe";

    #[test]
    fn an_executable_with_an_icon_gives_a_visible_image() {
        assert!(has_own_icon(EXPLORER));
        let image = extract_icon_rgba(EXPLORER).expect("explorer has an icon");

        assert!(image.width > 0 && image.height > 0);
        assert_eq!(
            image.pixels.len(),
            (image.width * image.height * 4) as usize
        );
        assert!(
            image.pixels.chunks_exact(4).any(|pixel| pixel[3] > 0),
            "all transparent"
        );
    }

    #[test]
    fn a_file_without_an_icon_gives_none() {
        let path = r"C:\Windows\System32\drivers\etc\hosts";
        assert!(!has_own_icon(path));
        assert!(extract_icon_rgba(path).is_none());
    }

    #[test]
    fn a_verbatim_executable_path_extracts_the_same_icon() {
        let verbatim = format!(r"\\?\{EXPLORER}");
        assert!(has_own_icon(&verbatim));
        let ordinary = extract_icon_rgba(EXPLORER).unwrap();
        let extended = extract_icon_rgba(&verbatim).unwrap();

        assert_eq!(
            (extended.width, extended.height),
            (ordinary.width, ordinary.height)
        );
        assert_eq!(extended.pixels, ordinary.pixels);
    }

    #[test]
    fn a_missing_file_is_not_an_icon_resource() {
        let path = r"C:\Windows\System32\_uniproc_no_icon_resource_.exe";

        assert!(!has_own_icon(path));
        assert!(extract_icon_rgba(path).is_none());
    }
}
