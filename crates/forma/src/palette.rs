//! Material 3 tonal palettes and color schemes.
//!
//! A [`TonalPalette`] is an HCT hue/chroma pair; each tone is gamut-mapped by
//! [`crate::color`], so high chroma values simply resolve to the most vivid
//! in-gamut color at the requested tone. [`ColorScheme`] follows the baseline
//! Material 3 role/tone assignments for light and dark themes.

use crate::color::{Hct, argb_from_hct};

/// A tonal palette defined by hue and chroma.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TonalPalette {
    pub hue: f32,
    pub chroma: f32,
}

impl TonalPalette {
    pub const fn new(hue: f32, chroma: f32) -> Self {
        Self { hue, chroma }
    }

    /// Returns the palette color at a CIE L* tone (0..100).
    pub fn tone(&self, tone: f32) -> u32 {
        argb_from_hct(self.hue, self.chroma, tone)
    }
}

/// Material 3 color roles used by the Forma shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColorScheme {
    pub primary: u32,
    pub on_primary: u32,
    pub primary_container: u32,
    pub on_primary_container: u32,
    pub secondary: u32,
    pub on_secondary: u32,
    pub secondary_container: u32,
    pub on_secondary_container: u32,
    pub tertiary: u32,
    pub on_tertiary: u32,
    pub tertiary_container: u32,
    pub on_tertiary_container: u32,
    pub error: u32,
    pub on_error: u32,
    pub error_container: u32,
    pub on_error_container: u32,
    pub surface: u32,
    pub on_surface: u32,
    pub surface_variant: u32,
    pub on_surface_variant: u32,
    pub surface_container_lowest: u32,
    pub surface_container_low: u32,
    pub surface_container: u32,
    pub surface_container_high: u32,
    pub surface_container_highest: u32,
    pub outline: u32,
    pub outline_variant: u32,
    pub inverse_surface: u32,
    pub inverse_on_surface: u32,
    pub inverse_primary: u32,
    pub is_dark: bool,
}

/// Role palettes derived from a seed color.
struct Palettes {
    primary: TonalPalette,
    secondary: TonalPalette,
    tertiary: TonalPalette,
    neutral: TonalPalette,
    neutral_variant: TonalPalette,
    error: TonalPalette,
}

impl Palettes {
    /// Derives the Material 3 role palettes from a seed.
    ///
    /// The primary palette keeps the seed's measured chroma. Nearly neutral
    /// seeds (chroma below 8) fall back to chroma 40 so the theme still has a
    /// usable accent color. The remaining palettes use Material's fixed
    /// secondary/tertiary/neutral chromas, with tertiary rotated by 60 degrees.
    fn from_seed(seed: u32) -> Self {
        let hct = Hct::from_argb(seed);
        let primary_chroma = if hct.chroma < 8.0 { 40.0 } else { hct.chroma };
        let mut tertiary_hue = hct.hue + 60.0;
        if tertiary_hue >= 360.0 {
            tertiary_hue -= 360.0;
        }

        Self {
            primary: TonalPalette::new(hct.hue, primary_chroma),
            secondary: TonalPalette::new(hct.hue, 16.0),
            tertiary: TonalPalette::new(tertiary_hue, 24.0),
            neutral: TonalPalette::new(hct.hue, 4.0),
            neutral_variant: TonalPalette::new(hct.hue, 8.0),
            error: TonalPalette::new(25.0, 84.0),
        }
    }
}

impl ColorScheme {
    /// Builds a light scheme from a seed ARGB color.
    pub fn light(seed: u32) -> Self {
        let p = Palettes::from_seed(seed);
        Self {
            primary: p.primary.tone(40.0),
            on_primary: p.primary.tone(100.0),
            primary_container: p.primary.tone(90.0),
            on_primary_container: p.primary.tone(10.0),
            secondary: p.secondary.tone(40.0),
            on_secondary: p.secondary.tone(100.0),
            secondary_container: p.secondary.tone(90.0),
            on_secondary_container: p.secondary.tone(10.0),
            tertiary: p.tertiary.tone(40.0),
            on_tertiary: p.tertiary.tone(100.0),
            tertiary_container: p.tertiary.tone(90.0),
            on_tertiary_container: p.tertiary.tone(10.0),
            error: p.error.tone(40.0),
            on_error: p.error.tone(100.0),
            error_container: p.error.tone(90.0),
            on_error_container: p.error.tone(10.0),
            surface: p.neutral.tone(98.0),
            on_surface: p.neutral.tone(10.0),
            surface_variant: p.neutral_variant.tone(90.0),
            on_surface_variant: p.neutral_variant.tone(30.0),
            surface_container_lowest: p.neutral.tone(100.0),
            surface_container_low: p.neutral.tone(96.0),
            surface_container: p.neutral.tone(94.0),
            surface_container_high: p.neutral.tone(92.0),
            surface_container_highest: p.neutral.tone(90.0),
            outline: p.neutral_variant.tone(50.0),
            outline_variant: p.neutral_variant.tone(80.0),
            inverse_surface: p.neutral.tone(20.0),
            inverse_on_surface: p.neutral.tone(95.0),
            inverse_primary: p.primary.tone(80.0),
            is_dark: false,
        }
    }

    /// Builds a dark scheme from a seed ARGB color.
    pub fn dark(seed: u32) -> Self {
        let p = Palettes::from_seed(seed);
        Self {
            primary: p.primary.tone(80.0),
            on_primary: p.primary.tone(20.0),
            primary_container: p.primary.tone(30.0),
            on_primary_container: p.primary.tone(90.0),
            secondary: p.secondary.tone(80.0),
            on_secondary: p.secondary.tone(20.0),
            secondary_container: p.secondary.tone(30.0),
            on_secondary_container: p.secondary.tone(90.0),
            tertiary: p.tertiary.tone(80.0),
            on_tertiary: p.tertiary.tone(20.0),
            tertiary_container: p.tertiary.tone(30.0),
            on_tertiary_container: p.tertiary.tone(90.0),
            error: p.error.tone(80.0),
            on_error: p.error.tone(20.0),
            error_container: p.error.tone(30.0),
            on_error_container: p.error.tone(90.0),
            surface: p.neutral.tone(6.0),
            on_surface: p.neutral.tone(90.0),
            surface_variant: p.neutral_variant.tone(30.0),
            on_surface_variant: p.neutral_variant.tone(80.0),
            surface_container_lowest: p.neutral.tone(4.0),
            surface_container_low: p.neutral.tone(10.0),
            surface_container: p.neutral.tone(12.0),
            surface_container_high: p.neutral.tone(17.0),
            surface_container_highest: p.neutral.tone(22.0),
            outline: p.neutral_variant.tone(60.0),
            outline_variant: p.neutral_variant.tone(30.0),
            inverse_surface: p.neutral.tone(90.0),
            inverse_on_surface: p.neutral.tone(20.0),
            inverse_primary: p.primary.tone(40.0),
            is_dark: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{contrast_ratio, relative_luminance};

    const SEEDS: [u32; 3] = [crate::OCHRE_SEED, 0xFF1A_73E8, 0xFF67_50A4];

    fn hue_distance(a: f32, b: f32) -> f32 {
        let distance = (a - b).abs() % 360.0;
        distance.min(360.0 - distance)
    }

    #[test]
    fn light_scheme_meets_contrast() {
        for seed in SEEDS {
            let scheme = ColorScheme::light(seed);
            assert!(!scheme.is_dark);
            let checks = [
                ("primary", scheme.primary, scheme.on_primary),
                (
                    "primary container",
                    scheme.primary_container,
                    scheme.on_primary_container,
                ),
                ("secondary", scheme.secondary, scheme.on_secondary),
                (
                    "tertiary container",
                    scheme.tertiary_container,
                    scheme.on_tertiary_container,
                ),
                ("error", scheme.error, scheme.on_error),
                ("surface", scheme.surface, scheme.on_surface),
            ];
            for (role, background, foreground) in checks {
                let ratio = contrast_ratio(background, foreground);
                assert!(
                    ratio >= 4.5,
                    "light {role} contrast {ratio} for seed {seed:08X}"
                );
            }
        }
    }

    #[test]
    fn dark_scheme_meets_contrast() {
        for seed in SEEDS {
            let scheme = ColorScheme::dark(seed);
            assert!(scheme.is_dark);
            let checks = [
                ("primary", scheme.primary, scheme.on_primary),
                (
                    "primary container",
                    scheme.primary_container,
                    scheme.on_primary_container,
                ),
                (
                    "secondary container",
                    scheme.secondary_container,
                    scheme.on_secondary_container,
                ),
                (
                    "tertiary container",
                    scheme.tertiary_container,
                    scheme.on_tertiary_container,
                ),
                (
                    "error container",
                    scheme.error_container,
                    scheme.on_error_container,
                ),
                ("surface", scheme.surface, scheme.on_surface),
            ];
            for (role, background, foreground) in checks {
                let ratio = contrast_ratio(background, foreground);
                assert!(
                    ratio >= 4.5,
                    "dark {role} contrast {ratio} for seed {seed:08X}"
                );
            }
        }
    }

    #[test]
    fn seed_influences_hue() {
        let blue = ColorScheme::light(0xFF1A_73E8);
        let ochre = ColorScheme::light(crate::OCHRE_SEED);
        assert_ne!(blue.primary, ochre.primary);

        let blue_hue = Hct::from_argb(blue.primary).hue;
        let ochre_hue = Hct::from_argb(ochre.primary).hue;
        assert!(
            hue_distance(blue_hue, ochre_hue) > 20.0,
            "blue {blue_hue} vs ochre {ochre_hue}"
        );
        assert!((Hct::from_argb(blue.primary).tone - 40.0).abs() <= 1.0);
    }

    #[test]
    fn tones_are_distinct() {
        let palette = TonalPalette::new(53.0, 48.0);
        let tones = [
            0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 95.0, 100.0,
        ];
        let colors = tones.map(|tone| palette.tone(tone));
        for (index, color) in colors.iter().enumerate() {
            for other in &colors[index + 1..] {
                assert_ne!(color, other, "duplicate tone color {color:08X}");
            }
        }
    }

    #[test]
    fn dark_surface_is_darker_than_light_surface() {
        for seed in SEEDS {
            let light = ColorScheme::light(seed);
            let dark = ColorScheme::dark(seed);
            assert!(relative_luminance(dark.surface) < relative_luminance(light.surface));
            assert!(Hct::from_argb(dark.surface).tone < Hct::from_argb(light.surface).tone);
        }
    }
}
