use crate::data::base;
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, path::Path};

mod timeline;
pub(crate) use timeline::{Event, Positions, Recording, RecordingReader};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub ended: String,
    pub queue: String,
    pub deck: String,
    pub keys: Vec<String>,
    pub outcome: String,
    pub reason: String,
    pub rounds: u64,
    pub plays: Vec<Play>,
    #[serde(default)]
    pub locations: Vec<Location>,
    #[serde(default)]
    pub event_count: usize,
    #[serde(skip)]
    pub recording: Recording,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Location {
    pub lane: u64,
    pub name: String,
    pub effect: String,
    pub first_play: usize,
}

impl Game {
    pub fn date(&self) -> String {
        self.ended
            .chars()
            .take(16)
            .collect::<String>()
            .replace('T', " ")
    }

    pub fn location_at(&self, lane: u64, play: usize) -> Option<&Location> {
        // The first location can be revealed after a card is played there.
        // Replacements only apply to subsequent plays, even within the same round.
        self.locations
            .iter()
            .filter(|loc| loc.lane == lane)
            .rev()
            .find(|loc| loc.first_play <= play)
            .or_else(|| self.locations.iter().find(|loc| loc.lane == lane))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Play {
    pub turn: u64,
    pub mine: bool,
    pub key: String,
    pub lane: Option<u64>,
}

#[derive(Default)]
pub struct Record {
    pub wins: usize,
    pub losses: usize,
    pub other: usize,
}

impl Record {
    pub fn from_games<'a>(games: impl Iterator<Item = &'a Game>) -> Self {
        let mut r = Record::default();
        for g in games {
            r.add(g);
        }
        r
    }
    pub(crate) fn add(&mut self, game: &Game) {
        match game.outcome.as_str() {
            "Win" => self.wins += 1,
            "Loss" => self.losses += 1,
            _ => self.other += 1,
        }
    }

    pub fn rate(&self) -> String {
        let n = self.wins + self.losses;
        if n == 0 {
            "—".into()
        } else {
            format!("{:.0}%", self.wins as f64 * 100. / n as f64)
        }
    }
}

fn config(root: &Path) -> Result<String> {
    match fs::read_to_string(root.join("CompanionFiles.ini")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        other => Ok(other?),
    }
}

// Only touch the MatchLog section. StreamOverlay belongs to the game or other tools.
fn section(lines: &[&str]) -> Option<std::ops::Range<usize>> {
    let start = lines.iter().position(|l| {
        l.trim()
            .trim_start_matches('\u{feff}')
            .eq_ignore_ascii_case("[MatchLog]")
    })? + 1;
    let end = (start..lines.len())
        .find(|&i| lines[i].trim_start().starts_with('['))
        .unwrap_or(lines.len());
    Some(start..end)
}
fn setting(line: &str) -> Option<&str> {
    let (key, value) = line.split_once('=')?;
    key.trim()
        .eq_ignore_ascii_case("enabled")
        .then(|| value.split(';').next().unwrap_or_default().trim())
}
pub fn logging(root: &Path) -> Result<bool> {
    let ini = config(root)?;
    let lines: Vec<_> = ini.lines().collect();
    Ok(section(&lines)
        .and_then(|r| r.filter_map(|i| setting(lines[i])).next())
        .is_some_and(|s| s.eq_ignore_ascii_case("true")))
}
pub fn set_logging(root: &Path, on: bool) -> Result<()> {
    let ini = config(root)?;
    let eol = if ini.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<_> = ini.lines().collect();
    let value = format!("enabled = {on}");
    if let Some(mut range) = section(&lines) {
        if let Some(i) = range.find(|&i| setting(lines[i]).is_some()) {
            lines[i] = &value;
        } else {
            lines.insert(range.end, &value);
        }
    } else {
        lines.extend(["[MatchLog]", &value]);
    }
    let temp = root.join("CompanionFiles.ini.origins-desk.tmp");
    fs::write(&temp, lines.join(eol) + eol)?;
    fs::rename(temp, root.join("CompanionFiles.ini"))?;
    Ok(())
}

pub(crate) fn key(card: &Value) -> Option<&str> {
    card["base"]
        .as_str()
        .or_else(|| card["key"].as_str())
        .filter(|key| key.starts_with('C'))
        .map(base)
}

pub(crate) fn events(input: &str) -> impl Iterator<Item = serde_json::Result<Value>> + '_ {
    input
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(serde_json::from_str)
}

pub(crate) fn parse(input: &str) -> Result<Option<Game>> {
    let mut game = Game::default();
    let mut seat = None;
    for event in events(input) {
        let e = event?;
        game.event_count += 1;
        // The game can append progression and other events after the final score.
        if !game.ended.is_empty() {
            continue;
        }
        let field = |k: &str| e[k].as_str().unwrap_or_default().to_owned();
        match e["t"].as_str().unwrap_or_default() {
            "match" => {
                seat = e["localSeat"].as_u64().filter(|n| *n <= 1);
                ensure!(seat.is_some(), "Missing player seat");
                game.id = field("logId");
                game.queue = field("queue");
                if let Some(player) = e["players"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|p| p["seat"].as_u64() == seat)
                {
                    let deck = &player["deck"];
                    game.deck = deck["name"].as_str().unwrap_or_default().to_owned();
                    game.keys = deck["cards"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(key)
                        .map(str::to_owned)
                        .collect();
                }
                if game.deck.is_empty() {
                    game.deck = "Unknown deck".into();
                }
            }
            "phase" => game.rounds = e["round"].as_u64().unwrap_or(game.rounds),
            "location" => {
                if let (Some(index), Some(name)) = (
                    e["index"].as_u64(),
                    e["name"].as_str().filter(|s| !s.is_empty()),
                ) {
                    game.locations.push(Location {
                        lane: index + 1,
                        name: name.into(),
                        effect: crate::data::plain_description(
                            e["description"].as_str().unwrap_or_default(),
                        ),
                        first_play: game.plays.len(),
                    });
                }
            }
            "reveal" if game.rounds > 0 => {
                if let (Some(k), Some(who)) = (key(&e["card"]), e["seat"].as_u64()) {
                    game.plays.push(Play {
                        turn: game.rounds,
                        mine: Some(who) == seat,
                        key: k.into(),
                        lane: e["pos"]["location"].as_u64().map(|n| n + 1),
                    });
                }
            }
            "end" => {
                if e["reason"] == "Abort" {
                    return Ok(None);
                }
                game.ended = field("utc");
                game.outcome = field("outcome");
                game.reason = field("reason");
                game.rounds = e["round"].as_u64().unwrap_or(game.rounds);
                ensure!(
                    seat.is_some() && !game.ended.is_empty() && !game.outcome.is_empty(),
                    "Incomplete match"
                );
                if game.id.is_empty() {
                    game.id = format!("time:{}", game.ended);
                }
            }
            _ => {}
        }
    }
    Ok((!game.ended.is_empty()).then_some(game))
}

pub fn import(root: &Path, db: &Path) -> Result<(Vec<Game>, usize)> {
    scan(root, Connection::open(db)?, true)
}

pub(crate) fn snapshot(root: &Path, db: &Path) -> Result<(Vec<Game>, usize)> {
    let conn = if db.try_exists()? {
        Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?
    } else {
        Connection::open_in_memory()?
    };
    scan(root, conn, false)
}

fn scan(root: &Path, mut conn: Connection, persist: bool) -> Result<(Vec<Game>, usize)> {
    if persist || conn.path().is_none_or(str::is_empty) {
        conn.execute_batch("CREATE TABLE IF NOT EXISTS games(id TEXT PRIMARY KEY, ended TEXT NOT NULL, data TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS imported(path TEXT PRIMARY KEY, stamp TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS recordings(id TEXT PRIMARY KEY, jsonl TEXT NOT NULL);")?;
    }
    let mut fresh = std::collections::HashMap::new();
    let mut skipped = 0;
    let dir = root.join("MatchLog");
    if dir.is_dir() {
        let tx = conn.transaction()?;
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().is_none_or(|x| x != "jsonl") {
                continue;
            }
            let meta = path.metadata()?;
            // Backfill complete recordings wherever the original log still exists.
            let stamp = format!("v3:{:?}:{}", meta.modified()?, meta.len());
            let file = path.to_string_lossy();
            if tx
                .prepare_cached("SELECT 1 FROM imported WHERE path=? AND stamp=?")?
                .exists(params![file, stamp])?
            {
                continue;
            }
            let Ok(input) = fs::read_to_string(&path) else {
                skipped += 1;
                continue;
            };
            let mut game = match parse(&input) {
                Ok(Some(g)) => g,
                Ok(None) => continue,
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            };
            if !persist {
                game.recording = Recording::inline(input);
                fresh.insert(game.id.clone(), game);
                continue;
            }
            tx.execute(
                "INSERT OR REPLACE INTO recordings VALUES(?,?)",
                params![game.id, input],
            )?;
            tx.execute(
                "INSERT OR REPLACE INTO games VALUES(?,?,?)",
                params![game.id, game.ended, serde_json::to_string(&game)?],
            )?;
            tx.execute(
                "INSERT OR REPLACE INTO imported VALUES(?,?)",
                params![file, stamp],
            )?;
        }
        tx.commit()?;
    }
    let mut stmt = conn.prepare("SELECT data FROM games ORDER BY ended DESC")?;
    let mut games = vec![];
    for row in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let mut game: Game = serde_json::from_str(&row?).context("Cannot load saved match")?;
        // Older journals could include commander IDs in the starting deck and reveals.
        game.keys.retain(|key| !key.starts_with('H'));
        game.plays.retain(|play| !play.key.starts_with('H'));
        if !fresh.contains_key(&game.id) {
            if game.event_count > 0 {
                game.recording = Recording::stored(conn.path().context("Missing journal path")?);
            }
            games.push(game);
        }
    }
    if !fresh.is_empty() {
        games.extend(fresh.into_values());
        games.sort_by(|a, b| b.ended.cmp(&a.ended));
    }
    Ok((games, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commanders_do_not_count_as_cards_in_the_deck_or_reveals() -> Result<()> {
        let log = r#"{"t":"match","localSeat":0,"players":[{"seat":0,"deck":{"cards":[{"key":"H0008_V00000"},{"key":"C00065_MC_V00000"}]}}]}
{"t":"phase","round":1}
{"t":"reveal","seat":0,"card":{"base":"H0008"}}
{"t":"reveal","seat":0,"card":{"base":"C00065_MC"}}
{"t":"end","utc":"2026-10-10T12:00:00Z","outcome":"Win"}"#;
        let game = parse(log)?.unwrap();
        assert_eq!(game.keys, ["C00065_MC"]);
        assert_eq!(
            game.plays
                .iter()
                .map(|p| p.key.as_str())
                .collect::<Vec<_>>(),
            ["C00065_MC"]
        );
        Ok(())
    }
    #[test]
    fn locations_follow_reveal_order_and_replacements() -> Result<()> {
        let log = r#"{"t":"match","localSeat":0}
{"t":"phase","round":1}
{"t":"location","index":0,"name":"Open Meadow"}
{"t":"reveal","seat":0,"card":{"base":"C00001_MB"},"pos":{"location":1}}
{"t":"phase","round":2}
{"t":"location","index":1,"name":"Camelot Courtyard","description":"Give <b>+1</b><sprite name=power>."}
{"t":"reveal","seat":1,"card":{"base":"C00002_MB"},"pos":{"location":1}}
{"t":"location","index":1,"name":"Ruins"}
{"t":"reveal","seat":0,"card":{"base":"C00003_MB"},"pos":{"location":1}}
{"t":"end","utc":"2026-10-10T12:00:00Z","outcome":"Win"}"#;
        let game = parse(log)?.unwrap();
        let location = |i: usize| game.location_at(game.plays[i].lane.unwrap(), i).unwrap();
        assert_eq!(location(0).name, "Camelot Courtyard");
        assert_eq!(location(0).first_play, 1);
        assert_eq!(location(1).effect, "Give +1 power.");
        assert_eq!(location(2).name, "Ruins");
        assert_eq!(game.location_at(1, 2).unwrap().name, "Open Meadow");
        assert!(game.location_at(3, 2).is_none());
        Ok(())
    }

    #[test]
    fn movements_follow_instances_and_keep_post_match_events() -> Result<()> {
        let log = r#"{"t":"match","localSeat":1}
{"t":"phase","round":2,"hand":[4,5],"deck":[19,18],"mana":[1,2],"maxMana":[3,3]}
{"t":"location","index":1,"name":"Old Mill"}
{"t":"summon","seat":0,"card":{"id":7,"name":"Bear"},"pos":{"location":0,"space":1}}
{"t":"reveal","seat":1,"card":{"id":9,"name":"Bear","base":"C1"},"pos":{"location":1,"space":0}}
{"t":"move","seat":0,"card":7,"pos":{"location":1,"space":2}}
{"t":"move","seat":0,"card":7,"pos":{"location":1,"space":0}}
{"t":"transform","card":{"id":7,"name":"Wolf"}}
{"t":"damage","source":7,"target":9,"amount":3}
{"t":"kill","seat":0,"card":7}
{"t":"move","seat":0,"card":7,"pos":{"location":2,"space":0}}
{"t":"end","utc":"2026-10-10T12:00:00Z","outcome":"Win"}
{"t":"result","vp":{"before":42,"after":48}}
{"t":"future","extra":{"foo":true}}"#;
        let mut game = parse(log)?.unwrap();
        assert_eq!(game.plays.len(), 1);
        game.recording = Recording::inline(log.into());
        let lib = crate::data::Library::default();
        let rows = game.events(&lib).unwrap();
        assert_eq!(game.event_count, rows.len());
        assert!(rows[1].detail.contains("You: Hand 5 · Deck 18 · Mana 2/3"));
        assert_eq!((rows[5].side, rows[5].round), (Some("Rival"), 2));
        assert_eq!(
            rows[5].detail,
            "Bear #7 · Lane 1, space 2 to Lane 2 (Old Mill), space 3"
        );
        assert_eq!(
            rows[6].detail,
            "Bear #7 · Lane 2 (Old Mill), space 3 to Lane 2 (Old Mill), space 1"
        );
        assert_eq!(rows[8].detail, "Wolf #7 dealt 3 damage to Bear #9");
        assert!(rows[10].moved_from.is_none());
        assert!(rows[12].detail.contains("VP 42 to 48"));
        assert_eq!(rows[13].raw["extra"]["foo"], true);
        Ok(())
    }

    #[test]
    fn completed_games_survive_rotation_without_counting_duplicates() -> Result<()> {
        let root = std::env::temp_dir().join(format!(
            "origins-desk-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let dir = root.join("MatchLog");
        fs::create_dir_all(&dir)?;
        let ini = root.join("CompanionFiles.ini");
        fs::write(
            &ini,
            "[MatchLog]\r\nenabled = false\r\n[StreamOverlay]\r\nenabled = false\r\n",
        )?;
        set_logging(&root, true)?;
        assert!(logging(&root)?);
        assert!(fs::read_to_string(&ini)?.ends_with("[StreamOverlay]\r\nenabled = false\r\n"));
        set_logging(&root, false)?;
        assert!(!logging(&root)?);
        let db = root.join("history.sqlite3");
        let partial = r#"{"t":"match","queue":"Ranked","localSeat":1,"logId":"one","players":[{"seat":0},{"seat":1,"deck":{"name":"Snipe","cards":[{"key":"C00065_MC_V00000"}]}}]}
{"t":"phase","round":3}
{"t":"reveal","seat":0,"card":{"base":"C00123_MB"},"pos":{"location":0}}
{"t":"reveal","seat":1,"card":{"key":"C00065_MC_V00000"}}"#;
        let file = dir.join("one.jsonl");
        fs::write(&file, partial)?;
        assert!(import(&root, &db)?.0.is_empty());
        let complete = format!(
            "{partial}\n{}",
            r#"{"t":"end","utc":"2026-10-10T12:00:00Z","outcome":"Win","reason":"Concede"}"#
        );
        fs::write(&file, &complete)?;
        fs::write(dir.join("dup.jsonl"), &complete)?;
        fs::write(
            dir.join("abort.jsonl"),
            complete.replace("Concede", "Abort").replace("one", "two"),
        )?;
        fs::write(dir.join("bad.jsonl"), "{")?;
        let preview = root.join("not-created.sqlite3");
        let lib = crate::data::Library::default();
        let pending = snapshot(&root, &preview)?.0;
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].events(&lib).unwrap()[2].side, Some("Rival"));
        assert!(!preview.exists());
        assert_eq!(snapshot(&root, &db)?.0.len(), 1);
        assert!(import(&root.join("empty"), &db)?.0.is_empty());
        let (games, skipped) = import(&root, &db)?;
        assert_eq!((games.len(), skipped), (1, 1));
        let g = &games[0];
        assert_eq!(g.deck, "Snipe");
        assert_eq!(g.keys, ["C00065_MC"]);
        assert_eq!(g.plays[0].lane, Some(1));
        assert!(!g.plays[0].mine && g.plays[1].mine);
        assert_eq!(g.plays[1].turn, 3);
        fs::write(&file, complete.replace("Snipe", "Updated deck"))?;
        let recent = snapshot(&root, &db)?.0;
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].deck, "Updated deck");
        fs::remove_dir_all(&dir)?;
        assert_eq!(snapshot(&root, &db)?.0[0].deck, "Snipe");
        let saved = import(&root, &db)?.0;
        let rows = saved[0].events(&lib).unwrap();
        assert_eq!(rows[2].raw["pos"]["location"], 0);
        assert_eq!(rows[3].side, Some("You"));
        assert_eq!(Record::from_games(saved.iter()).rate(), "100%");
        assert_eq!(Record::default().rate(), "—");
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
