use super::{Cards, Decks, MatchLookup, Matches, Range};
use crate::{
    builder::{self, Draft},
    data::{Collectible, Deck, Library},
    history::{Game, Record},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub(super) fn page<T>(
    items: &[T],
    offset: Option<usize>,
    limit: Option<usize>,
    render: impl Fn(&T) -> Value,
) -> Result<Value> {
    let offset = offset.unwrap_or(0);
    let limit = limit.unwrap_or(20);
    ensure!((1..=50).contains(&limit), "limit must be 1–50");
    let rows: Vec<_> = items.iter().skip(offset).take(limit).map(render).collect();
    let next = offset + rows.len();
    Ok(
        json!({"total":items.len(), "items":rows, "next_offset":(next < items.len()).then_some(next)}),
    )
}

pub(super) fn record<'a>(games: impl Iterator<Item = &'a Game>) -> Value {
    record_value(&Record::from_games(games))
}

pub(super) fn record_value(r: &Record) -> Value {
    let decided = r.wins + r.losses;
    json!({"games":decided+r.other,"wins":r.wins,"losses":r.losses,"other":r.other,
        "win_rate":(decided>0).then(|| r.wins as f64 / decided as f64)})
}

pub(super) fn overview(lib: &Library) -> Result<Value> {
    let mut rarities = BTreeMap::new();
    let mut owned = 0;
    for c in &lib.cards {
        let count = rarities.entry(&c.rarity).or_insert((0, 0));
        count.0 += 1;
        if !c.variants.is_empty() {
            count.1 += 1;
            owned += 1;
        }
    }
    let progress: Vec<_> = rarities
        .into_iter()
        .map(|(rarity, (total, n))| json!({"rarity":rarity,"total":total,"owned":n}))
        .collect();
    Ok(
        json!({"catalog":lib.cards.len(),"owned":owned,"by_rarity":progress,"unmatched_inventory":lib.extra,
        "game_decks":lib.decks.len(),"saved_drafts":builder::saved_drafts()?.len(),
        "logging_enabled":lib.logging,"skipped_logs":lib.skipped,"record":record(lib.games.iter()),
        "latest_match_utc":lib.games.first().map(|g| &g.ended)}),
    )
}

pub(super) fn card(c: &Collectible) -> Value {
    json!({"key":c.key,"name":c.name,"kind":c.kind,"alignment":c.alignment,"rarity":c.rarity,
        "mana":c.mana,"power":c.power,"health":c.health,"ability":c.ability,
        "owned":!c.variants.is_empty(),"variants":c.variants,"has_art":c.art.is_some()})
}

fn exact(text: &str, filter: &Option<String>) -> bool {
    filter.as_ref().is_none_or(|f| text.eq_ignore_ascii_case(f))
}

fn contains(text: &str, lower: &str) -> bool {
    lower.is_empty() || text.to_lowercase().contains(lower)
}

pub(super) fn cards(lib: &Library, args: Cards) -> Result<Value> {
    let q = args.query.unwrap_or_default().trim().to_lowercase();
    let mana = Range {
        min: args.min_mana,
        max: args.max_mana,
    };
    let power = Range {
        min: args.min_power,
        max: args.max_power,
    };
    let health = Range {
        min: args.min_health,
        max: args.max_health,
    };
    let cards: Vec<_> = lib
        .cards
        .iter()
        .filter(|c| {
            args.owned
                .is_none_or(|owned| owned != c.variants.is_empty())
                && exact(&c.kind, &args.kind)
                && exact(&c.rarity, &args.rarity)
                && exact(c.alignment.as_deref().unwrap_or("Neutral"), &args.alignment)
                && mana.accepts(c.mana)
                && power.accepts(c.power)
                && health.accepts(c.health)
                && c.matches_query(&q)
        })
        .collect();
    page(&cards, args.offset, args.limit, |c| card(c))
}

// A game deck's position changes when other decks are renamed or added.
pub(super) fn deck_id(deck: &Deck) -> String {
    let mut hash = Sha256::new();
    hash.update(&deck.name);
    for key in &deck.keys {
        hash.update([0]);
        hash.update(key);
    }
    let digest = hash.finalize();
    format!(
        "game:{:016x}",
        u64::from_be_bytes(digest[..8].try_into().unwrap())
    )
}

pub(super) fn lookup_deck(lib: &Library, id: &str) -> Result<Draft> {
    if let Some(id) = id.strip_prefix("draft:") {
        let id = id.parse::<i64>().context("Invalid draft ID")?;
        return builder::saved_drafts()?
            .into_iter()
            .find(|d| d.id() == id)
            .map(|d| d.draft)
            .context("Unknown draft. Use search_decks.");
    }
    let source = lib
        .decks
        .iter()
        .find(|d| deck_id(d) == id)
        .context("Unknown game deck. Use search_decks.")?;
    Ok(Draft {
        name: source.name.clone(),
        ..Draft::from_game(source)
    })
}

fn same_list(keys: &[String], game: &Game) -> bool {
    !keys.is_empty() && keys.len() == game.keys.len() && keys.iter().all(|k| game.keys.contains(k))
}

pub(super) fn decks(lib: &Library, args: Decks) -> Result<Value> {
    let q = args.query.unwrap_or_default().to_lowercase();
    let saved = builder::saved_drafts()?;
    let decks: Vec<_> = lib
        .decks
        .iter()
        .map(|d| (deck_id(d), &d.name, &d.keys))
        .chain(
            saved
                .iter()
                .map(|d| (format!("draft:{}", d.id()), &d.draft.name, &d.draft.keys)),
        )
        .filter(|(_, name, keys)| {
            contains(name, &q)
                || keys
                    .iter()
                    .any(|k| contains(k, &q) || contains(lib.name(k), &q))
        })
        .collect();
    page(&decks, args.offset, args.limit, |(id, name, keys)| {
        let draft = Draft {
            name: String::new(),
            keys: (*keys).clone(),
        };
        json!({"id":id,"name":name,"slots":keys.len(),"complete":draft.counts(lib).complete(),
            "record":record(lib.games.iter().filter(|g| same_list(keys,g)))})
    })
}

pub(super) fn deck(lib: &Library, draft: &Draft) -> Value {
    let counts = draft.counts(lib);
    let mut missing = vec![];
    let slots: Vec<_> = draft
        .keys
        .iter()
        .map(|key| {
            let Some(c) = lib.card(key) else {
                return json!({"key":key,"unavailable":true});
            };
            if c.variants.is_empty() {
                missing.push(key);
            }
            let mut slot = card(c);
            slot["copies"] = json!(if builder::legendary(c) { 1 } else { 2 });
            slot
        })
        .collect();
    let code = draft.game_code(lib);
    json!({"name":draft.name,"cards":slots,"unowned_keys":missing,"complete":counts.complete(),
        "legendary_slots":counts.legendary,"base_slots":counts.base,"unavailable":counts.unavailable,
        "rules":"1 Legendary (one copy) and 12 distinct base cards (two copies each)",
        "copies":counts.size(),"mana_curve_by_copy_0_to_8_plus":counts.mana,
        "average_mana_by_copy":(counts.size()>0).then(|| counts.total_mana as f64 / counts.size() as f64),
        "game_code":code.as_ref().ok(),"code_error":code.as_ref().err().map(ToString::to_string),
        "record":record(lib.games.iter().filter(|g| same_list(&draft.keys,g)))})
}

fn summary(g: &Game) -> Value {
    json!({"id":g.id,"ended_utc":g.ended,"queue":g.queue,"deck":g.deck,"outcome":g.outcome,"reason":g.reason,"rounds":g.rounds,"event_count":g.event_count})
}

pub(super) fn matching_games<'a>(lib: &'a Library, args: Matches) -> Result<Vec<&'a Game>> {
    let list = args
        .deck_id
        .as_deref()
        .map(|id| lookup_deck(lib, id))
        .transpose()?;
    let deck = args.deck.unwrap_or_default().to_lowercase();
    let location = args.location.map(|s| s.to_lowercase());
    let card = args.card.map(|s| s.to_lowercase());
    let rival = args.rival_card.map(|s| s.to_lowercase());
    let matches_card = |key: &str, q: &str| contains(key, q) || contains(lib.name(key), q);
    let games: Vec<_> = lib
        .games
        .iter()
        .filter(|g| {
            exact(&g.queue, &args.queue)
                && exact(&g.outcome, &args.outcome)
                && args.date.as_ref().is_none_or(|d| g.ended.starts_with(d))
                && contains(&g.deck, &deck)
                && list.as_ref().is_none_or(|d| same_list(&d.keys, g))
                && location
                    .as_ref()
                    .is_none_or(|q| g.locations.iter().any(|l| contains(&l.name, q)))
                && card
                    .as_ref()
                    .is_none_or(|q| g.keys.iter().any(|k| matches_card(k, q)))
                && rival
                    .as_ref()
                    .is_none_or(|q| g.plays.iter().any(|p| !p.mine && matches_card(&p.key, q)))
        })
        .collect();
    Ok(games)
}

pub(super) fn matches(lib: &Library, args: Matches) -> Result<Value> {
    let (offset, limit) = (args.offset, args.limit);
    let games = matching_games(lib, args)?;
    let mut result = page(&games, offset, limit, |g| summary(g))?;
    result["record"] = record(games.into_iter());
    Ok(result)
}

pub(super) fn game(lib: &Library, args: MatchLookup) -> Result<Value> {
    let g = lib
        .games
        .iter()
        .find(|g| g.id == args.id)
        .context("Unknown match. Use search_matches.")?;
    let mut info = summary(g);
    if args.event_offset.is_some()
        || args.event_limit.is_some()
        || args.event_type.is_some()
        || args.round.is_some()
    {
        let events = g
            .events(lib)
            .map_err(|e| anyhow::anyhow!("Cannot read recording: {e}"))?;
        let filtered: Vec<_> = events
            .iter()
            .enumerate()
            .filter(|(_, event)| {
                exact(event.kind(), &args.event_type) && args.round.is_none_or(|r| event.round == r)
            })
            .collect();
        info["events"] = page(
            &filtered,
            args.event_offset,
            args.event_limit,
            |(i, event)| {
                let mut item = json!(event);
                item["number"] = json!(i + 1);
                item
            },
        )?;
    }
    info["starting_deck"] = g
        .keys
        .iter()
        .map(|k| json!({"key":k,"name":lib.name(k)}))
        .collect();
    info["locations"] = json!(g.locations);
    info["reveals"] = g.plays.iter().enumerate().map(|(i,p)| {
        let location = p.lane.and_then(|lane| g.location_at(lane,i));
        json!({"round":p.turn,"side":if p.mine {"you"} else {"rival"},"key":p.key,"name":lib.name(&p.key),
            "ability":lib.card(&p.key).map(|c| &c.ability),"lane":p.lane,
            "location":location.map(|l| &l.name),"location_revealed":location.map(|l| l.first_play<=i)})
    }).collect();
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_precedes_pagination_and_tracks_lists_not_names() -> Result<()> {
        let deck = Deck {
            name: "New name".into(),
            keys: vec!["B".into(), "A".into()],
        };
        let id = deck_id(&deck);
        let mut lib = Library {
            decks: vec![deck],
            ..Default::default()
        };
        for (outcome, key) in [("Loss", "B"), ("Win", "B"), ("Win", "C")] {
            lib.games.push(Game {
                deck: "Old name".into(),
                keys: vec!["A".into(), key.into()],
                outcome: outcome.into(),
                ..Default::default()
            });
        }
        let page = matches(
            &lib,
            serde_json::from_value(json!({"deck_id":id,"limit":1}))?,
        )?;
        assert_eq!(page["items"][0]["outcome"], "Loss");
        assert_eq!(page["next_offset"], 1);
        assert_eq!(page["record"]["win_rate"], 0.5);
        assert_eq!(page["record"]["games"], 2);
        Ok(())
    }
}
