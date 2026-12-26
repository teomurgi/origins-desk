use super::{Game, events, key};
use crate::data::{Library, plain_description};
use anyhow::Result;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use serde_json::Value;
use std::{borrow::Cow, collections::HashMap, path::PathBuf, sync::OnceLock};

// Keep the full journal out of collection searches and recurring summary reads.
#[derive(Clone, Debug, Default)]
pub(crate) struct Recording {
    source: Source,
    timeline: OnceLock<Result<Vec<Event>, String>>,
}

#[derive(Clone, Debug, Default)]
enum Source {
    #[default]
    Missing,
    Stored(PathBuf),
    Inline(String),
}

impl Recording {
    pub(super) fn stored(path: &str) -> Self {
        Self {
            source: Source::Stored(path.into()),
            ..Self::default()
        }
    }

    pub(crate) fn inline(input: String) -> Self {
        Self {
            source: Source::Inline(input),
            ..Self::default()
        }
    }
}

// A library scan uses one journal. Analytics can stream it without caching UI timelines.
#[derive(Default)]
pub(crate) struct RecordingReader(Option<Connection>);

impl RecordingReader {
    pub fn read<'a>(&mut self, game: &'a Game) -> Result<Option<Cow<'a, str>>> {
        match &game.recording.source {
            Source::Missing => Ok(None),
            Source::Inline(input) => Ok(Some(Cow::Borrowed(input))),
            Source::Stored(path) => {
                let db = match &self.0 {
                    Some(db) => db,
                    None => self.0.insert(Connection::open_with_flags(
                        path,
                        OpenFlags::SQLITE_OPEN_READ_ONLY,
                    )?),
                };
                let input = db
                    .prepare_cached("SELECT jsonl FROM recordings WHERE id=?")?
                    .query_row([&game.id], |r| r.get(0))?;
                Ok(Some(Cow::Owned(input)))
            }
        }
    }
}

impl Game {
    pub(crate) fn events(&self, lib: &Library) -> Result<&[Event], &str> {
        self.recording
            .timeline
            .get_or_init(|| {
                RecordingReader::default()
                    .read(self)
                    .and_then(|input| timeline(input.as_deref().unwrap_or_default(), lib))
                    .map_err(|e| e.to_string())
            })
            .as_deref()
            .map_err(String::as_str)
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Event {
    pub round: u64,
    pub side: Option<&'static str>,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_from: Option<Position>,
    pub raw: Value,
}

impl Event {
    pub fn kind(&self) -> &str {
        self.raw["t"].as_str().unwrap_or("unknown")
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Position {
    pub lane: u64,
    pub space: Option<u64>,
}

impl Position {
    fn read(pos: &Value) -> Option<Self> {
        Some(Self {
            lane: pos["location"].as_u64()?.checked_add(1)?,
            space: pos["space"].as_u64().and_then(|n| n.checked_add(1)),
        })
    }
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("—")
}

fn value(v: &Value) -> String {
    match v {
        Value::Null => "—".into(),
        Value::String(s) => s.clone(),
        _ => v.to_string(),
    }
}

fn name(card: &Value, lib: &Library) -> String {
    card["name"]
        .as_str()
        .or_else(|| key(card).map(|k| lib.name(k)))
        .map(str::to_owned)
        .unwrap_or_else(|| format!("#{}", value(&card["id"])))
}

fn side(seat: &Value, local: usize) -> Option<&'static str> {
    match seat.as_u64()? {
        n if n == local as u64 => Some("You"),
        0 | 1 => Some("Rival"),
        _ => None,
    }
}

fn players(e: &Value, local: usize) -> String {
    let mut lines = vec![format!(
        "{} · {} · {} v{} (build {})",
        text(&e["rules"]),
        text(&e["arena"]),
        text(&e["game"]),
        text(&e["version"]),
        value(&e["build"])
    )];
    for p in e["players"].as_array().into_iter().flatten() {
        lines.push(format!(
            "{}: {} · {} · {}",
            side(&p["seat"], local).unwrap_or("Player"),
            text(&p["name"]),
            text(&p["rank"]),
            text(&p["commander"]["name"])
        ));
    }
    lines.join("\n")
}

fn phase(e: &Value, local: usize) -> String {
    let mut lines = vec![text(&e["phase"]).replace('_', " ")];
    for (who, i) in [("You", local), ("Rival", 1 - local)] {
        let mana = if e["mana"][i].is_null() {
            String::new()
        } else {
            format!(
                " · Mana {}/{}",
                value(&e["mana"][i]),
                value(&e["maxMana"][i])
            )
        };
        lines.push(format!(
            "{who}: Hand {} · Deck {}{mana} · Barriers {}",
            value(&e["hand"][i]),
            value(&e["deck"][i]),
            value(&e["towers"][i])
        ));
    }
    lines.join("\n")
}

fn progression(e: &Value) -> String {
    let mut parts = vec![text(&e["outcome"]).to_owned()];
    for (key, label) in [
        ("rank", "Rank"),
        ("tier", "Tier"),
        ("vp", "VP"),
        ("prestigeLevel", "Prestige"),
        ("prestigeXp", "XP"),
    ] {
        let stat = &e[key];
        if !stat.is_null() {
            let mut part = format!("{label} {}", value(&stat["before"]));
            if stat["after"] != stat["before"] {
                part.push_str(&format!(" to {}", value(&stat["after"])));
            }
            parts.push(part);
        }
    }
    parts.join(" · ")
}

#[derive(Default)]
pub(crate) struct Positions(HashMap<u64, Position>);

impl Positions {
    pub fn update(
        &mut self,
        kind: &str,
        id: Option<u64>,
        raw: &Value,
    ) -> (Option<Position>, Option<Position>) {
        let pos = Position::read(raw);
        let Some(id) = id else { return (None, pos) };
        let old = match kind {
            "move" | "kill" | "draw" => self.0.remove(&id),
            _ => None,
        };
        if matches!(kind, "place" | "summon" | "reveal" | "transform" | "move")
            && let Some(p) = pos
        {
            self.0.insert(id, p);
        }
        (old, pos)
    }
}

#[derive(Default)]
struct Board {
    names: HashMap<u64, String>,
    positions: Positions,
    locations: HashMap<u64, String>,
}

impl Board {
    fn entity(&self, id: &Value) -> String {
        let Some(id) = id.as_u64() else {
            return "Unknown".into();
        };
        self.names
            .get(&id)
            .map_or_else(|| format!("#{id}"), |s| format!("{s} #{id}"))
    }

    fn position(&self, pos: Option<Position>) -> String {
        let Some(pos) = pos else {
            return "Unknown position".into();
        };
        let mut label = format!("Lane {}", pos.lane);
        if let Some(location) = self.locations.get(&pos.lane) {
            label.push_str(&format!(" ({location})"));
        }
        if let Some(space) = pos.space {
            label.push_str(&format!(", space {space}"));
        }
        label
    }

    fn event(&mut self, e: Value, round: u64, local: usize, lib: &Library) -> Event {
        let card = &e["card"];
        let id = card.as_u64().or_else(|| card["id"].as_u64());
        let kind = e["t"].as_str().unwrap_or_default();
        let (previous, pos) = self.positions.update(kind, id, &e["pos"]);
        let moved_from = previous.filter(|_| kind == "move");
        let detail = match kind {
            "match" => players(&e, local),
            "phase" => phase(&e, local),
            "mulligan" => e["cards"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| name(c, lib))
                .collect::<Vec<_>>()
                .join(", "),
            "location" => {
                let title = text(&e["name"]);
                let lane = e["index"].as_u64().and_then(|i| i.checked_add(1));
                let mut label = title.to_owned();
                if let Some(lane) = lane {
                    let old = self.locations.insert(lane, title.into());
                    label = format!(
                        "Lane {lane} · {}{title}",
                        old.map(|s| format!("{s} replaced by ")).unwrap_or_default()
                    );
                }
                if let Some(effect) = e["description"].as_str() {
                    label.push_str(&format!("\n{}", plain_description(effect)));
                }
                label
            }
            "draw" | "place" | "summon" | "reveal" | "transform" => {
                let mut label = name(card, lib);
                if let Some(id) = id {
                    let old = self.names.insert(id, label.clone());
                    if kind == "transform"
                        && let Some(old) = old
                    {
                        label = format!("{old} became {label}");
                    }
                    label.push_str(&format!(" #{id}"));
                }
                if let Some(origin) = e["from"].as_str() {
                    label.push_str(&format!(" · {origin}"));
                }
                if pos.is_some() {
                    label.push_str(&format!(" · {}", self.position(pos)));
                }
                label
            }
            "move" => {
                format!(
                    "{} · {} to {}",
                    self.entity(card),
                    self.position(moved_from),
                    self.position(pos)
                )
            }
            "damage" => format!(
                "{} dealt {} damage to {}",
                self.entity(&e["source"]),
                value(&e["amount"]),
                self.entity(&e["target"])
            ),
            "kill" => {
                let mut label = self.entity(card);
                if let Some(pos) = previous {
                    label.push_str(&format!(" · {}", self.position(Some(pos))));
                }
                label
            }
            "tower" => {
                if let Some(id) = id {
                    self.names.insert(id, "Barrier".into());
                }
                format!("{} · {} health", self.entity(card), value(&e["health"]))
            }
            "emote" => value(&e["key"]),
            "end" => {
                let mut label = format!("{} · {}", text(&e["outcome"]), text(&e["reason"]));
                if let Some(s) = e["durationS"].as_u64() {
                    label.push_str(&format!(" · {}m {}s", s / 60, s % 60));
                }
                label
            }
            "result" => progression(&e),
            _ => "Additional game event".into(),
        };
        Event {
            round,
            side: side(&e["seat"], local),
            detail,
            moved_from,
            raw: e,
        }
    }
}

fn timeline(input: &str, lib: &Library) -> Result<Vec<Event>> {
    let mut board = Board::default();
    let mut round = 0;
    let mut local = 0;
    let mut rows = vec![];
    for event in events(input) {
        let e = event?;
        if e["t"] == "match" {
            local = usize::from(e["localSeat"] == 1);
        }
        round = e["round"].as_u64().unwrap_or(round);
        rows.push(board.event(e, round, local, lib));
    }
    Ok(rows)
}
