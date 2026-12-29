//! Bevy's `Color`, which TypeScript sees as a CSS color.

use bevy::prelude::*;

use super::ReactValue;
use crate::raster::parse_css_color;

impl ReactValue for Color {
    type As = String;

    const DOCS: Option<&'static str> = Some(
        "A CSS color. Hex (`\"#f00\"`, `\"#1e1e2e\"`, `\"#1e1e2eaa\"`), a named color (`\"red\"`,\n\
         `\"rebeccapurple\"`), `\"transparent\"`, or functional notation:\n\
         `\"rgb(255 0 0 / 50%)\"` / `\"rgba(255,0,0,.5)\"`, `\"hsl(0 100% 50%)\"`,\n\
         `\"hwb(0 0% 0%)\"`, `\"oklab(0.7 0.1 0.05)\"`, `\"oklch(0.7 0.1 30)\"`,\n\
         `\"color(srgb 1 0.5 0)\"`, whose channels may pass 1. In a style, an\n\
         unrecognized value shows as a loud magenta (and logs a warning).\n\n\
         A color from Bevy is hex if that is exact, and `color(srgb …)` otherwise.",
    );

    fn to_react(&self) -> String {
        let color = self.to_srgba();
        let hex = color.to_hex();
        if Srgba::hex(&hex).is_ok_and(|exact| exact == color) {
            return hex.to_lowercase();
        }
        let Srgba {
            red,
            green,
            blue,
            alpha,
        } = color;
        format!("color(srgb {red} {green} {blue} / {alpha})")
    }

    fn from_react(text: String) -> Result<Self, String> {
        parse_css_color(&text)
            .map(Color::from)
            .ok_or_else(|| format!("{text:?} is not a CSS color"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_cross_exactly() {
        for (color, text) in [
            (Color::srgb_u8(255, 128, 0), "#ff8000"),
            (Color::srgba_u8(255, 128, 0, 51), "#ff800033"),
            (Color::srgba_u8(0, 0, 0, 0), "#00000000"),
            (
                Color::srgba(4.5, 0.1, -0.25, 0.3),
                "color(srgb 4.5 0.1 -0.25 / 0.3)",
            ),
        ] {
            assert_eq!(color.to_react(), text);
            assert_eq!(Color::from_react(text.into()), Ok(color));
        }
        let hsl = Color::hsl(30.0, 1.0, 0.5);
        assert_eq!(
            Color::from_react(hsl.to_react()),
            Ok(Color::from(hsl.to_srgba()))
        );
        assert_eq!(
            Color::from_react("reddish".into()),
            Err("\"reddish\" is not a CSS color".into())
        );
    }
}
