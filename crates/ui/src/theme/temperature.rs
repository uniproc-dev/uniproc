use windows_reactor::Color;

pub struct Temperature;

#[expect(non_upper_case_globals)]
impl Temperature {
    pub const Cool: f64 = 30.0;
    pub const Warm: f64 = 80.0;
    pub const Hot: f64 = 95.0;
    pub const Ink: Color = Color::rgb(0x1A, 0x1A, 0x1A);
    const Yellow: Color = Color::rgb(0xFF, 0xD5, 0x4F);
    const Orange: Color = Color::rgb(0xFF, 0x91, 0x32);
    const Red: Color = Color::rgb(0xEF, 0x44, 0x44);

    pub fn color(value: f64) -> Option<Color> {
        if !value.is_finite() {
            return None;
        }

        let (start, end, ratio) = if value <= Self::Warm {
            (
                Self::Yellow,
                Self::Orange,
                ((value - Self::Cool) / (Self::Warm - Self::Cool)).clamp(0.0, 1.0),
            )
        } else {
            (
                Self::Orange,
                Self::Red,
                ((value - Self::Warm) / (Self::Hot - Self::Warm)).clamp(0.0, 1.0),
            )
        };

        let mix =
            |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * ratio).round() as u8;

        Some(Color::rgb(
            mix(start.r, end.r),
            mix(start.g, end.g),
            mix(start.b, end.b),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_scale_clamps_extremes_and_rejects_missing_numbers() {
        assert_eq!(
            Temperature::color(-100.0),
            Temperature::color(Temperature::Cool)
        );
        assert_eq!(
            Temperature::color(1000.0),
            Temperature::color(Temperature::Hot)
        );
        assert_eq!(Temperature::color(f64::NAN), None);
        assert_ne!(Temperature::color(60.0), Temperature::color(80.0));
        assert_ne!(Temperature::color(80.0), Temperature::color(95.0));
    }
}
