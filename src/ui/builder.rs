use super::{
    BOLD, BRASS, DIM, LIGHT, LOSS, Stack, View, WIN, action, card_browser, card_identity, card_tip,
    entry, figure, label, line, mana, mana_curve, menu_style, meter, note, ownership, panel,
    picker, primary, rarity_color, split, tab, title,
};
use crate::{
    CardGroup, Desk, Msg,
    builder::{BASE_SLOTS, Counts, DECK_SIZE, Edit, Saved, legendary},
    data::Collectible,
};
use iced::{
    Alignment::Center,
    Fill,
    widget::{column, horizontal_space, pick_list, row, tooltip},
};
use std::borrow::Cow;

fn preview<'a>(app: &Desk, card: &'a Collectible, counts: &Counts) -> Stack<'a> {
    let mut stats = row![note("Mana"), label(mana(card)).font(BOLD)]
        .spacing(6)
        .align_y(Center);
    for (name, value) in [("Power", card.power), ("Health", card.health)] {
        if let Some(value) = value {
            stats = stats
                .push(horizontal_space())
                .push(note(name))
                .push(label(value.to_string()).font(BOLD));
        }
    }
    let mut info = column![
        card_identity(
            Some(card),
            column![
                title(&card.name),
                figure(format!(
                    "{} · {} · {}",
                    card.rarity,
                    card.kind,
                    ownership(card)
                ))
                .color(rarity_color(&card.rarity))
            ]
            .spacing(2)
            .width(Fill),
            Some(tooltip::Position::Left),
        ),
        stats
    ]
    .spacing(10);
    if !card.ability.is_empty() {
        info = info.push(label(&card.ability).size(16));
    }
    if app.builder.draft.keys.contains(&card.key) {
        info.push(tab(
            "Remove from deck",
            Msg::Build(Edit::Remove(card.key.clone())),
            false,
        ))
    } else if counts.has_slot(card) {
        info.push(primary(
            if legendary(card) {
                "Add Legendary"
            } else {
                "Add 2 copies"
            },
            Msg::Build(Edit::Add(card.key.clone())),
        ))
    } else {
        info.push(
            note(if legendary(card) {
                "Remove your Legendary to add another."
            } else {
                "Remove a base card to free a slot."
            })
            .color(BRASS),
        )
    }
}

pub(super) fn view(app: &Desk) -> View<'_> {
    let lib = &app.library;
    let builder = &app.builder;
    let draft = &builder.draft;
    let counts = draft.counts(lib);
    let complete = counts.complete();
    let (stats, left, chosen) = card_browser(app);
    let mut status = row![
        figure(format!("{} / {DECK_SIZE} cards", counts.size())).color(BRASS),
        horizontal_space(),
        note(if complete { "Complete" } else { "Incomplete" }).color(if complete {
            WIN
        } else {
            DIM
        })
    ]
    .spacing(8)
    .align_y(Center);
    if counts.unavailable > 0 {
        status = status.push(note(format!("{} unavailable", counts.unavailable)).color(LOSS));
    }
    let code_error = counts.code_error();
    let copy_code = Msg::Build(Edit::CopyCode);
    let copy_button = action(
        label("Copy deck code").color(if code_error.is_none() { LIGHT } else { DIM }),
        copy_code.clone(),
        false,
    )
    .padding([8, 9])
    .on_press_maybe(code_error.is_none().then_some(copy_code));
    let copy_hint = note(code_error.unwrap_or(if complete {
        "Paste into Origins TCG using Import."
    } else {
        "Copy a partial deck code without filling empty slots."
    }));
    let mut export = row![
        tooltip(copy_button, copy_hint, tooltip::Position::Top)
            .style(panel)
            .padding(8)
    ]
    .spacing(4);
    if !draft.keys.is_empty() {
        export = export.push(
            tooltip(
                tab("Copy list", Msg::Build(Edit::CopyList), false),
                note("Plain text, not a game code"),
                tooltip::Position::Top,
            )
            .style(panel)
            .padding(8),
        );
    }
    let mut right = column![];
    if let Some(card) = chosen {
        right = right.push(preview(app, card, &counts)).push(line());
    }
    right = right
        .push(status)
        .push(meter(counts.size(), DECK_SIZE.max(counts.size()), BRASS))
        .push(export)
        .push(
            label(format!("Legendary   {} / 1", counts.legendary))
                .font(BOLD)
                .color(BRASS),
        );
    for (leaders, count) in [(true, counts.legendary), (false, counts.base)] {
        if !leaders {
            right = right
                .push(line())
                .push(label(format!("Base cards   {count} / {BASE_SLOTS}")).font(BOLD));
        }
        if count == 0 {
            right = right.push(note(if leaders {
                "Add one Legendary to lead the deck."
            } else {
                "Pick up to 12 different cards. Each counts twice."
            }));
        }
        for (key, c) in draft.keys.iter().map(|key| (key, lib.card(key))) {
            if c.is_some_and(legendary) != leaders {
                continue;
            }
            let quantity = if leaders {
                "1×"
            } else if c.is_some() {
                "2×"
            } else {
                "?"
            };
            let name = c.map_or_else(
                || format!("{key} · unavailable").into(),
                |c| Cow::Borrowed(c.name.as_str()),
            );
            right = right.push(
                row![
                    figure(quantity).width(20),
                    card_tip(c, label(name).width(Fill), tooltip::Position::Left),
                    figure(c.map_or_else(|| "—".into(), mana)).width(24),
                    tab("Remove", Msg::Build(Edit::Remove(key.clone())), false)
                ]
                .spacing(6)
                .align_y(Center),
            );
        }
    }
    if counts.size() > 0 {
        right = right
            .push(line())
            .push(mana_curve(counts.mana, counts.total_mana));
    }

    let mut toolbar = row![
        label("Deck name").font(BOLD),
        entry("Name your draft", &draft.name).on_input(|name| Msg::Build(Edit::Name(name)))
    ]
    .align_y(Center)
    .spacing(8);
    if !builder.saved.is_empty() {
        toolbar = toolbar.push(
            pick_list(
                builder.saved.iter().collect::<Vec<_>>(),
                builder.current(),
                |saved: &Saved| Msg::Build(Edit::Open(saved.id())),
            )
            .placeholder("Open local draft")
            .width(176)
            .text_size(14)
            .padding([8, 10])
            .style(picker)
            .menu_style(menu_style),
        );
    }
    toolbar = toolbar.push(tab("New draft", Msg::Build(Edit::New), false));
    if builder.dirty() {
        toolbar = toolbar.push(tab("Discard changes", Msg::Build(Edit::Discard), false));
    }
    toolbar = toolbar.push(tab("Save draft", Msg::Build(Edit::Save), true));
    let message = builder
        .feedback
        .as_ref()
        .map(|(ok, text)| note(text).color(if *ok { WIN } else { LOSS }))
        .unwrap_or_else(|| {
            note(if builder.dirty() {
                "Unsaved changes · Builder drafts do not modify in-game decks."
            } else {
                "Local drafts · 1 Legendary + 12 different base cards."
            })
        });
    let mut groups = row![].spacing(4).align_y(Center);
    for (name, group) in [
        ("All types", CardGroup::All),
        ("Legendary", CardGroup::Legendary),
        ("Units", CardGroup::Units),
        ("Spells", CardGroup::Spells),
    ] {
        groups = groups.push(tab(name, Msg::Group(group), app.group == group));
    }
    column![
        toolbar,
        row![groups, horizontal_space(), message]
            .spacing(12)
            .align_y(Center),
        line(),
        stats,
        split(left, right, 312.)
    ]
    .spacing(10)
    .height(Fill)
    .into()
}
