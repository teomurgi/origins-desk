use super::{Analytics, Side, query};
use crate::{
    data::Library,
    history::{self, Game, Positions, Record, RecordingReader},
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Report {
    Damage,
    Movement,
    Performance,
}

// Games are processed consecutively. Copies and repeated events share one outcome.
#[derive(Default)]
struct Sample {
    last: Option<usize>,
    record: Record,
}

impl Sample {
    fn add(&mut self, index: usize, game: &Game) {
        if self.last != Some(index) {
            self.last = Some(index);
            self.record.add(game);
        }
    }

    fn games(&self) -> usize {
        self.record.wins + self.record.losses + self.record.other
    }

    fn json(&self) -> Value {
        query::record_value(&self.record)
    }
}

#[derive(Default, Serialize)]
struct Damage {
    dealt: u64,
    taken: u64,
    source_events: usize,
    target_events: usize,
}

#[derive(Default)]
struct Moves {
    total: usize,
    across_lanes: usize,
    within_lane: usize,
    unknown_route: usize,
    routes: BTreeMap<(u64, u64), usize>,
}

impl Moves {
    fn add(&mut self, route: Option<(u64, u64)>) {
        self.total += 1;
        if let Some((from, to)) = route {
            *self.routes.entry((from, to)).or_default() += 1;
            if from == to {
                self.within_lane += 1
            } else {
                self.across_lanes += 1
            }
        } else {
            self.unknown_route += 1;
        }
    }

    fn json(&self) -> Value {
        let routes: Vec<_> = self
            .routes
            .iter()
            .map(|(&(from, to), count)| json!({"from_lane":from,"to_lane":to,"moves":count}))
            .collect();
        json!({"moves":self.total,"across_lanes":self.across_lanes,"within_lane":self.within_lane,
            "unknown_route":self.unknown_route,"routes":routes})
    }
}

#[derive(Default)]
struct CardStats {
    name: Option<String>,
    starting: Sample,
    revealed: Sample,
    reveals: usize,
    drawn: Sample,
    summoned: Sample,
    moved: Sample,
    dealt_damage: Sample,
    damage_games: Sample,
    damage: Damage,
    moves: Moves,
}

impl CardStats {
    fn rank(&self, report: Report) -> (u64, u64) {
        match report {
            Report::Damage => (self.damage.dealt, self.damage.taken),
            Report::Movement => (self.moves.total as u64, self.moves.across_lanes as u64),
            Report::Performance => (self.revealed.games() as u64, self.starting.games() as u64),
        }
    }

    fn row(&self, report: Report, side: Side) -> Value {
        match report {
            Report::Damage => json!({"damage":self.damage,"games":self.damage_games.games(),
                "games_dealing_damage":self.dealt_damage.games()}),
            Report::Movement => {
                let mut row = self.moves.json();
                row["games"] = json!(self.moved.games());
                row
            }
            Report::Performance => json!({
                "starting_deck":(side==Side::You).then(|| self.starting.json()),
                "reveals":self.reveals,"when_revealed":self.revealed.json(),
                "when_drawn":self.drawn.json(),"when_summoned":self.summoned.json(),
                "when_moved":self.moved.json(),"when_dealing_damage":self.dealt_damage.json()
            }),
        }
    }
}

type Identity = (Side, String);

#[derive(Default)]
struct Analysis {
    cards: BTreeMap<Identity, CardStats>,
    recorded: usize,
    damage: u64,
    unknown_source: u64,
    unknown_target: u64,
    unknown_mover: usize,
}

impl Analysis {
    fn game(&mut self, index: usize, g: &Game, input: Option<&str>, report: Report) -> Result<()> {
        // Summary-only journals still have reliable starting lists and reveals.
        if report == Report::Performance {
            for k in &g.keys {
                self.cards
                    .entry((Side::You, k.clone()))
                    .or_default()
                    .starting
                    .add(index, g);
            }
            for p in &g.plays {
                let side = if p.mine { Side::You } else { Side::Rival };
                let stats = self.cards.entry((side, p.key.clone())).or_default();
                stats.revealed.add(index, g);
                stats.reveals += 1;
            }
        }
        let Some(input) = input else { return Ok(()) };
        self.recorded += 1;
        let mut local = None;
        let mut actors = HashMap::<u64, Identity>::new();
        let mut positions = Positions::default();
        for event in history::events(input) {
            let e = event?;
            let kind = e["t"].as_str().unwrap_or_default();
            let card = &e["card"];
            let id = card.as_u64().or_else(|| card["id"].as_u64());
            let side = e["seat"]
                .as_u64()
                .zip(local)
                .map(|(seat, me)| if seat == me { Side::You } else { Side::Rival });
            let route = if report == Report::Movement {
                let (from, to) = positions.update(kind, id, &e["pos"]);
                from.zip(to).map(|(a, b)| (a.lane, b.lane))
            } else {
                None
            };
            match kind {
                "match" => local = e["localSeat"].as_u64(),
                "draw" | "place" | "summon" | "reveal" | "transform" => {
                    let Some(id) = id else { continue };
                    let owner = side.or_else(|| actors.get(&id).map(|a| a.0));
                    let (Some(key), Some(owner)) = (history::key(card), owner) else {
                        actors.remove(&id);
                        continue;
                    };
                    let identity = (owner, key.to_owned());
                    let stats = self.cards.entry(identity.clone()).or_default();
                    if stats.name.is_none() {
                        stats.name = card["name"].as_str().map(str::to_owned);
                    }
                    if report == Report::Performance {
                        match kind {
                            "draw" => stats.drawn.add(index, g),
                            "summon" => stats.summoned.add(index, g),
                            _ => {}
                        }
                    }
                    actors.insert(id, identity);
                }
                "damage" if report != Report::Movement => {
                    let Some(amount) = e["amount"].as_u64() else {
                        continue;
                    };
                    self.damage += amount;
                    let lookup = |field: &str| e[field].as_u64().and_then(|id| actors.get(&id));
                    if let Some(stats) = lookup("source").and_then(|k| self.cards.get_mut(k)) {
                        stats.damage.dealt += amount;
                        stats.damage.source_events += 1;
                        stats.damage_games.add(index, g);
                        if amount > 0 {
                            stats.dealt_damage.add(index, g);
                        }
                    } else {
                        self.unknown_source += amount;
                    }
                    if let Some(stats) = lookup("target").and_then(|k| self.cards.get_mut(k)) {
                        stats.damage.taken += amount;
                        stats.damage.target_events += 1;
                        stats.damage_games.add(index, g);
                    } else {
                        self.unknown_target += amount;
                    }
                }
                "move" => {
                    let Some(actor) = id.and_then(|id| actors.get_mut(&id)) else {
                        self.unknown_mover += 1;
                        continue;
                    };
                    if let Some(side) = side
                        && actor.0 != side
                    {
                        actor.0 = side;
                        self.cards.entry(actor.clone()).or_default();
                    }
                    if let Some(stats) = self.cards.get_mut(actor) {
                        stats.moved.add(index, g);
                        if report == Report::Movement {
                            stats.moves.add(route);
                        }
                    }
                }
                "tower" => {
                    if let Some(id) = id {
                        actors.remove(&id);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

pub(super) fn report(lib: &Library, args: Analytics, report: Report) -> Result<Value> {
    let (offset, limit) = (args.matches.offset, args.matches.limit);
    ensure!(args.last_n != Some(0), "last_n must be positive");
    let mut games = query::matching_games(lib, args.matches)?;
    if let Some(n) = args.last_n {
        games.truncate(n);
    }
    let mut reader = RecordingReader::default();
    let mut analysis = Analysis::default();
    for (index, g) in games.iter().enumerate() {
        let input = reader
            .read(g)
            .with_context(|| format!("Cannot read recording {}", g.id))?;
        analysis
            .game(index, g, input.as_deref(), report)
            .with_context(|| format!("Cannot analyze recording {}", g.id))?;
    }
    let focus = args
        .focus
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let mut rows = vec![];
    let mut damage = Damage::default();
    let mut moves = Moves::default();
    for ((side, key), stats) in &analysis.cards {
        if args.side.is_some_and(|s| s != *side) {
            continue;
        }
        let name = stats.name.as_deref().unwrap_or_else(|| lib.name(key));
        if !focus.is_empty()
            && !key.to_lowercase().contains(&focus)
            && !name.to_lowercase().contains(&focus)
        {
            continue;
        }
        match report {
            Report::Damage => {
                if stats.damage_games.last.is_none() {
                    continue;
                }
                damage.dealt += stats.damage.dealt;
                damage.taken += stats.damage.taken;
                damage.source_events += stats.damage.source_events;
                damage.target_events += stats.damage.target_events;
            }
            Report::Movement => {
                if stats.moves.total == 0 {
                    continue;
                }
                moves.total += stats.moves.total;
                moves.across_lanes += stats.moves.across_lanes;
                moves.within_lane += stats.moves.within_lane;
                moves.unknown_route += stats.moves.unknown_route;
                for (&route, &n) in &stats.moves.routes {
                    *moves.routes.entry(route).or_default() += n;
                }
            }
            Report::Performance => {}
        }
        rows.push((*side, key, name, stats));
    }
    rows.sort_unstable_by_key(|(side, key, name, stats)| {
        (Reverse(stats.rank(report)), *name, *side, *key)
    });
    let mut out = query::page(&rows, offset, limit, |(side, key, name, stats)| {
        let mut row = stats.row(report, *side);
        row["side"] = json!(side);
        row["key"] = json!(key);
        row["name"] = json!(name);
        row
    })?;
    out["record"] = query::record(games.iter().copied());
    out["games_with_events"] = json!(analysis.recorded);
    out["games_without_events"] = json!(games.len() - analysis.recorded);
    match report {
        Report::Damage => {
            out["totals"] = json!(damage);
            out["all_selected_games"] = json!({"logged_damage":analysis.damage,"unattributed_source_damage":analysis.unknown_source,"unattributed_target_damage":analysis.unknown_target});
        }
        Report::Movement => {
            out["totals"] = moves.json();
            out["all_selected_games"] = json!({"unattributed_moves":analysis.unknown_mover});
        }
        Report::Performance => out["win_perspective"] = json!("you"),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{Play, Recording};

    fn sample() -> Library {
        let log = r#"{"t":"match","localSeat":1}
{"t":"phase","round":1}
{"t":"reveal","seat":1,"card":{"id":1,"key":"C1_V001","name":"Bear"},"pos":{"location":0,"space":1}}
{"t":"reveal","seat":1,"card":{"id":2,"base":"C1","name":"Bear"},"pos":{"location":2,"space":1}}
{"t":"summon","seat":0,"card":{"id":3,"base":"C1","name":"Bear"}}
{"t":"damage","source":1,"target":3,"amount":5}
{"t":"damage","source":2,"target":99,"amount":0}
{"t":"move","seat":1,"card":1,"pos":{"location":2,"space":0}}
{"t":"move","seat":1,"card":1,"pos":{"location":2,"space":1}}
{"t":"move","seat":0,"card":3,"pos":{"location":1,"space":0}}
{"t":"transform","seat":1,"card":{"id":1,"base":"C2","name":"Wolf"}}
{"t":"damage","source":1,"target":99,"amount":3}
{"t":"damage","source":null,"target":2,"amount":2}"#;
        let mut game = Game {
            queue: "Ranked".into(),
            outcome: "Win".into(),
            keys: vec!["C1".into(), "C1".into()],
            plays: vec![
                Play {
                    turn: 1,
                    mine: true,
                    key: "C1".into(),
                    lane: Some(1)
                };
                2
            ],
            recording: Recording::inline(log.into()),
            ..Default::default()
        };
        let mut games = vec![game.clone()];
        game.outcome = "Loss".into();
        game.recording = Recording::inline(
            r#"{"t":"match","localSeat":0}
{"t":"damage","source":1,"target":3,"amount":4}
{"t":"move","seat":0,"card":1,"pos":{"location":1}}"#
                .into(),
        );
        games.push(game.clone());
        game.queue = "Casual".into();
        game.plays.clear();
        game.recording = Recording::default();
        games.push(game);
        Library {
            games,
            ..Default::default()
        }
    }

    fn run(kind: Report, args: Value) -> Result<Value> {
        report(&sample(), serde_json::from_value(args)?, kind)
    }

    #[test]
    fn damage_follows_transformations_without_leaking_ids_between_games() -> Result<()> {
        let r = run(Report::Damage, json!({"limit":1}))?;
        assert_eq!(
            r["totals"],
            json!({"dealt":8,"taken":7,"source_events":3,"target_events":2})
        );
        assert_eq!(
            r["all_selected_games"],
            json!({"logged_damage":14,"unattributed_source_damage":6,"unattributed_target_damage":7})
        );
        assert_eq!(r["next_offset"], 1);
        assert_eq!(r["items"][0]["damage"]["dealt"], 5);
        let wolf = run(
            Report::Damage,
            json!({"focus":"wolf","side":"you","last_n":1}),
        )?;
        assert_eq!(wolf["totals"]["dealt"], 3);
        assert_eq!(wolf["record"]["games"], 1);
        Ok(())
    }

    #[test]
    fn routes_distinguish_copies_missing_positions_and_side() -> Result<()> {
        let r = run(Report::Movement, json!({"side":"you","focus":"C1"}))?;
        assert_eq!(
            r["totals"]["routes"],
            json!([
                {"from_lane":1,"to_lane":3,"moves":1},
                {"from_lane":3,"to_lane":3,"moves":1}
            ])
        );
        assert_eq!(r["items"][0]["games"], 1);
        assert_eq!(r["all_selected_games"]["unattributed_moves"], 1);
        let rival = run(Report::Movement, json!({"side":"rival"}))?;
        assert_eq!(rival["totals"]["unknown_route"], 1);
        assert_eq!(rival["totals"]["within_lane"], 0);
        Ok(())
    }

    #[test]
    fn records_use_distinct_games_and_keep_summary_only_history() -> Result<()> {
        let r = run(Report::Performance, json!({"focus":"Bear","side":"you"}))?;
        assert_eq!(r["games_without_events"], 1);
        let bear = &r["items"][0];
        assert_eq!(bear["starting_deck"]["games"], 3);
        assert_eq!(bear["when_revealed"]["win_rate"], 0.5);
        assert_eq!(bear["reveals"], 4);
        assert_eq!(bear["when_moved"]["games"], 1);
        assert!(bear["when_drawn"]["win_rate"].is_null());
        let rival = run(
            Report::Performance,
            json!({"side":"rival","queue":"Ranked","card":"C1"}),
        )?;
        assert_eq!(rival["record"]["games"], 2);
        assert_eq!(rival["items"][0]["when_summoned"]["wins"], 1);
        assert!(rival["items"][0]["starting_deck"].is_null());
        assert!(run(Report::Damage, json!({"last_n":0})).is_err());
        assert!(run(Report::Movement, json!({"limit":51})).is_err());
        Ok(())
    }
}
