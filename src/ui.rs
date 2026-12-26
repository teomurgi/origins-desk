mod builder;
mod face;
mod timeline;
use face::face;

use crate::{
    CardGroup, Desk, Msg, Page,
    data::{Collectible, Library},
    filters::{Range, Sort, Stat},
    history::Record,
    update,
};
use iced::{
    Alignment::Center,
    Color, Element, Fill, Font, Length, Theme, border, color, font,
    widget::{
        Button, Column, Row, Text, button, column, container, horizontal_space, image, mouse_area,
        opaque, overlay::menu, pick_list, progress_bar, responsive, row, scrollable, stack, text,
        text_input, tooltip, tooltip::Position, vertical_space,
    },
};
use std::borrow::Cow;

const BG: Color = color!(0x141415);
const PANEL: Color = color!(0x1e1e20);
const HOVER: Color = color!(0x2b2b2e);
const ACTIVE: Color = color!(0x362f25);
const LINE: Color = color!(0x3b3b3f);
const EDGE: Color = color!(0x79797f);
const INK: Color = color!(0xf5f2eb);
const LIGHT: Color = color!(0xc6c5c3);
const DIM: Color = color!(0xa7a6aa);
const BRASS: Color = color!(0xe3bd79);
const WIN: Color = color!(0x8bc4ac);
const LOSS: Color = color!(0xe29d93);
const BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..Font::with_name("Montserrat")
};

type View<'a> = Element<'a, Msg>;
type Stack<'a> = Column<'a, Msg>;
fn label<'a>(s: impl Into<Cow<'a, str>>) -> Text<'a> {
    text(s.into()).size(14).color(INK)
}
fn note<'a>(s: impl Into<Cow<'a, str>>) -> Text<'a> {
    label(s).color(LIGHT)
}
fn figure<'a>(s: impl Into<Cow<'a, str>>) -> Text<'a> {
    note(s).size(13)
}
fn title<'a>(s: impl Into<Cow<'a, str>>) -> Text<'a> {
    label(s).font(BOLD).size(20)
}
fn line<'a>() -> View<'a> {
    container(horizontal_space())
        .height(1)
        .style(|_| container::background(LINE))
        .into()
}
fn panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(PANEL.into()),
        border: border::rounded(8).width(1).color(LINE),
        ..Default::default()
    }
}
fn action<'a>(content: impl Into<View<'a>>, msg: Msg, active: bool) -> Button<'a, Msg> {
    button(content)
        .padding([8, 10])
        .style(move |_, status| {
            let bg = match status {
                button::Status::Pressed => LINE,
                button::Status::Hovered => HOVER,
                _ if active => ACTIVE,
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(bg.into()),
                text_color: INK,
                border: border::rounded(6).width(1).color(if active {
                    BRASS
                } else {
                    Color::TRANSPARENT
                }),
                ..Default::default()
            }
        })
        .on_press(msg)
}
fn tab<'a>(s: &'a str, msg: Msg, on: bool) -> Button<'a, Msg> {
    action(label(s).color(if on { BRASS } else { LIGHT }), msg, on).padding([8, 9])
}
fn primary<'a>(s: &'a str, msg: Msg) -> Button<'a, Msg> {
    button(label(s).font(BOLD).color(BG))
        .padding([8, 14])
        .style(|_, status| button::Style {
            background: Some(
                match status {
                    button::Status::Hovered => color!(0xf4d49b),
                    button::Status::Pressed => color!(0xc9a362),
                    _ => BRASS,
                }
                .into(),
            ),
            border: border::rounded(6),
            ..Default::default()
        })
        .on_press(msg)
}
fn navigation(name: &'static str, page: Page, current: Page) -> View<'static> {
    let selected = page == current;
    let marker = if selected { BRASS } else { Color::TRANSPARENT };
    column![
        action(
            label(name)
                .font(BOLD)
                .width(Fill)
                .align_x(Center)
                .color(if selected { BRASS } else { LIGHT }),
            Msg::Page(page),
            false,
        )
        .padding([16, 8]),
        container(horizontal_space())
            .height(3)
            .style(move |_| container::background(marker))
    ]
    .width(96)
    .into()
}
fn metric<'a>(name: &'a str, value: String) -> Stack<'a> {
    column![note(name), title(value)].spacing(4)
}
fn meter(value: usize, total: usize, shade: Color) -> View<'static> {
    progress_bar(0.0..=total.max(1) as f32, value as f32)
        .height(5)
        .style(move |_| progress_bar::Style {
            background: LINE.into(),
            bar: shade.into(),
            border: border::rounded(2),
        })
        .into()
}
fn entry<'a>(hint: &str, value: &str) -> text_input::TextInput<'a, Msg> {
    text_input(hint, value)
        .size(14)
        .padding([8, 12])
        .style(|theme, status| {
            let mut s = text_input::default(theme, status);
            s.background = BG.into();
            s.value = INK;
            s.placeholder = DIM;
            s.selection = color!(0x624f32);
            let focused = status == text_input::Status::Focused;
            s.border = border::rounded(6)
                .width(if focused { 2 } else { 1 })
                .color(match status {
                    text_input::Status::Focused => BRASS,
                    text_input::Status::Hovered => LIGHT,
                    _ => EDGE,
                });
            s
        })
}
fn controls<'a>(app: &'a Desk, hint: &'a str, choices: &'a [&'a str]) -> View<'a> {
    let mut r = row![
        note("Search"),
        entry(hint, &app.query).on_input(Msg::Search)
    ]
    .spacing(6)
    .align_y(Center);
    for (i, s) in choices.iter().enumerate() {
        r = r.push(tab(s, Msg::Filter(i), app.filter == i));
    }
    r.into()
}
fn scroll_style(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    style.vertical_rail.background = None;
    style.vertical_rail.scroller.color = match status {
        scrollable::Status::Dragged { .. } => BRASS,
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        } => LIGHT,
        _ => EDGE,
    };
    style
}
fn scroll<'a>(content: Stack<'a>, id: &'static str) -> View<'a> {
    scrollable(content)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::default().scroller_width(5),
        ))
        .style(scroll_style)
        .id(scrollable::Id::new(id))
        .height(Fill)
        .into()
}
fn split<'a>(left: Stack<'a>, right: Stack<'a>, width: f32) -> View<'a> {
    row![
        left.width(Fill).height(Fill),
        container(scroll(right.spacing(12).width(Fill).padding(16), "details"))
            .width(width)
            .height(Fill)
            .style(panel)
    ]
    .spacing(16)
    .height(Fill)
    .into()
}
fn list<'a>(rows: Stack<'a>) -> View<'a> {
    scroll(
        rows.padding(iced::Padding::default().right(12))
            .spacing(2)
            .width(Fill),
        "list",
    )
}
fn selected(app: &Desk, ids: &[usize]) -> Option<usize> {
    if ids.contains(&app.selected) {
        Some(app.selected)
    } else {
        ids.first().copied()
    }
}
fn contains(s: &str, q: &str) -> bool {
    q.is_empty() || s.to_lowercase().contains(q)
}
fn mana(c: &Collectible) -> String {
    c.mana.map(|m| m.to_string()).unwrap_or_else(|| "—".into())
}
fn summary(lib: &Library) -> View<'_> {
    let owned = lib.cards.iter().filter(|c| !c.variants.is_empty()).count();
    let total = lib.cards.len();
    let variants: usize = lib.cards.iter().map(|c| c.variants.len()).sum();
    let mut chart = row![].spacing(24).width(Fill);
    for rarity in ["Common", "Rare", "Epic", "Legendary"] {
        let mut all = 0;
        let mut have = 0;
        for c in lib.cards.iter().filter(|c| c.rarity == rarity) {
            all += 1;
            have += usize::from(!c.variants.is_empty());
        }
        chart = chart.push(
            column![
                row![
                    label(rarity),
                    horizontal_space(),
                    figure(format!("{have} / {all}"))
                ]
                .align_y(Center),
                meter(have, all, rarity_color(rarity))
            ]
            .spacing(8)
            .width(Fill),
        );
    }
    row![
        column![
            row![
                title(owned.to_string()).size(25),
                label(format!("/ {total} cards owned"))
            ]
            .spacing(6)
            .align_y(Center),
            note(format!(
                "{} missing   ·   {variants} variants",
                total - owned
            ))
        ]
        .spacing(2)
        .width(200),
        chart
    ]
    .spacing(24)
    .align_y(Center)
    .into()
}
fn portrait(c: Option<&Collectible>) -> View<'static> {
    match c.and_then(|card| card.portrait.as_ref()) {
        Some(path) => image(path.clone()).width(36).height(36).into(),
        None => horizontal_space().width(36).into(),
    }
}

fn card_tip<'a>(
    card: Option<&'a Collectible>,
    content: impl Into<View<'a>>,
    side: Position,
) -> View<'a> {
    let Some(card) = card else {
        return content.into();
    };
    // Defer the full face and rules layout until this tooltip is drawn.
    let preview = container(responsive(move |size| face(card, size.width)))
        .width(300)
        .height(426);
    tooltip(content, preview, side)
        .gap(10)
        .padding(6)
        .style(panel)
        .into()
}

fn card_identity<'a>(
    card: Option<&'a Collectible>,
    name: impl Into<View<'a>>,
    side: Option<Position>,
) -> View<'a> {
    let identity = row![portrait(card), name.into()].spacing(8).align_y(Center);
    match side {
        Some(side) => card_tip(card, identity, side),
        None => identity.into(),
    }
}

fn ownership(card: &Collectible) -> Cow<'static, str> {
    match card.variants.len() {
        0 => "Missing".into(),
        1 => "Owned".into(),
        n => format!("{n} variants").into(),
    }
}

fn card_status(app: &Desk, card: &Collectible, separator: &str) -> Cow<'static, str> {
    if app.page == Page::Builder && app.builder.draft.keys.contains(&card.key) {
        format!("{}{separator}In deck", ownership(card)).into()
    } else {
        ownership(card)
    }
}

fn gallery(app: &Desk, ids: Vec<usize>, chosen: Option<usize>) -> View<'_> {
    responsive(move |size| {
        let available = size.width - 12.;
        let columns = ((available + 8.) / 216.).floor().max(1.) as usize;
        // Leave room for the ownership caption and tile padding under a 500 × 710 face.
        let max_width = ((size.height - 40.) * 500. / 710.).clamp(192., 264.);
        let width = ((available + 8.) / columns as f32 - 24.).min(max_width);
        let mut grid = column![];
        for group in ids.chunks(columns) {
            let mut tiles = row![].spacing(8);
            for &i in group {
                let card = &app.library.cards[i];
                let selected = chosen == Some(i);
                let content = column![
                    face(card, width),
                    note(card_status(app, card, " · ")).align_x(Center).color(
                        if card.variants.is_empty() {
                            BRASS
                        } else {
                            LIGHT
                        }
                    ),
                ]
                .align_x(Center)
                .spacing(4);
                tiles = tiles.push(
                    container(
                        action(content, Msg::Select(i), selected)
                            .width(width + 16.)
                            .padding(8),
                    )
                    .center_x(Fill),
                );
            }
            for _ in group.len()..columns {
                tiles = tiles.push(horizontal_space());
            }
            grid = grid.push(tiles);
        }
        list(grid)
    })
    .into()
}

fn details<'a>(lib: &'a Library, c: &'a Collectible) -> Stack<'a> {
    let mut panel = column![
        row![
            label(format!("{} · {}", c.rarity, c.kind)).color(rarity_color(&c.rarity)),
            horizontal_space(),
            label(ownership(c)).color(if c.variants.is_empty() { BRASS } else { WIN })
        ],
        face(c, 280.),
        line()
    ];
    let record = Record::from_games(lib.games.iter().filter(|g| g.keys.contains(&c.key)));
    if record.wins + record.losses > 0 {
        panel = panel
            .push(note("When included in your deck"))
            .push(label(format!(
                "{} wins   ·   {} losses   ·   {}",
                record.wins,
                record.losses,
                record.rate()
            )));
    }
    let used: Vec<_> = lib
        .decks
        .iter()
        .filter(|d| d.keys.contains(&c.key))
        .collect();
    panel = panel.push(row![
        label("Saved decks").font(BOLD),
        horizontal_space(),
        label(used.len().to_string())
    ]);
    for deck in used {
        panel = panel.push(label(&deck.name));
    }
    panel = panel
        .push(line())
        .push(figure(format!("Card ID   {}", c.key)).color(DIM));
    if !c.variants.is_empty() {
        panel = panel.push(note("Owned variants"));
        for v in &c.variants {
            panel = panel.push(figure(v));
        }
    }
    panel
}
fn menu_style(_: &Theme) -> menu::Style {
    menu::Style {
        background: PANEL.into(),
        border: border::rounded(6).width(1).color(EDGE),
        text_color: INK,
        selected_text_color: BG,
        selected_background: BRASS.into(),
    }
}
fn picker(_: &Theme, status: pick_list::Status) -> pick_list::Style {
    let active = !matches!(status, pick_list::Status::Active);
    pick_list::Style {
        background: PANEL.into(),
        border: border::rounded(6)
            .width(1)
            .color(if active { BRASS } else { EDGE }),
        text_color: INK,
        placeholder_color: DIM,
        handle_color: LIGHT,
    }
}

fn stat_controls(app: &Desk, count: usize) -> View<'_> {
    let mut bar = row![
        label(if count == 1 {
            "1 card".into()
        } else {
            format!("{count} cards")
        })
        .font(BOLD),
        horizontal_space().width(8),
        note("Sort"),
        pick_list(Sort::choices(), Some(app.sort), Msg::Sort)
            .text_size(13)
            .padding([8, 10])
            .width(148)
            .style(picker)
            .menu_style(menu_style),
        horizontal_space().width(8),
    ]
    .spacing(6)
    .align_y(Center);
    for stat in Stat::ALL {
        let range = app.ranges[stat as usize];
        let mut values: Vec<_> = app
            .library
            .cards
            .iter()
            .filter_map(|card| stat.value(card))
            .collect();
        values.sort_unstable();
        values.dedup();
        let bound = |lower: bool| {
            let placeholder = if lower { "Min" } else { "Max" };
            let selected = if lower { range.min } else { range.max };
            let options = std::iter::once(placeholder.to_owned())
                .chain(
                    values
                        .iter()
                        .filter(|&&v| {
                            if lower {
                                range.max.is_none_or(|hi| v <= hi)
                            } else {
                                range.min.is_none_or(|lo| v >= lo)
                            }
                        })
                        .map(u64::to_string),
                )
                .collect::<Vec<_>>();
            pick_list(options, selected.map(|v| v.to_string()), move |s| {
                let value = s.parse().ok();
                Msg::Range(
                    stat,
                    if lower {
                        Range {
                            min: value,
                            ..range
                        }
                    } else {
                        Range {
                            max: value,
                            ..range
                        }
                    },
                )
            })
            .placeholder(placeholder)
            .width(56)
            .text_size(13)
            .padding([8, 6])
            .style(picker)
            .menu_style(menu_style)
        };
        bar = bar
            .push(note(stat.label()))
            .push(row![bound(true), bound(false)].spacing(4))
            .push(horizontal_space().width(8));
    }
    bar.push(tab("Reset", Msg::ResetCards, false)).into()
}

fn card_ids(app: &Desk) -> Vec<usize> {
    let q = app.query.trim().to_lowercase();
    let items = &app.library.cards;
    let mut ids: Vec<_> = items
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            let accepted = match app.filter {
                1 => !c.variants.is_empty(),
                2 => c.variants.is_empty(),
                3 => c.variants.len() > 1,
                _ => true,
            };
            let group = match app.group {
                CardGroup::All => true,
                CardGroup::Legendary => crate::builder::legendary(c),
                CardGroup::Units => c.kind == "Minion",
                CardGroup::Spells => c.kind == "Spell",
            };
            accepted
                && group
                && Stat::ALL
                    .into_iter()
                    .all(|stat| app.ranges[stat as usize].accepts(stat.value(c)))
                && c.matches_query(&q)
        })
        .map(|(i, _)| i)
        .collect();
    app.sort.apply(&mut ids, items);
    ids
}

fn card_browser(app: &Desk) -> (View<'_>, Stack<'_>, Option<&Collectible>) {
    let items = &app.library.cards;
    let ids = card_ids(app);
    let chosen = selected(app, &ids);
    let has_art = items.iter().any(|c| c.art.is_some());
    let show_list = app.list_mode || !has_art;
    let stats = stat_controls(app, ids.len());
    let mut toolbar = row![controls(
        app,
        "Name, rarity or ability",
        &["All", "Owned", "Missing", "Multiple"]
    )]
    .spacing(8)
    .align_y(Center);
    if has_art {
        toolbar = toolbar.push(tab(
            if show_list {
                "Gallery view"
            } else {
                "List view"
            },
            Msg::ToggleLayout,
            false,
        ));
    }
    let mut left = column![toolbar].spacing(12);
    if items.is_empty() {
        left = left.push(note(if app.loading {
            "Reading the game catalog…"
        } else {
            "The game catalog is unavailable. Open Origins TCG, then refresh."
        }));
    } else if ids.is_empty() {
        left = left.push(
            container(
                column![
                    title("No matching cards"),
                    note("Change the search or widen a stat range."),
                    primary("Reset filters", Msg::ResetCards)
                ]
                .spacing(12)
                .align_x(Center),
            )
            .center(Fill),
        );
    } else if show_list {
        let header = row![
            note("Name").width(Fill),
            note("Rarity").width(76),
            note("Mana").width(44),
            note("Power").width(48),
            note("Health").width(48),
            note("Collection").width(76)
        ]
        .spacing(8);
        let mut rows = column![];
        for i in ids {
            let c = &items[i];
            let active = Some(i) == chosen;
            let r = row![
                card_identity(
                    Some(c),
                    label(&c.name)
                        .width(Fill)
                        .color(if active { BRASS } else { INK }),
                    (app.page != Page::Collection || !active).then_some(Position::Right),
                ),
                note(&c.rarity).color(rarity_color(&c.rarity)).width(76),
                figure(mana(c)).width(44),
                figure(c.power.map_or_else(|| "—".into(), |v| v.to_string())).width(48),
                figure(c.health.map_or_else(|| "—".into(), |v| v.to_string())).width(48),
                note(card_status(app, c, "\n"))
                    .width(76)
                    .color(if c.variants.is_empty() { DIM } else { INK })
            ]
            .spacing(8)
            .align_y(Center);
            rows = rows.push(
                action(r, Msg::Select(i), active)
                    .padding([4, 12])
                    .width(Fill),
            );
        }
        left = left
            .push(container(header).padding(iced::Padding::default().left(12).right(24)))
            .push(list(rows));
    } else {
        left = left.push(gallery(app, ids, chosen));
    }
    (stats, left, chosen.map(|i| &items[i]))
}

fn collection(app: &Desk) -> View<'_> {
    let (stats, left, chosen) = card_browser(app);
    let workspace = match chosen {
        Some(card) => split(left, details(&app.library, card), 312.),
        None => left.height(Fill).into(),
    };
    column![summary(&app.library), line(), stats, workspace]
        .spacing(12)
        .height(Fill)
        .into()
}
fn rarity_color(rarity: &str) -> Color {
    match rarity {
        "Legendary" => BRASS,
        "Epic" => color!(0xb59ccd),
        "Rare" => color!(0x8eafcd),
        _ => LIGHT,
    }
}
fn slot<'a>(c: Option<&Collectible>) -> View<'a> {
    let shade = c.map_or(LIGHT, |card| rarity_color(&card.rarity));
    container(figure(c.map(mana).unwrap_or_else(|| "–".into())).color(BG))
        .center_x(Fill)
        .center_y(36)
        .style(move |_| container::Style {
            background: Some(shade.into()),
            border: border::rounded(4),
            ..Default::default()
        })
        .into()
}
fn deck_info(app: &Desk, idx: usize, wide: bool) -> Stack<'_> {
    let lib = &app.library;
    let d = &lib.decks[idx];
    let mut keys: Vec<_> = d.keys.iter().collect();
    keys.sort_by_key(|k| lib.card(k).and_then(|c| c.mana));
    let mut bins = [0; 9];
    let mut strip = Row::new().spacing(4);
    let name_width = if wide {
        iced::Length::Fixed(226.)
    } else {
        Fill
    };
    let mut headings = row![
        note("Card").width(name_width),
        note("Rarity").width(80),
        note("Mana").width(44),
        note("Power").width(48),
        note("Health").width(48)
    ]
    .spacing(8)
    .padding([0, 8]);
    if wide {
        headings = headings.push(note("Ability"));
    }
    let mut cards = column![headings].spacing(2);
    let mut total = 0;
    let mut rarities = [("Common", 0), ("Rare", 0), ("Epic", 0), ("Legendary", 0)];
    for key in keys {
        let c = lib.card(key);
        strip = strip.push(card_tip(c, slot(c), Position::Left));
        if let Some(cost) = c.and_then(|c| c.mana) {
            bins[cost.min(8) as usize] += 1;
            total += cost;
        }
        let name = c.map_or(key.as_str(), |card| card.name.as_str());
        let rarity = c.map_or("Unknown", |card| card.rarity.as_str());
        if let Some((_, count)) = rarities.iter_mut().find(|(name, _)| *name == rarity) {
            *count += 1;
        }
        let mut r = row![
            container(card_identity(
                c,
                label(name).width(Fill),
                Some(Position::Left)
            ))
            .width(name_width),
            note(rarity).color(rarity_color(rarity)).width(80),
            figure(c.map(mana).unwrap_or_default()).width(44),
            figure(
                c.and_then(|card| card.power)
                    .map_or_else(|| "—".into(), |v| v.to_string())
            )
            .width(48),
            figure(
                c.and_then(|card| card.health)
                    .map_or_else(|| "—".into(), |v| v.to_string())
            )
            .width(48)
        ]
        .spacing(8)
        .align_y(Center);
        if wide {
            r = r.push(note(c.map_or("", |card| card.ability.as_str())).width(Fill));
        }
        cards = if c.is_some() {
            cards.push(
                action(r, Msg::Card(key.to_owned()), false)
                    .padding([4, 8])
                    .width(Fill),
            )
        } else {
            cards.push(container(r).padding([4, 8]).width(Fill))
        };
    }
    let mut header = column![
        row![
            title(&d.name).width(Fill),
            primary("Copy deck code", Msg::CopyDeck(idx)),
            tab(
                "Build a copy",
                Msg::Build(crate::builder::Edit::Fork(idx)),
                false
            )
        ]
        .spacing(8)
        .align_y(Center)
    ]
    .spacing(10);
    if let Some(result) = &app.deck_copy {
        header = header.push(match result {
            Ok(()) => note("Deck code copied. Use Import in Origins TCG.").color(WIN),
            Err(error) => note(error).color(LOSS),
        });
    }
    let slots = column![
        row![
            label("Mana by card").font(BOLD),
            horizontal_space(),
            note(format!("{} deck slots", d.keys.len()))
        ],
        strip,
        Row::with_children(rarities.map(|(name, count)| {
            figure(format!("{count} {name}"))
                .color(rarity_color(name))
                .into()
        }))
        .spacing(12)
    ]
    .spacing(12)
    .width(Fill);
    let curve = mana_curve(bins, total).width(Fill);
    let overview: View<'_> = if wide {
        row![slots, curve].spacing(32).into()
    } else {
        column![slots, curve].spacing(12).into()
    };
    column![header, line(), overview, line(), cards]
}
fn mana_curve<'a>(bins: [usize; 9], total: u64) -> Stack<'a> {
    let count: usize = bins.iter().sum();
    let avg = if count > 0 {
        format!("{:.1}", total as f64 / count as f64)
    } else {
        "—".into()
    };
    let mut curve = row![].spacing(8);
    let max = bins.iter().copied().max().unwrap_or(0).max(1);
    for (i, n) in bins.into_iter().enumerate() {
        let tick = if i < 8 { i.to_string() } else { "8+".into() };
        let bar = container(horizontal_space())
            .height((n * 64 / max) as f32)
            .style(|_| container::background(BRASS));
        curve = curve.push(
            column![
                vertical_space(),
                figure(if n > 0 { n.to_string() } else { String::new() }),
                bar,
                figure(tick)
            ]
            .align_x(Center)
            .spacing(4)
            .height(112)
            .width(Fill),
        );
    }
    column![
        row![
            label("Mana curve").font(BOLD),
            horizontal_space(),
            note(format!("{avg} average"))
        ],
        curve
    ]
}
fn deck_ids(app: &Desk) -> Vec<usize> {
    let lib = &app.library;
    let q = app.query.to_lowercase();
    lib.decks
        .iter()
        .enumerate()
        .filter(|(_, d)| contains(&d.name, &q) || d.keys.iter().any(|k| contains(lib.name(k), &q)))
        .map(|(i, _)| i)
        .collect()
}

fn decks(app: &Desk) -> View<'_> {
    let lib = &app.library;
    let ids = deck_ids(app);
    let chosen = selected(app, &ids);
    let mut rows = column![];
    for i in ids {
        let deck = &lib.decks[i];
        let mut keys = deck.keys.clone();
        keys.sort();
        let stats = Record::from_games(lib.games.iter().filter(|g| {
            if g.keys.is_empty() {
                return false;
            }
            let mut other = g.keys.clone();
            other.sort();
            other == keys
        }));
        let meta = if stats.wins + stats.losses == 0 {
            "—".into()
        } else {
            format!("{}W  {}L   {}", stats.wins, stats.losses, stats.rate())
        };
        let r = row![
            label(&deck.name)
                .width(Fill)
                .color(if chosen == Some(i) { BRASS } else { INK }),
            figure(meta)
        ]
        .align_y(Center);
        rows = rows.push(action(r, Msg::Select(i), chosen == Some(i)).width(Fill));
    }
    let left = column![
        row![
            title("Saved decks"),
            horizontal_space(),
            note(format!("{} total", lib.decks.len()))
        ]
        .align_y(Center),
        controls(app, "Deck or card name", &[]),
        note("Win rates use identical card lists."),
        list(rows)
    ]
    .spacing(12);
    sidebar_layout(left, move |width| match chosen {
        Some(i) => deck_info(app, i, width >= 736.),
        None if lib.decks.is_empty() => column![
            title("No saved decks"),
            note("Save a deck in Origins TCG, then refresh your library.")
        ],
        None => column![
            title("No matching decks"),
            note("Try a different deck or card name.")
        ],
    })
}
fn sidebar_layout<'a>(left: Stack<'a>, details: impl Fn(f32) -> Stack<'a> + 'a) -> View<'a> {
    let right = responsive(move |size| {
        scroll(
            details(size.width).spacing(12).width(Fill).padding(16),
            "details",
        )
    });
    sidebar_panel(left, right)
}
fn sidebar_panel<'a>(left: Stack<'a>, right: impl Into<View<'a>>) -> View<'a> {
    row![
        left.width(304).height(Fill),
        container(right).width(Fill).height(Fill).style(panel)
    ]
    .spacing(16)
    .height(Fill)
    .into()
}
fn result_color(outcome: &str) -> Color {
    match outcome {
        "Win" => WIN,
        "Loss" => LOSS,
        _ => LIGHT,
    }
}
fn play_location(game: &crate::history::Game, index: usize) -> View<'_> {
    let Some(lane) = game.plays[index].lane else {
        return figure("—").color(DIM).into();
    };
    let Some(location) = game.location_at(lane, index) else {
        return figure(format!("Lane {lane} · Unknown")).color(DIM).into();
    };
    let hidden = index < location.first_play;
    let mut cell = column![figure(format!("{lane} · {}", location.name))];
    let mut info = column![label(&location.name).font(BOLD)]
        .spacing(6)
        .width(260);
    if hidden {
        cell = cell.push(figure("Unrevealed").color(DIM));
        info = info.push(note("This location was revealed later."));
    }
    if !location.effect.is_empty() {
        info = info.push(note(&location.effect));
    }
    tooltip(cell, info, Position::Left)
        .gap(8)
        .padding(12)
        .style(panel)
        .into()
}

fn match_info(app: &Desk, i: usize, width: f32) -> Stack<'_> {
    let lib = &app.library;
    let g = &lib.games[i];
    let panel = column![
        row![
            title(&g.deck).width(Fill),
            label(format!(
                "{}   ·   {} rounds   ·   {}",
                g.outcome, g.rounds, g.reason
            ))
            .color(result_color(&g.outcome))
        ]
        .spacing(12)
        .align_y(Center)
    ];
    let can_build = g
        .plays
        .iter()
        .any(|p| !p.mine && lib.card(&p.key).is_some());
    let meta = row![note(format!("{}   /   {} UTC", g.queue, g.date())).width(Fill)]
        .spacing(12)
        .align_y(Center);
    let meta = if can_build {
        meta.push(primary(
            "Build from rival cards",
            Msg::Build(crate::builder::Edit::FromRival(g.id.clone())),
        ))
    } else {
        meta.push(note("No collectible rival cards revealed.").color(DIM))
    };
    let mut panel = panel.push(meta).push(line());
    if g.event_count == 0 {
        panel = panel.push(note("Only reveals and deck details remain for this older match."));
    } else {
        let header = row![
            tab("Timeline", Msg::ShowReveals(false), !app.reveals_only),
            tab("Reveals & deck", Msg::ShowReveals(true), app.reveals_only),
        ]
        .spacing(6)
        .align_y(Center);
        if !app.reveals_only {
            match g.events(lib) {
                Ok(events) => {
                    let (filters, rows) = timeline::view(app, events);
                    return panel
                        .push(header.push(horizontal_space()).push(filters))
                        .push(scroll(rows, "details"));
                }
                Err(e) => {
                    panel = panel.push(note(format!("Unable to read timeline: {e}")).color(LOSS));
                }
            }
        }
        panel = panel.push(header);
    }
    panel.push(scroll(
        reveal_list(lib, g, width)
            .spacing(12)
            .padding(iced::Padding::default().right(12)),
        "details",
    ))
}

fn reveal_list<'a>(lib: &'a Library, g: &'a crate::history::Game, width: f32) -> Stack<'a> {
    let alongside = width >= 736. && !g.keys.is_empty();
    let show_ability = width >= if alongside { 1040. } else { 720. };
    let mut heading = row![
        label("Card reveals").font(BOLD).width(if show_ability {
            iced::Length::Fixed(32. + 36. + 226. + 16.)
        } else {
            Fill
        }),
        note("Lane · Location").width(168)
    ]
    .spacing(8);
    if show_ability {
        heading = heading.push(note("Card ability"));
    }
    let mut reveals = column![heading].spacing(6).width(Fill);
    if g.plays.is_empty() {
        reveals = reveals.push(note("No reveals in this log"));
    }
    for (index, p) in g.plays.iter().enumerate() {
        let who = if p.mine { "You" } else { "Rival" };
        let card = lib.card(&p.key);
        let name = card.map_or(p.key.as_str(), |c| c.name.as_str());
        let mut play = row![
            figure(format!("R{}", p.turn)).width(32),
            note(who)
                .color(if p.mine { BRASS } else { LIGHT })
                .width(36),
            container(card_identity(
                card,
                label(name).width(Fill),
                Some(Position::Left)
            ))
            .width(if show_ability {
                iced::Length::Fixed(226.)
            } else {
                Fill
            }),
            container(play_location(g, index)).width(168)
        ]
        .spacing(8)
        .align_y(Center);
        if show_ability {
            play = play.push(note(card.map_or("", |c| c.ability.as_str())).width(Fill));
        }
        reveals = reveals.push(play);
    }
    if g.keys.is_empty() {
        return reveals;
    }
    let mut deck = column![row![
        label("Starting deck").font(BOLD),
        horizontal_space(),
        note("Mana")
    ]]
    .spacing(6);
    for k in &g.keys {
        let card = lib.card(k);
        let name = card.map_or(k.as_str(), |c| c.name.as_str());
        deck = deck.push(
            row![
                card_identity(card, label(name).width(Fill), Some(Position::Left)),
                figure(card.map(mana).unwrap_or_default()).width(30)
            ]
            .spacing(8)
            .align_y(Center),
        );
    }
    if alongside {
        column![row![reveals, deck.width(264)].spacing(32)]
    } else {
        column![reveals, line(), deck]
    }
}
fn match_ids(app: &Desk) -> Vec<usize> {
    let lib = &app.library;
    let q = app.query.to_lowercase();
    lib.games
        .iter()
        .enumerate()
        .filter(|(_, g)| {
            let mode = match app.filter {
                1 => g.queue == "Ranked",
                2 => g.queue == "Casual",
                _ => true,
            };
            mode && (contains(&g.deck, &q)
                || contains(&g.ended, &q)
                || g.keys.iter().any(|k| contains(lib.name(k), &q)))
        })
        .map(|(i, _)| i)
        .collect()
}

pub(crate) fn selection(app: &Desk) -> (usize, Option<usize>) {
    let ids = match app.page {
        Page::Collection | Page::Builder => card_ids(app),
        Page::Decks => deck_ids(app),
        Page::Matches => match_ids(app),
    };
    (ids.len(), selected(app, &ids))
}

fn matches(app: &Desk) -> View<'_> {
    let lib = &app.library;
    let toggle: View<'_> = if app.demo {
        note("Sample mode · connect your Origins TCG folder to toggle match logging.")
            .color(DIM)
            .into()
    } else if lib.logging {
        tab("Turn off match logging", Msg::Logging(false), false).into()
    } else {
        primary("Enable match logging", Msg::Logging(true)).into()
    };
    if lib.games.is_empty() {
        let message = if lib.logging {
            "Logging is enabled in CompanionFiles.ini. Restart Origins TCG, then finish a match. If your game build writes a MatchLog file, it will appear here."
        } else {
            "Enable match logging, restart Origins TCG and finish a match. Earlier games can only be imported if the game saved their logs."
        };
        let setup = column![
            title("No completed matches yet"),
            label(message),
            toggle,
            line(),
            note("Only the MatchLog setting changes. Logs and match history stay on this device."),
            column![
                label("Import folder").font(BOLD),
                figure(lib.root.join("MatchLog").display().to_string())
            ]
            .spacing(4)
        ]
        .spacing(16);
        return container(container(setup).padding(24).width(496).style(panel))
            .center(Fill)
            .into();
    }
    let ids = match_ids(app);
    let chosen = selected(app, &ids);
    let r = Record::from_games(ids.iter().map(|&i| &lib.games[i]));
    let summary = row![
        metric("Games", ids.len().to_string()),
        metric("Wins", r.wins.to_string()),
        metric("Losses", r.losses.to_string()),
        metric("Other", r.other.to_string()),
        metric("Win rate", r.rate())
    ]
    .spacing(16);
    let mut rows = column![];
    for i in ids {
        let g = &lib.games[i];
        let r = column![
            row![
                label(&g.deck).width(Fill),
                note(&g.outcome).color(result_color(&g.outcome))
            ],
            figure(format!("{} UTC   ·   {}", g.date(), g.queue))
        ]
        .spacing(4);
        rows = rows.push(action(r, Msg::Select(i), chosen == Some(i)).width(Fill));
    }
    let left = column![
        summary,
        note("Win rate counts wins and losses only"),
        controls(app, "Deck, card or date", &[]),
        row![
            tab("All", Msg::Filter(0), app.filter == 0),
            tab("Ranked", Msg::Filter(1), app.filter == 1),
            tab("Casual", Msg::Filter(2), app.filter == 2)
        ]
        .spacing(6),
        list(rows),
        toggle
    ]
    .spacing(12);
    sidebar_panel(
        left,
        responsive(move |size| {
            let details = match chosen {
                Some(i) => match_info(app, i, size.width),
                None => column![
                    title("No matching games"),
                    note("Try another deck, card, date or queue.")
                ],
            };
            details.spacing(12).width(Fill).padding(16).into()
        }),
    )
}
fn update_modal(release: &update::Release) -> View<'_> {
    let mut notes = column![].spacing(8);
    for (i, item) in release.notes.iter().enumerate() {
        match item {
            update::Note::Heading(text) => {
                if i > 0 {
                    notes = notes.push(vertical_space().height(4));
                }
                notes = notes.push(label(text).font(BOLD).color(BRASS));
            }
            update::Note::Bullet(text) => {
                notes = notes.push(
                    row![note("•").color(BRASS), note(text).width(Fill)]
                        .spacing(8),
                );
            }
            update::Note::Paragraph(text) => {
                notes = notes.push(note(text));
            }
        }
    }
    let header = column![
        title(format!("Update available: v{}", release.version)),
        note(format!("You are running v{}", update::current_version())).color(LIGHT),
    ]
    .spacing(4);
    let changelog = container(
        scrollable(notes.padding(iced::Padding::default().right(8))).height(Length::Shrink),
    )
    .max_height(320);
    let footer = row![
        tab("Skip this version", Msg::SkipUpdate, false),
        horizontal_space(),
        tab("Later", Msg::DismissUpdate, false),
        primary("Download update", Msg::OpenDownload),
    ]
    .spacing(8)
    .align_y(Center);
    let card = opaque(
        container(column![header, line(), changelog, line(), footer].spacing(16))
            .width(540)
            .padding(24)
            .style(|_| container::Style {
                background: Some(PANEL.into()),
                border: border::rounded(10).width(1).color(BRASS),
                ..Default::default()
            }),
    );
    opaque(
        mouse_area(
            container(card)
                .center(Fill)
                .width(Fill)
                .height(Fill)
                .padding(24)
                .style(|_| container::background(Color::from_rgba(0.0, 0.0, 0.0, 0.72))),
        )
        .on_press(Msg::DismissUpdate),
    )
}

pub fn view(app: &Desk) -> View<'_> {
    let lib = &app.library;
    let status: View<'_> = if app.demo {
        note("Sample library").color(BRASS).into()
    } else if app.art_sync.active {
        note(format!(
            "Artwork {}/{}…",
            app.art_sync.done, app.art_sync.total
        ))
        .color(BRASS)
        .into()
    } else if app.art_sync.failed > 0 {
        tab("Retry artwork", Msg::RetryArt, false).into()
    } else {
        note("Local library").color(DIM).into()
    };
    let mut nav = row![
        title("Origins Desk").width(176),
        navigation("Cards", Page::Collection, app.page),
        navigation("Decks", Page::Decks, app.page),
        navigation("Builder", Page::Builder, app.page),
        navigation("Matches", Page::Matches, app.page),
        horizontal_space(),
        status,
    ]
    .spacing(6)
    .padding([0, 24])
    .align_y(Center);
    if crate::macos_access::can_pick_folder() {
        nav = nav.push(tab(
            if app.demo {
                "Connect folder…"
            } else {
                "Folder…"
            },
            Msg::PickFolder,
            app.demo,
        ));
    }
    if let Some(release) = &app.update {
        nav = nav.push(
            action(
                label(format!("Update v{}", release.version)).color(BRASS),
                Msg::ShowUpdate,
                true,
            )
            .padding([8, 9]),
        );
    }
    nav = nav.push(tab(
        if app.loading { "Reading…" } else { "Refresh" },
        Msg::Refresh,
        false,
    ));
    let mut body = column![].spacing(12).padding([16, 24]);
    if let Some(e) = &app.error
        && !lib.cards.is_empty()
    {
        body = body.push(note(e).color(LOSS));
    }
    if lib.skipped > 0 {
        body = body.push(
            note(format!(
                "{} unreadable match logs · will retry",
                lib.skipped
            ))
            .color(LOSS),
        );
    }
    if lib.extra > 0 {
        body = body.push(note(format!(
            "{} owned entries outside the active catalog",
            lib.extra
        )));
    }
    body = match app.page {
        Page::Builder if !lib.cards.is_empty() => body.push(builder::view(app)),
        _ if lib.cards.is_empty() && app.loading => body.push(note("Reading the game catalog…")),
        _ if lib.cards.is_empty() => {
            let mut actions = row![].spacing(10).align_y(Center);
            if crate::macos_access::can_pick_folder() {
                actions = actions.push(primary("Choose Origins TCG folder…", Msg::PickFolder));
                actions = actions.push(tab("Explore sample data", Msg::LoadSample, false));
                actions = actions.push(tab("Refresh", Msg::Refresh, false));
            } else {
                actions = actions.push(primary("Refresh library", Msg::Refresh));
                actions = actions.push(tab("Explore sample data", Msg::LoadSample, false));
            }
            let mut setup = column![
                title("Connect your Origins TCG library"),
                label(
                    "Open your collection once in Origins TCG so the game caches your cards and decks, then connect the local game data folder."
                ),
            ]
            .spacing(12);
            if let Some(e) = &app.error {
                setup = setup.push(note(e).color(LOSS));
            }
            setup = setup
                .push(actions)
                .push(line())
                .push(
                    column![
                        label("Default game folder").font(BOLD),
                        figure(crate::macos_access::default_game_folder_hint()),
                        note("No game installed yet? Use Explore sample data to preview Cards, Decks, Builder and Match Timelines.")
                    ]
                    .spacing(4),
                );
            body.push(
                container(container(setup).padding(24).width(560).style(panel)).center(Fill),
            )
        }
        Page::Builder => body.push(builder::view(app)),
        Page::Collection => body.push(collection(app)),
        Page::Decks => body.push(decks(app)),
        Page::Matches => body.push(matches(app)),
    };
    let base: View<'_> = container(column![
        container(nav).style(|_| container::background(PANEL)),
        line(),
        body.width(Fill).height(Fill)
    ])
    .width(Fill)
    .height(Fill)
    .style(|_| container::background(BG))
    .into();
    if app.show_update
        && let Some(release) = &app.update
    {
        stack![base, update_modal(release)].into()
    } else {
        base
    }
}
