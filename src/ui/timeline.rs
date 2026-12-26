use super::{
    BOLD, BRASS, DIM, LIGHT, Stack, View, action, figure, label, line, menu_style, note, picker,
};
use crate::{Desk, Msg, history::Event};
use iced::{
    Alignment::Center,
    Fill, Padding,
    widget::{column, horizontal_space, pick_list, row},
};
use std::{collections::BTreeSet, fmt};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Round(Option<u64>);

impl fmt::Display for Round {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            None => f.write_str("All rounds"),
            Some(0) => f.write_str("Opening"),
            Some(n) => write!(f, "Round {n}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Kind<'a>(Option<&'a str>);

impl fmt::Display for Kind<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(kind) = self.0 else {
            return f.write_str("All events");
        };
        if kind == "tower" {
            return f.write_str("Barrier");
        }
        let mut chars = kind.chars();
        if let Some(first) = chars.next() {
            write!(f, "{}{}", first.to_ascii_uppercase(), chars.as_str())?;
        }
        Ok(())
    }
}

pub(super) fn view<'a>(app: &'a Desk, events: &'a [Event]) -> (View<'a>, Stack<'a>) {
    let mut rounds = BTreeSet::new();
    let mut kinds = BTreeSet::new();
    for event in events {
        rounds.insert(event.round);
        kinds.insert(event.kind());
    }
    let rounds = std::iter::once(Round(None))
        .chain(rounds.into_iter().map(|n| Round(Some(n))))
        .collect::<Vec<_>>();
    let mut sorted_kinds = kinds.into_iter().map(|k| Kind(Some(k))).collect::<Vec<_>>();
    sorted_kinds.sort_by_key(ToString::to_string);
    let kinds = std::iter::once(Kind(None))
        .chain(sorted_kinds)
        .collect::<Vec<_>>();
    let filters = row![
        pick_list(rounds, Some(Round(app.event_round)), |r| Msg::EventRound(
            r.0
        ))
        .width(124)
        .text_size(13)
        .padding([8, 10])
        .style(picker)
        .menu_style(menu_style),
        pick_list(kinds, Some(Kind(app.event_type.as_deref())), |k| {
            Msg::EventType(k.0.map(str::to_owned))
        })
        .width(126)
        .text_size(13)
        .padding([8, 10])
        .style(picker)
        .menu_style(menu_style),
    ]
    .spacing(6);
    let mut rows = column![].width(Fill).padding(Padding::default().right(12));
    let mut round = None;
    for (i, event) in events.iter().enumerate() {
        if app.event_round.is_some_and(|r| r != event.round)
            || app.event_type.as_deref().is_some_and(|k| k != event.kind())
        {
            continue;
        }
        if round != Some(event.round) {
            if round.is_some() {
                rows = rows.push(line());
            }
            round = Some(event.round);
            rows = rows.push(
                row![
                    label(Round(round).to_string()).font(BOLD).color(BRASS),
                    horizontal_space(),
                    figure("UTC · Select an event for details").color(DIM),
                ]
                .align_y(Center)
                .padding([8, 6]),
            );
        }
        let time = event.raw["utc"]
            .as_str()
            .and_then(|s| s.get(11..19))
            .unwrap_or("—");
        let expanded = app.expanded_event == Some(i);
        let mut content = column![
            row![
                figure(time).width(66),
                figure(Kind(Some(event.kind())).to_string())
                    .font(BOLD)
                    .width(86),
                figure(event.side.unwrap_or("—"))
                    .width(42)
                    .color(if event.side == Some("You") {
                        BRASS
                    } else {
                        LIGHT
                    }),
                label(&event.detail).width(Fill),
                figure(if expanded { "−" } else { "+" }).width(12),
            ]
            .spacing(8)
        ]
        .spacing(10)
        .width(Fill);
        if expanded {
            content = content
                .push(line())
                .push(
                    figure(format!("Event {} · Game log (positions start at 0)", i + 1))
                        .color(BRASS),
                )
                .push(figure(serde_json::to_string_pretty(&event.raw).unwrap()).width(Fill));
        }
        rows = rows.push(
            action(content, Msg::EventDetails(i), expanded)
                .padding([8, 6])
                .width(Fill),
        );
    }
    if round.is_none() {
        rows = rows.push(note(
            "No events match these filters. Try another round or event type.",
        ));
    }
    (filters.into(), rows)
}
