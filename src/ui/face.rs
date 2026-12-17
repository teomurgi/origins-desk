use super::{Collectible, View, label};
use iced::{
    ContentFit, Padding,
    widget::{Space, container, image, row, stack},
};

macro_rules! asset {
    ($name:literal) => {{
        static HANDLE: std::sync::LazyLock<image::Handle> = std::sync::LazyLock::new(|| {
            image::Handle::from_bytes(
                include_bytes!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/assets/",
                    $name,
                    ".png"
                ))
                .as_slice(),
            )
        });
        HANDLE.clone()
    }};
}
use asset;
mod rules;

fn at<'a>(scale: f32, x: f32, y: f32, content: impl Into<View<'a>>) -> View<'a> {
    container(content)
        .padding(Padding::default().left(x * scale).top(y * scale))
        .into()
}

fn number(value: u64, size: f32, s: f32) -> View<'static> {
    let digits = value.to_string();
    let height = size * s / (digits.len() as f32).sqrt();
    let mut counter = row![];
    for digit in digits.bytes() {
        let icon = match digit {
            b'0' => asset!("number-0"),
            b'1' => asset!("number-1"),
            b'2' => asset!("number-2"),
            b'3' => asset!("number-3"),
            b'4' => asset!("number-4"),
            b'5' => asset!("number-5"),
            b'6' => asset!("number-6"),
            b'7' => asset!("number-7"),
            b'8' => asset!("number-8"),
            _ => asset!("number-9"),
        };
        counter = counter.push(image(icon).height(height));
    }
    counter.into()
}

// Coordinates follow the 500 × 710 reference. Reserve extra room for legendary wings.
pub(super) fn face(card: &Collectible, width: f32) -> View<'_> {
    let legendary = card.rarity == "Legendary";
    let s = width / 500.;
    let mut layers = stack![
        Space::new(width, 710. * s),
        at(
            s,
            54.,
            48.,
            image(asset!("frame")).width(434. * s).height(628. * s)
        )
    ];
    if let Some(path) = card.art.as_ref().or(card.portrait.as_ref()) {
        layers = layers
            .push(at(
                s,
                90.,
                82.,
                image(path.clone())
                    .width(362. * s)
                    .height(216. * s)
                    .content_fit(ContentFit::Cover),
            ))
            .push(at(s, 90., 82., image(asset!("window")).width(362. * s)));
    }
    if let Some(band) = match card.alignment.as_deref() {
        Some("Good") => Some(asset!("good")),
        Some("Evil") => Some(asset!("evil")),
        _ => None,
    } {
        layers = layers.push(at(s, 79., 377., image(band).width(383. * s)));
    }
    layers = layers
        .push(at(s, 82., 307., rules::title(&card.name, s)))
        .push(at(s, 88., 404., rules::body(card, s)));
    if let Some(cost) = card.mana {
        let (badge, x, y, w, h, digit) = if legendary {
            (asset!("wings"), 0., 10., 202., 108., 59.)
        } else {
            (asset!("mana"), 28., 8., 108., 123., 61.)
        };
        layers = layers.push(at(s, x, y, image(badge).width(w * s))).push(at(
            s,
            x,
            y,
            container(number(cost, digit, s))
                .center_x(w * s)
                .center_y(h * s),
        ));
    }
    if let Some((power, health)) = card.power.zip(card.health) {
        layers = layers
            .push(at(s, 172., 576., image(asset!("power")).height(90. * s)))
            .push(at(s, 301., 598., image(asset!("health")).width(60. * s)))
            .push(at(
                s,
                74.,
                574.,
                container(number(power, 88., s))
                    .center_x(102. * s)
                    .center_y(100. * s),
            ))
            .push(at(
                s,
                364.,
                574.,
                container(number(health, 88., s))
                    .center_x(102. * s)
                    .center_y(100. * s),
            ));
    }
    layers.into()
}
