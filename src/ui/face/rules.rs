use super::{Collectible, View, asset, label};
use ab_glyph::{Font as _, FontRef};
use iced::{
    Alignment::Center,
    Color, Font, font,
    widget::{Space, column, container, image, row, text},
};
use std::sync::LazyLock;

const REGULAR: Font = Font::with_name("Montserrat");
const BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..REGULAR
};
const DISPLAY: Font = Font {
    weight: font::Weight::ExtraBold,
    ..REGULAR
};

// Measure the same fonts that Iced draws, in ems independent of tile size.
fn advance(value: &str, font: Font) -> f32 {
    static FONTS: LazyLock<[FontRef<'static>; 3]> = LazyLock::new(|| {
        [
            include_bytes!("../../../assets/Montserrat-Regular.ttf").as_slice(),
            include_bytes!("../../../assets/Montserrat-Bold.ttf").as_slice(),
            include_bytes!("../../../assets/Montserrat-ExtraBold.ttf").as_slice(),
        ]
        .map(|bytes| FontRef::try_from_slice(bytes).expect("bundled Montserrat font"))
    });
    let f = &FONTS[match font.weight {
        font::Weight::ExtraBold => 2,
        font::Weight::Bold => 1,
        _ => 0,
    }];
    value
        .chars()
        .map(|c| f.h_advance_unscaled(f.glyph_id(c)))
        .sum::<f32>()
        / f.units_per_em().unwrap()
}

pub(super) fn title(name: &str, s: f32) -> View<'_> {
    let size = (360. / advance(name, DISPLAY)).min(40.);
    container(label(name).size(size * s).font(DISPLAY).color(Color::WHITE))
        .center_x(378. * s)
        .center_y(78. * s)
        .into()
}

fn symbol(word: &str) -> Option<image::Handle> {
    Some(match word {
        "Trample" => asset!("trample"),
        "Deathtouch" => asset!("deathtouch"),
        "Rebirth" => asset!("rebirth"),
        "First Strike" => asset!("first-strike"),
        "Double Attack" => asset!("double-attack"),
        "Snipe" => asset!("snipe"),
        "Move" => asset!("move"),
        "Defender" => asset!("defender"),
        "Shield" => asset!("shield"),
        "Stun" => asset!("stun"),
        _ => return None,
    })
}

struct Word<'a> {
    value: &'a str,
    icon: Option<image::Handle>,
    font: Font,
    width: f32,
}

impl<'a> Word<'a> {
    fn new(value: &'a str) -> Self {
        let keyword = value.trim_matches(|c: char| c.is_ascii_punctuation());
        let icon = symbol(keyword);
        let bold = icon.is_some()
            || matches!(
                keyword,
                "On Reveal" | "On Death" | "On Kill" | "Summon" | "Discard"
            );
        let font = if bold { BOLD } else { REGULAR };
        let mut width = if icon.is_some() { 1.1 } else { 0. };
        for part in value.split_inclusive(['⚔', '♥']) {
            let letters = part.trim_end_matches(['⚔', '♥']);
            width += advance(letters, font);
            if letters.len() != part.len() {
                width += 0.9;
            }
        }
        Self {
            value,
            icon,
            font,
            width,
        }
    }

    fn view(&self, size: f32) -> View<'static> {
        let mut pieces = row![].align_y(Center);
        if let Some(icon) = &self.icon {
            pieces = pieces
                .push(image(icon.clone()).width(size).height(size))
                .push(Space::with_width(size * 0.1));
        }
        for part in self.value.split_inclusive(['⚔', '♥']) {
            let letters = part.trim_end_matches(['⚔', '♥']);
            if !letters.is_empty() {
                pieces = pieces.push(
                    label(letters.to_owned())
                        .font(self.font)
                        .size(size)
                        .line_height(text::LineHeight::Relative(1.09))
                        .color(Color::WHITE),
                );
            }
            if letters.len() != part.len() {
                let icon = if part.ends_with('⚔') {
                    asset!("inline-atk")
                } else {
                    asset!("inline-hp")
                };
                pieces = pieces.push(image(icon).width(size * 0.9).height(size));
            }
        }
        pieces.into()
    }
}

fn words(mut line: &str) -> Vec<Word<'_>> {
    let mut result = vec![];
    while !line.is_empty() {
        let start = [
            "First Strike",
            "Double Attack",
            "On Reveal",
            "On Death",
            "On Kill",
        ]
        .iter()
        .find(|phrase| line.starts_with(**phrase))
        .map_or(0, |phrase| phrase.len());
        let end = line[start..]
            .find(char::is_whitespace)
            .map_or(line.len(), |i| start + i);
        result.push(Word::new(&line[..end]));
        line = line[end..].trim_start();
    }
    result
}

const GAP: f32 = 0.26;
fn wrap<'a>(paragraphs: &'a [Vec<Word<'a>>], height: f32) -> (f32, Vec<&'a [Word<'a>]>) {
    let mut size = 32.;
    let mut lines = vec![];
    loop {
        lines.clear();
        for paragraph in paragraphs {
            let mut used = 0.;
            let mut start = 0;
            for (i, word) in paragraph.iter().enumerate() {
                if i > start && (used + word.width) * size > 357. {
                    lines.push(&paragraph[start..i]);
                    start = i;
                    used = 0.;
                }
                used += word.width + GAP;
            }
            if start < paragraph.len() {
                lines.push(&paragraph[start..]);
            }
        }
        if lines.len() as f32 * size * 1.09 <= height
            && lines
                .iter()
                .all(|l| l.iter().all(|w| w.width * size <= 357.))
        {
            return (size, lines);
        }
        size -= 1.;
    }
}

pub(super) fn body(card: &Collectible, s: f32) -> View<'static> {
    let height = if card.power.is_some() { 164. } else { 242. };
    let ability = card.ability.replace(" power", "⚔").replace(" health", "♥");
    let paragraphs: Vec<_> = ability.lines().map(words).collect();
    let (size, lines) = wrap(&paragraphs, height);
    let mut body = column![].align_x(Center);
    for line in lines {
        let mut spans = row![].spacing(size * s * GAP).align_y(Center);
        for word in line {
            spans = spans.push(word.view(size * s));
        }
        body = body.push(spans);
    }
    container(body)
        .center_x(366. * s)
        .center_y(height * s)
        .into()
}
