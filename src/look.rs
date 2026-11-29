//! An emulator's look: its pages have the colours of its logo.
//!
//! The logo is the only place that has them. Its panel is the page, `emu` is
//! the text, and the console's letters are everything that stands out. What
//! each one colours is in the harness (`guides/logos.md`).
//!
//! A logo can come from a stranger. Nothing of it but colours that were read
//! as numbers gets into a style sheet, and text stays readable whatever they
//! are.

use std::fmt;

/// How `emu` starts in every logo (the harness's `templates/logo/emu.svg`).
const EMU: &str = "M135.36 79.44L135.36 54.91L144.01 46.17";

/// The least contrast of text (WCAG AA).
const READABLE: f64 = 4.5;

/// The most colours of a console that are used.
const MOST: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour([u8; 3]);

impl fmt::Display for Colour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "#{r:02x}{g:02x}{b:02x}")
    }
}

impl Colour {
    /// `#RRGGBB`, and nothing else.
    fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
        Some(Self([r, g, b]))
    }

    /// This with `part` (0 to 1) of another.
    fn mix(self, other: Self, part: f64) -> Self {
        let mut out = self.0;
        for (a, b) in out.iter_mut().zip(other.0) {
            let mixed = f64::from(*a).mul_add(1.0 - part, f64::from(b) * part);
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let mixed = mixed.round().clamp(0.0, 255.0) as u8;
            *a = mixed;
        }
        Self(out)
    }

    fn luminance(self) -> f64 {
        let [r, g, b] = self.0.map(|c| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        });
        0.0722f64.mul_add(b, 0.2126f64.mul_add(r, 0.7152 * g))
    }

    fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance() + 0.05, other.luminance() + 0.05);
        a.max(b) / a.min(b)
    }

    /// How far it is from a grey.
    fn strength(self) -> u8 {
        let [r, g, b] = self.0;
        r.max(g).max(b) - r.min(g).min(b)
    }

    /// This, or the nearest to it on the way to `ink` that can be read on `ground`.
    fn readable(self, ground: Self, ink: Self) -> Self {
        (0..=10)
            .map(|n| self.mix(ink, f64::from(n) / 10.0))
            .find(|c| c.contrast(ground) >= READABLE)
            .unwrap_or(ink)
    }
}

/// A logo's colours.
#[derive(Debug, PartialEq, Eq)]
pub struct Look {
    /// The panel.
    pub ground: Colour,
    /// `emu`.
    ink: Colour,
    /// The console's letters, in the order they are drawn. At least one.
    console: Vec<Colour>,
}

impl Look {
    /// The look of `<emulator>-text.svg`, when it is drawn as the logo
    /// standard says: a dark panel, the shared `emu`, and the console's
    /// colours, each as `fill="#RRGGBB"` on its shape.
    pub fn of(svg: &str) -> Option<Self> {
        let (mut ground, mut ink, mut fills) = (None, None, Vec::new());
        for element in svg.split('<') {
            let Some(fill) = attribute(element, "fill").and_then(Colour::parse) else { continue };
            if ground.is_none() && element.starts_with("rect") {
                ground = Some(fill);
            } else if attribute(element, "d").is_some_and(|d| d.starts_with(EMU)) {
                ink = Some(fill);
            } else if !fills.contains(&fill) {
                fills.push(fill);
            }
        }
        let (ground, ink) = (ground?, ink?);
        // What has the panel's colour is cut out.
        fills.retain(|c| *c != ground);
        fills.truncate(MOST);
        // `.box` and the search are a little lighter than the panel.
        let fine = ground.luminance() < 0.05 && ink.contrast(raised(ground, ink)) >= 7.0;
        (fine && !fills.is_empty()).then_some(Self { ground, ink, console: fills })
    }

    /// The style sheet that gives `site.css` these colours.
    pub fn css(&self) -> String {
        let Self { ground, ink, console } = self;
        let (ground, ink) = (*ground, *ink);
        let raised = raised(ground, ink);
        let main = console[0];
        // The one that stands out most: a light or a button, often a small part.
        let hot = console
            .iter()
            .copied()
            .fold(main, |a, b| if b.strength() > a.strength() { b } else { a });
        // Lines have the colour that is neither, such as a case's darker half.
        let edge = console.iter().copied().find(|c| *c != main && *c != hot).unwrap_or(main);
        // On a colour between the two, only black or white can be read.
        let on_main = [ground, ink, Colour([0; 3]), Colour([255; 3])]
            .into_iter()
            .find(|c| c.contrast(main) >= READABLE)
            .unwrap_or(ground);
        // The first colour has most of the band, as it has most of the letters.
        let rest = console.len() - 1;
        let mut band = format!("{main} 0 {}%", 100 - 12 * rest);
        for (n, colour) in console[1..].iter().enumerate() {
            let from = 100 - 12 * (rest - n);
            band.push_str(&format!(",{colour} {from}% {}%", from + 12));
        }
        format!(
            ":root{{color-scheme:dark;--bg:{ground};--raised:{raised};--ink:{ink};--dim:{};--line:{};--link:{};--hot:{};--main:{main};--on-main:{on_main};--band:linear-gradient(90deg,{band});--pull:-.2333}}\n",
            ground.mix(ink, 0.65).readable(raised, ink),
            ground.mix(edge, 0.4),
            main.readable(raised, ink),
            hot.readable(raised, ink),
        )
    }
}

fn raised(ground: Colour, ink: Colour) -> Colour {
    ground.mix(ink, 0.07)
}

/// An attribute of an element, from the text after its `<`.
fn attribute<'a>(element: &'a str, name: &str) -> Option<&'a str> {
    let element = element.split('>').next()?;
    let (_, value) = element.split_once(&format!(" {name}=\""))?;
    value.split('"').next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logo(panel: &str, emu: &str, console: &[&str]) -> String {
        let mut svg = format!("<svg role=\"img\"><rect width=\"9\" fill=\"{panel}\"/><g>");
        for fill in console {
            svg.push_str(&format!("<path fill=\"{fill}\" d=\"M0 0H9\"/>"));
        }
        svg + &format!("</g><path fill=\"{emu}\" d=\"{EMU}H9Z\"/></svg>")
    }

    fn value<'a>(css: &'a str, name: &str) -> &'a str {
        let (_, value) = css.split_once(&format!("--{name}:")).unwrap();
        value.split([';', '}']).next().unwrap()
    }

    #[test]
    fn each_part_of_a_logo_colours_its_part_of_the_page() {
        let svg = logo("#08080A", "#F3F1EC", &["#D2D0CB", "#7C7A86", "#08080A", "#FF2A36"]);
        let css = Look::of(&svg).unwrap().css();
        for (name, colour) in [
            ("bg", "#08080a"),
            ("ink", "#f3f1ec"),
            ("main", "#d2d0cb"),
            ("link", "#d2d0cb"),
            ("on-main", "#08080a"),
            ("hot", "#ff2a36"),
        ] {
            assert_eq!(value(&css, name), colour, "{name}");
        }
        assert!(css.contains("#d2d0cb 0 76%,#7c7a86 76% 88%,#ff2a36 88% 100%"));
    }

    #[test]
    fn one_colour_is_enough() {
        let css = Look::of(&logo("#050705", "#EEF5E8", &["#8CE61C", "#8CE61C"])).unwrap().css();
        assert_eq!(value(&css, "main"), "#8ce61c");
        assert_eq!(value(&css, "hot"), "#8ce61c");
        assert!(css.contains("#8ce61c 0 100%)"));
    }

    #[test]
    fn text_can_be_read_whatever_the_console_has() {
        for console in ["#000001", "#1A1A8C", "#5B2A86", "#7C0000", "#757575", "#FFFFFF"] {
            let css = Look::of(&logo("#08080A", "#F3F1EC", &[console])).unwrap().css();
            let colour = |name| Colour::parse(value(&css, name)).unwrap();
            for text in ["ink", "dim", "link", "hot"] {
                for ground in ["bg", "raised"] {
                    let contrast = colour(text).contrast(colour(ground));
                    assert!(contrast >= READABLE, "{console}: {text} on {ground}: {contrast}");
                }
            }
            assert!(colour("on-main").contrast(colour("main")) >= READABLE, "{console}");
        }
    }

    #[test]
    fn a_logo_that_is_not_drawn_to_the_standard_has_no_look() {
        assert_eq!(Look::of(""), None);
        assert_eq!(Look::of(&logo("#FFFFFF", "#F3F1EC", &["#8CE61C"])), None);
        assert_eq!(Look::of(&logo("#08080A", "#222222", &["#8CE61C"])), None);
        assert_eq!(Look::of(&logo("#08080A", "#F3F1EC", &[])), None);
        let other = logo("#08080A", "#F3F1EC", &["#8CE61C"]).replace(EMU, "M0 0");
        assert_eq!(Look::of(&other), None);
    }

    #[test]
    fn only_a_colour_gets_out_of_a_logo() {
        for bad in ["red", "#fff", "#12345g", "url(//x)", "#123456;}*{x:y", "#+12345"] {
            assert_eq!(Colour::parse(bad), None, "{bad}");
            assert_eq!(Look::of(&logo("#08080A", "#F3F1EC", &[bad])), None, "{bad}");
        }
    }
}
