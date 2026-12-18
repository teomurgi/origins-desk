use crate::data::{self, Collectible, Deck, Library};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fmt, fmt::Write, fs, iter, path::Path};

pub(crate) const BASE_SLOTS: usize = 12;
pub(crate) const DECK_SIZE: usize = 1 + 2 * BASE_SLOTS;

#[derive(Clone, Debug)]
pub(crate) enum Edit {
    Name(String),
    Add(String),
    Remove(String),
    Save,
    Open(i64),
    New,
    Discard,
    Fork(usize),
    FromRival(String),
    CopyList,
    CopyCode,
}

pub(crate) fn legendary(card: &Collectible) -> bool {
    card.rarity == "Legendary"
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Draft {
    pub name: String,
    pub keys: Vec<String>,
}

#[derive(Default)]
pub(crate) struct Counts {
    pub legendary: usize,
    pub base: usize,
    pub unavailable: usize,
    pub mana: [usize; 9],
    pub total_mana: u64,
}

impl Counts {
    pub fn size(&self) -> usize {
        self.legendary + 2 * (self.base - self.unavailable)
    }

    pub fn complete(&self) -> bool {
        self.legendary == 1 && self.base == BASE_SLOTS && self.unavailable == 0
    }

    pub fn code_error(&self) -> Option<&'static str> {
        if self.unavailable > 0 {
            Some("Remove unavailable cards before copying a deck code.")
        } else if self.legendary > 1 || self.base > BASE_SLOTS {
            Some("A deck can have at most one Legendary and 12 different base cards.")
        } else if self.legendary + self.base == 0 {
            Some("Add a card to copy a deck code.")
        } else {
            None
        }
    }

    pub fn has_slot(&self, card: &Collectible) -> bool {
        if legendary(card) {
            self.legendary == 0
        } else {
            self.base < BASE_SLOTS
        }
    }
}

impl Deck {
    pub(crate) fn game_code(&self, lib: &Library) -> Result<String> {
        Draft::from_game(self).game_code(lib)
    }
}

impl Draft {
    pub(crate) fn from_game(deck: &Deck) -> Self {
        let mut keys = Vec::new();
        for key in &deck.keys {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
        Self {
            name: format!("{} (copy)", deck.name),
            keys,
        }
    }

    pub fn counts(&self, lib: &Library) -> Counts {
        let mut counts = Counts::default();
        for card in self.keys.iter().map(|key| lib.card(key)) {
            let copies = if card.is_some_and(legendary) {
                counts.legendary += 1;
                1
            } else {
                counts.base += 1;
                counts.unavailable += usize::from(card.is_none());
                2
            };
            if let Some(cost) = card.and_then(|c| c.mana) {
                counts.mana[cost.min(8) as usize] += copies;
                counts.total_mana += cost * copies as u64;
            }
        }
        counts
    }

    fn add(&mut self, key: String, lib: &Library) {
        if let Some(card) = lib.card(&key)
            && !self.keys.contains(&key)
            && self.counts(lib).has_slot(card)
        {
            self.keys.push(key);
        }
    }

    pub(crate) fn game_code(&self, lib: &Library) -> Result<String> {
        if let Some(error) = self.counts(lib).code_error() {
            anyhow::bail!(error);
        }
        let mut slots = [(0, ""); 1 + BASE_SLOTS];
        let cards = &mut slots[..self.keys.len()];
        for (slot, key) in cards.iter_mut().zip(&self.keys) {
            let id = share_id(key).with_context(|| format!("Cannot encode card {key}"))?;
            *slot = (id, key);
        }
        cards.sort_unstable_by_key(|&(id, _)| id);

        let mut hash = Sha256::new();
        hash.update(b"2");
        for &(_, key) in cards.iter() {
            hash.update(b"|");
            hash.update(key);
        }
        let checksum = u32::from_be_bytes(hash.finalize()[..4].try_into().unwrap()) >> 2;

        // OTCG2 stores a 30-bit checksum, then biased delta codes in Crockford Base32.
        const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
        let deltas = cards.iter().scan(0, |previous, &(id, _)| {
            let value = id - *previous + 32;
            *previous = id;
            let width = value.ilog2() + 1;
            Some((value, width + (width - 6)))
        });
        let mut code = String::from("OTCG2");
        let (mut bits, mut len) = (0u64, 0);
        for (value, width) in iter::once((checksum, 30)).chain(deltas) {
            bits = (bits << width) | u64::from(value);
            len += width;
            while len >= 5 {
                len -= 5;
                code.push(ALPHABET[((bits >> len) & 31) as usize] as char);
            }
        }
        if len > 0 {
            code.push(ALPHABET[((bits << (5 - len)) & 31) as usize] as char);
        }
        Ok(code)
    }

    fn text(&self, lib: &Library) -> String {
        let mut list = String::new();
        if !self.name.trim().is_empty() {
            let _ = writeln!(list, "{}", self.name.trim());
        }
        for key in &self.keys {
            let Some(card) = lib.card(key) else {
                let _ = writeln!(list, "? {key} (unavailable)");
                continue;
            };
            let copies = if legendary(card) { 1 } else { 2 };
            let _ = writeln!(list, "{copies}× {}", card.name);
        }
        list
    }
}

fn share_id(key: &str) -> Option<u32> {
    let (number, kind) = key.strip_prefix('C')?.split_once('_')?;
    if number.len() != 5 || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let kind = match kind {
        "MB" => 0,
        "MC" => 1,
        "SB" => 2,
        "SC" => 3,
        _ => return None,
    };
    Some(number.parse::<u32>().ok()? * 4 + kind)
}

#[derive(PartialEq)]
pub(crate) struct Saved {
    id: i64,
    pub(crate) draft: Draft,
}

impl Saved {
    pub fn id(&self) -> i64 {
        self.id
    }
}

impl fmt::Display for Saved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.draft.name)
    }
}

fn connect(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS drafts(id INTEGER PRIMARY KEY, data TEXT NOT NULL)",
    )?;
    Ok(conn)
}

pub(crate) fn saved_drafts() -> Result<Vec<Saved>> {
    let path = data::storage_dir()?.join("deck-drafts.sqlite3");
    if !path.try_exists()? {
        return Ok(Vec::new());
    }
    read_saved(&Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?)
}

fn read_saved(conn: &Connection) -> Result<Vec<Saved>> {
    let mut stmt = conn.prepare("SELECT id, data FROM drafts ORDER BY id DESC")?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?;
    rows.map(|row| {
        let (id, data) = row?;
        Ok(Saved {
            id,
            draft: serde_json::from_str(&data)?,
        })
    })
    .collect()
}

fn write_saved(conn: &Connection, id: Option<i64>, draft: &Draft) -> Result<i64> {
    let data = serde_json::to_string(draft)?;
    if let Some(id) = id {
        conn.execute("UPDATE drafts SET data = ? WHERE id = ?", params![data, id])?;
        Ok(id)
    } else {
        conn.execute("INSERT INTO drafts(data) VALUES (?)", [data])?;
        Ok(conn.last_insert_rowid())
    }
}

#[derive(Default)]
pub(crate) struct Builder {
    pub draft: Draft,
    pub saved: Vec<Saved>,
    pub feedback: Option<(bool, String)>,
    id: Option<i64>,
    conn: Option<Connection>,
}

impl Builder {
    fn open_store(&mut self) -> Result<()> {
        if self.conn.is_none() {
            let dir = data::storage_dir()?;
            fs::create_dir_all(&dir)?;
            let conn = connect(&dir.join("deck-drafts.sqlite3"))?;
            self.saved = read_saved(&conn)?;
            self.conn = Some(conn);
        }
        Ok(())
    }

    pub fn enter(&mut self) {
        if let Err(e) = self.open_store() {
            self.feedback = Some((false, format!("Cannot open local drafts: {e:#}")));
        }
    }

    pub fn current(&self) -> Option<&Saved> {
        self.saved.iter().find(|saved| Some(saved.id) == self.id)
    }

    pub fn dirty(&self) -> bool {
        self.current().map_or_else(
            || !self.draft.name.is_empty() || !self.draft.keys.is_empty(),
            |saved| self.draft != saved.draft,
        )
    }

    fn switch(&mut self, draft: Draft, id: Option<i64>) -> Result<()> {
        ensure!(
            !self.dirty(),
            "Save or discard your changes before switching drafts."
        );
        self.draft = draft;
        self.id = id;
        Ok(())
    }

    pub fn update(&mut self, edit: Edit, lib: &Library) -> Result<Option<String>> {
        self.feedback = None;
        match edit {
            Edit::Name(name) => self.draft.name = name,
            Edit::Add(key) => self.draft.add(key, lib),
            Edit::Remove(key) => self.draft.keys.retain(|k| k != &key),
            Edit::New => self.switch(Draft::default(), None)?,
            Edit::Discard => {
                self.draft = self.current().map(|s| s.draft.clone()).unwrap_or_default();
            }
            Edit::Fork(index) => {
                if let Some(deck) = lib.decks.get(index) {
                    self.switch(Draft::from_game(deck), None)?;
                }
            }
            Edit::FromRival(id) => {
                let game = lib
                    .games
                    .iter()
                    .find(|game| game.id == id)
                    .context("This match is no longer in history.")?;
                let mut draft = Draft {
                    name: format!("Rival · {} UTC", game.date()),
                    keys: Vec::new(),
                };
                for play in game.plays.iter().filter(|play| !play.mine) {
                    draft.add(play.key.clone(), lib);
                }
                ensure!(
                    !draft.keys.is_empty(),
                    "No collectible rival cards revealed."
                );
                self.switch(draft, None)?;
                self.feedback = Some((
                    true,
                    "Unsaved rival draft · 2× each base card, even if revealed once.".into(),
                ));
            }
            Edit::Open(id) if self.id != Some(id) => {
                self.open_store().context("Cannot open local drafts")?;
                if let Some(saved) = self.saved.iter().find(|s| s.id == id) {
                    self.switch(saved.draft.clone(), Some(id))?;
                }
            }
            Edit::Open(_) => (),
            Edit::Save => {
                let name = self.draft.name.trim();
                ensure!(!name.is_empty(), "Name the draft before saving.");
                if name.len() != self.draft.name.len() {
                    self.draft.name = name.to_owned();
                }
                self.open_store().context("Cannot open local drafts")?;
                let id = write_saved(self.conn.as_ref().unwrap(), self.id, &self.draft)
                    .context("Cannot save local draft")?;
                self.id = Some(id);
                if let Some(saved) = self.saved.iter_mut().find(|s| s.id == id) {
                    saved.draft.clone_from(&self.draft);
                } else {
                    self.saved.insert(
                        0,
                        Saved {
                            id,
                            draft: self.draft.clone(),
                        },
                    );
                }
                self.feedback = Some((true, "Draft saved locally.".into()));
            }
            Edit::CopyList => {
                self.feedback = Some((true, "Deck list copied as text.".into()));
                return Ok(Some(self.draft.text(lib)));
            }
            Edit::CopyCode => {
                let code = self.draft.game_code(lib)?;
                self.feedback = Some((true, "Deck code copied. Use Import in Origins TCG.".into()));
                return Ok(Some(code));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> Library {
        Library {
            cards: (0..15)
                .map(|n| Collectible {
                    key: format!("C{n}"),
                    name: format!("Card {n}"),
                    kind: "Minion".into(),
                    rarity: if n < 2 { "Legendary" } else { "Common" }.into(),
                    alignment: None,
                    mana: Some(if n < 2 { 10 } else { 1 }),
                    power: None,
                    health: None,
                    ability: String::new(),
                    variants: vec![],
                    art: None,
                    portrait: None,
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn weighted_mana_curve_at_the_slot_limits() -> Result<()> {
        let lib = library();
        let mut builder = Builder::default();
        for n in [0, 0, 1, 2, 2].into_iter().chain(3..15) {
            builder.update(Edit::Add(format!("C{n}")), &lib)?;
        }
        let counts = builder.draft.counts(&lib);
        assert!(counts.complete());
        assert_eq!(counts.size(), 25);
        assert_eq!(counts.mana, [0, 24, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(counts.total_mana, 34);
        assert!(!builder.draft.keys.contains(&"C1".into()));
        assert!(!builder.draft.keys.contains(&"C14".into()));
        builder.update(Edit::Remove("C0".into()), &lib)?;
        assert!(!builder.draft.counts(&lib).complete());
        builder.update(Edit::Add("C1".into()), &lib)?;
        assert!(builder.draft.counts(&lib).complete());
        let text = builder.update(Edit::CopyList, &lib)?.unwrap();
        assert!(text.contains("1× Card 1\n"));
        assert!(text.contains("2× Card 13\n"));
        Ok(())
    }

    #[test]
    fn copies_a_game_compatible_code_without_saving_or_naming_the_draft() -> Result<()> {
        // OriginsMeta's OTCG2 code for donbaguar's Harvest Bowl Pigs deck.
        let keys = [
            "C00046_MC",
            "C00103_MB",
            "C00144_MB",
            "C00122_MB",
            "C00048_MB",
            "C00102_SB",
            "C00267_MB",
            "C00160_MB",
            "C00180_MB",
            "C00194_MB",
            "C00190_SB",
            "C00165_MB",
            "C00033_MB",
        ];
        let mut lib = library();
        lib.cards.remove(1);
        for (card, key) in lib.cards.iter_mut().zip(keys) {
            card.key = key.to_owned();
        }
        let mut builder = Builder::default();
        assert!(builder.update(Edit::CopyCode, &lib).is_err());
        for (partial, expected) in [
            (&keys[..1], "OTCG2ZD3DXK6S"),
            (&keys[1..2], "OTCG2KQ9ART3F0"),
            (&keys[1..], "OTCG2ECJ7G054BGZA4V3RC38Q2AQ18G"),
            (&keys[..4], "OTCG2Z2KHD06S20VCF0"),
        ] {
            for &key in partial.iter().rev() {
                builder.update(Edit::Add(key.into()), &lib)?;
            }
            assert_eq!(
                builder.update(Edit::CopyCode, &lib)?.as_deref(),
                Some(expected)
            );
            assert!(!builder.draft.counts(&lib).complete());
            builder.update(Edit::Discard, &lib)?;
        }
        for key in keys.into_iter().rev() {
            builder.update(Edit::Add(key.into()), &lib)?;
        }
        assert_eq!(
            builder.update(Edit::CopyCode, &lib)?.as_deref(),
            Some("OTCG2D5D6KQ54APEFN2DHW61MBH5BGM8")
        );

        let malformed = "C+0123_MB";
        lib.cards[1].key = malformed.into();
        assert!(builder.update(Edit::CopyCode, &lib).is_err());
        builder.update(Edit::Remove(keys[1].into()), &lib)?;
        builder.update(Edit::Add(malformed.into()), &lib)?;
        assert!(builder.draft.counts(&lib).complete());
        assert_eq!(
            builder
                .update(Edit::CopyCode, &lib)
                .unwrap_err()
                .to_string(),
            "Cannot encode card C+0123_MB"
        );
        Ok(())
    }

    #[test]
    fn preserves_local_changes_until_saved_or_discarded() -> Result<()> {
        let lib = library();
        let mut builder = Builder {
            conn: Some(connect(Path::new(":memory:"))?),
            ..Default::default()
        };
        builder.update(Edit::Add("C2".into()), &lib)?;
        assert!(builder.update(Edit::Save, &lib).is_err());
        assert!(builder.update(Edit::New, &lib).is_err());
        builder.update(Edit::Name(" Draft A ".into()), &lib)?;
        builder.update(Edit::Save, &lib)?;
        let id = builder.current().unwrap().id();
        builder.update(Edit::Name("Draft B".into()), &lib)?;
        builder.update(Edit::Save, &lib)?;
        builder.update(Edit::Remove("C2".into()), &lib)?;
        builder.update(Edit::Discard, &lib)?;
        assert_eq!(builder.draft.keys, ["C2"]);
        builder.update(Edit::New, &lib)?;
        let mut reopened = Builder {
            conn: builder.conn.take(),
            ..Default::default()
        };
        reopened.saved = read_saved(reopened.conn.as_ref().unwrap())?;
        assert_eq!(reopened.saved.len(), 1);
        reopened.update(Edit::Open(id), &lib)?;
        assert_eq!(reopened.draft.name, "Draft B");
        assert_eq!(reopened.draft.keys, ["C2"]);
        Ok(())
    }

    #[test]
    fn rival_draft_uses_only_collectible_reveals_from_one_match() -> Result<()> {
        use crate::{
            Desk, Msg, Page,
            history::{Game, Play},
        };

        let mut lib = library();
        let play = |mine, key: &str| Play {
            turn: 1,
            mine,
            key: key.into(),
            lane: None,
        };
        lib.games = vec![
            Game {
                id: "other".into(),
                plays: vec![play(false, "C5")],
                ..Game::default()
            },
            Game {
                id: "selected".into(),
                ended: "2026-06-27T14:30:00Z".into(),
                keys: vec!["C4".into()],
                plays: vec![
                    play(true, "C4"),
                    play(false, "C3"),
                    play(false, "C3"),
                    play(false, "retired"),
                    play(false, "C0"),
                    play(false, "C1"),
                    play(false, "C2"),
                ],
                ..Game::default()
            },
        ];
        let mut app = Desk {
            library: lib.into(),
            page: Page::Matches,
            builder: Builder {
                conn: Some(connect(Path::new(":memory:"))?),
                ..Default::default()
            },
            ..Default::default()
        };
        let _ = app.update(Msg::Build(Edit::FromRival("selected".into())));
        assert_eq!(app.page, Page::Builder);
        let builder = &mut app.builder;
        let lib = &app.library;
        assert_eq!(builder.draft.name, "Rival · 2026-06-27 14:30 UTC");
        assert_eq!(builder.draft.keys, ["C3", "C0", "C2"]);
        assert_eq!(builder.draft.counts(lib).size(), 5);
        assert_eq!(
            builder.update(Edit::CopyList, lib)?.unwrap(),
            "Rival · 2026-06-27 14:30 UTC\n2× Card 3\n1× Card 0\n2× Card 2\n"
        );
        assert!(builder.dirty());
        let other = Edit::FromRival("other".into());
        assert!(builder.update(other.clone(), lib).is_err());
        assert_eq!(builder.draft.keys, ["C3", "C0", "C2"]);
        builder.update(Edit::Save, lib)?;
        builder.update(other, lib)?;
        assert_eq!(builder.draft.keys, ["C5"]);
        assert!(builder.current().is_none());
        Ok(())
    }

    #[test]
    fn copying_game_deck_keeps_unavailable_cards_visible() {
        let lib = library();
        let deck = Deck {
            name: "Starter".into(),
            keys: ["C0", "C2", "C2", "retired"].map(str::to_owned).into(),
        };
        let draft = Draft::from_game(&deck);
        assert_eq!(draft.keys, ["C0", "C2", "retired"]);
        assert_eq!(draft.counts(&lib).unavailable, 1);
        assert!(draft.text(&lib).contains("? retired (unavailable)"));
    }
}
