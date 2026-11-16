use std::cell::RefCell;
use std::sync::LazyLock;

use palette::{FromColor, Hsl, Srgb};
use regex::{Captures, Regex};
use windows_reactor::{Color, EncodedImage, Icon};

#[derive(Clone, Copy)]
pub(super) enum Artwork {
    Processes,
    Performance,
    Activity,
    Services,
    Wsl,
    System,
}

type Cached = Option<(Option<Color>, EncodedImage)>;

thread_local! {
    static CACHE: RefCell<[Cached; 6]> = const { RefCell::new([None, None, None, None, None, None]) };
}

impl Artwork {
    fn source(self) -> &'static str {
        match self {
            Self::Processes => include_str!("../../../../assets/ui/nav-processes-accent.svg"),
            Self::Performance => include_str!("../../../../assets/ui/nav-performance-accent.svg"),
            Self::Activity => include_str!("../../../../assets/ui/nav-activity-accent.svg"),
            Self::Services => include_str!("../../../../assets/ui/nav-services-accent.svg"),
            Self::Wsl => include_str!("../../../../assets/ui/nav-wsl-accent.svg"),
            Self::System => include_str!("../../../../assets/ui/nav-system-accent.svg"),
        }
    }

    fn anchor(self) -> [u8; 3] {
        match self {
            Self::Processes | Self::Services => [0x27, 0x64, 0xe7],
            Self::Performance => [0x00, 0x67, 0xbf],
            Self::Activity => [0x00, 0x78, 0xd4],
            Self::Wsl => [0x00, 0x78, 0xd3],
            Self::System => [0x48, 0x94, 0xfe],
        }
    }

    fn svg(self, accent: Option<Color>) -> String {
        match accent {
            Some(accent) => recolor(
                self.source(),
                self.anchor(),
                accent,
                matches!(self, Self::Wsl),
            ),
            None => self.source().to_owned(),
        }
    }

    pub(super) fn icon(self, accent: Option<Color>) -> Icon {
        CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            let entry = &mut cache[self as usize];

            if entry.as_ref().is_none_or(|(color, _)| *color != accent) {
                let svg = self.svg(accent);
                *entry = Some((accent, EncodedImage::new(svg.into_bytes())));
            }

            Icon::image_svg(entry.as_ref().unwrap().1.clone())
        })
    }
}

fn hsl(rgb: [u8; 3]) -> Hsl {
    Hsl::from_color(Srgb::new(rgb[0], rgb[1], rgb[2]).into_format::<f32>())
}

fn recolor(svg: &str, anchor: [u8; 3], accent: Color, preserve_warm: bool) -> String {
    static HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"#[0-9a-fA-F]{6}\b").unwrap());
    let rotation =
        hsl([accent.r, accent.g, accent.b]).hue.into_degrees() - hsl(anchor).hue.into_degrees();
    HEX.replace_all(svg, |found: &Captures<'_>| {
        let hex = &found[0];
        let rgb = std::array::from_fn(|index| {
            u8::from_str_radix(&hex[1 + index * 2..3 + index * 2], 16).unwrap()
        });

        let mut color = hsl(rgb);

        if color.saturation < 0.001 || (preserve_warm && color.hue.into_positive_degrees() <= 90.0)
        {
            return hex.to_owned();
        }

        color.hue += rotation;
        let rgb: Srgb<u8> = Srgb::from_color(color).into_format();
        format!("#{:02x}{:02x}{:02x}", rgb.red, rgb.green, rgb.blue)
    })
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabling_accent_restores_the_original_artwork() {
        for artwork in [
            Artwork::Processes,
            Artwork::Performance,
            Artwork::Activity,
            Artwork::Services,
            Artwork::Wsl,
            Artwork::System,
        ] {
            assert_eq!(artwork.svg(None), artwork.source());
        }
    }

    #[test]
    fn hue_rotation_preserves_tonal_steps_and_neutral_details() {
        let svg = "<stop stop-color=\"#ff0000\"/><stop stop-color=\"#800000\" stop-opacity=\".4\"/><path fill=\"#808080\"/>";
        assert_eq!(
            recolor(svg, [255, 0, 0], Color::rgb(0, 255, 0), false),
            "<stop stop-color=\"#00ff00\"/><stop stop-color=\"#008000\" stop-opacity=\".4\"/><path fill=\"#808080\"/>"
        );
    }

    #[test]
    fn wsl_beak_keeps_its_warm_colors() {
        let svg = "<path fill=\"#0078d3\"/><path fill=\"#ef8506\"/>";
        let painted = recolor(svg, [0, 0x78, 0xd3], Color::rgb(0, 255, 0), true);
        assert!(painted.ends_with("<path fill=\"#ef8506\"/>"));
        assert!(!painted.contains("#0078d3"));
    }
}
