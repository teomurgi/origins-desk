use crate::{
    data::{Collectible, Deck, Library},
    history::{self, Game, Recording},
};
use std::path::PathBuf;

struct CardSpec {
    key: &'static str,
    name: &'static str,
    kind: &'static str,
    rarity: &'static str,
    alignment: Option<&'static str>,
    mana: u64,
    power: Option<u64>,
    health: Option<u64>,
    ability: &'static str,
    variants: &'static [&'static str],
}

const CARDS: &[CardSpec] = &[
    CardSpec {
        key: "C90001_MC",
        name: "Sunblade Commander",
        kind: "Minion",
        rarity: "Legendary",
        alignment: Some("Good"),
        mana: 5,
        power: Some(5),
        health: Some(6),
        ability: "On Reveal: Give your other minions in this lane +2 power and Shield.",
        variants: &["C90001_MC_V00000", "C90001_MC_V00001"],
    },
    CardSpec {
        key: "C90002_MC",
        name: "Nightveil Sovereign",
        kind: "Minion",
        rarity: "Legendary",
        alignment: Some("Evil"),
        mana: 6,
        power: Some(6),
        health: Some(5),
        ability: "On Reveal: Move an enemy minion to another lane and deal 3 damage to it.",
        variants: &[],
    },
    CardSpec {
        key: "C90003_MB",
        name: "Dawnwatch Squire",
        kind: "Minion",
        rarity: "Common",
        alignment: Some("Good"),
        mana: 1,
        power: Some(2),
        health: Some(2),
        ability: "On Reveal: If you control another minion here, gain +1 health.",
        variants: &["C90003_MB_V00000"],
    },
    CardSpec {
        key: "C90004_MB",
        name: "Lantern Scout",
        kind: "Minion",
        rarity: "Common",
        alignment: None,
        mana: 1,
        power: Some(1),
        health: Some(3),
        ability: "Move: Gain +1 power whenever I move to a new lane.",
        variants: &["C90004_MB_V00000", "C90004_MB_V00001"],
    },
    CardSpec {
        key: "C90005_MB",
        name: "Ironhide Sentinel",
        kind: "Minion",
        rarity: "Common",
        alignment: Some("Good"),
        mana: 2,
        power: Some(2),
        health: Some(4),
        ability: "Defender. Shield.",
        variants: &["C90005_MB_V00000"],
    },
    CardSpec {
        key: "C90006_MB",
        name: "Ember Duelist",
        kind: "Minion",
        rarity: "Rare",
        alignment: None,
        mana: 2,
        power: Some(3),
        health: Some(2),
        ability: "First Strike.",
        variants: &["C90006_MB_V00000"],
    },
    CardSpec {
        key: "C90007_SB",
        name: "Spark Volley",
        kind: "Spell",
        rarity: "Common",
        alignment: None,
        mana: 2,
        power: None,
        health: None,
        ability: "Deal 2 damage to a minion. Draw a card if it is defeated.",
        variants: &["C90007_SB_V00000"],
    },
    CardSpec {
        key: "C90008_MB",
        name: "Bridgekeeper",
        kind: "Minion",
        rarity: "Rare",
        alignment: Some("Good"),
        mana: 3,
        power: Some(3),
        health: Some(4),
        ability: "On Reveal: Restore 2 health to an adjacent ally.",
        variants: &["C90008_MB_V00000"],
    },
    CardSpec {
        key: "C90009_MB",
        name: "Gale Strider",
        kind: "Minion",
        rarity: "Rare",
        alignment: None,
        mana: 3,
        power: Some(4),
        health: Some(3),
        ability: "On Reveal: You may move one of your minions to this lane.",
        variants: &["C90009_MB_V00000", "C90009_MB_V00001"],
    },
    CardSpec {
        key: "C90010_SB",
        name: "Tactical Shift",
        kind: "Spell",
        rarity: "Common",
        alignment: None,
        mana: 1,
        power: None,
        health: None,
        ability: "Move a friendly minion to an open space and give it +1 power.",
        variants: &["C90010_SB_V00000"],
    },
    CardSpec {
        key: "C90011_MB",
        name: "Valkyrie Lancer",
        kind: "Minion",
        rarity: "Epic",
        alignment: Some("Good"),
        mana: 4,
        power: Some(4),
        health: Some(4),
        ability: "First Strike. On Reveal: Gain +1 power for each other lane you lead.",
        variants: &["C90011_MB_V00000"],
    },
    CardSpec {
        key: "C90012_MB",
        name: "Clockwork Archer",
        kind: "Minion",
        rarity: "Rare",
        alignment: None,
        mana: 3,
        power: Some(3),
        health: Some(2),
        ability: "Snipe. On Reveal: Deal 1 damage to the weakest enemy in this lane.",
        variants: &["C90012_MB_V00000"],
    },
    CardSpec {
        key: "C90013_MB",
        name: "Ashwood Stag",
        kind: "Minion",
        rarity: "Epic",
        alignment: Some("Good"),
        mana: 4,
        power: Some(5),
        health: Some(5),
        ability: "Trample.",
        variants: &["C90013_MB_V00000"],
    },
    CardSpec {
        key: "C90014_MB",
        name: "Cinder Phoenix",
        kind: "Minion",
        rarity: "Epic",
        alignment: None,
        mana: 4,
        power: Some(3),
        health: Some(3),
        ability: "Rebirth. On Reveal: Deal 1 damage to all enemy minions here.",
        variants: &["C90014_MB_V00000"],
    },
    CardSpec {
        key: "C90015_SB",
        name: "Solar Flare",
        kind: "Spell",
        rarity: "Rare",
        alignment: Some("Good"),
        mana: 3,
        power: None,
        health: None,
        ability: "Give all friendly minions in a lane +2 power this round.",
        variants: &["C90015_SB_V00000"],
    },
    CardSpec {
        key: "C90016_MB",
        name: "Dusk Stalker",
        kind: "Minion",
        rarity: "Rare",
        alignment: Some("Evil"),
        mana: 2,
        power: Some(3),
        health: Some(1),
        ability: "Deathtouch.",
        variants: &[],
    },
    CardSpec {
        key: "C90017_MB",
        name: "Rift Scribe",
        kind: "Minion",
        rarity: "Epic",
        alignment: Some("Evil"),
        mana: 3,
        power: Some(2),
        health: Some(4),
        ability: "On Reveal: Discard a card to draw 2 cards.",
        variants: &["C90017_MB_V00000"],
    },
    CardSpec {
        key: "C90018_MB",
        name: "Obsidian Colossus",
        kind: "Minion",
        rarity: "Epic",
        alignment: Some("Evil"),
        mana: 6,
        power: Some(7),
        health: Some(7),
        ability: "Trample. Costs 1 less mana if you discarded a card this match.",
        variants: &[],
    },
];

const SOLAR_DECK: &[&str] = &[
    "C90001_MC",
    "C90003_MB",
    "C90004_MB",
    "C90005_MB",
    "C90006_MB",
    "C90007_SB",
    "C90008_MB",
    "C90009_MB",
    "C90010_SB",
    "C90011_MB",
    "C90012_MB",
    "C90013_MB",
    "C90015_SB",
];

const TEMPO_DECK: &[&str] = &[
    "C90001_MC",
    "C90004_MB",
    "C90006_MB",
    "C90007_SB",
    "C90009_MB",
    "C90010_SB",
    "C90012_MB",
    "C90014_MB",
    "C90015_SB",
    "C90017_MB",
];

fn sample_game(jsonl: &str) -> Option<Game> {
    let mut game = history::parse(jsonl).ok().flatten()?;
    game.recording = Recording::inline(jsonl.to_owned());
    Some(game)
}

pub fn library() -> Library {
    let mut cards: Vec<Collectible> = CARDS
        .iter()
        .map(|spec| Collectible {
            key: spec.key.to_owned(),
            name: spec.name.to_owned(),
            kind: spec.kind.to_owned(),
            rarity: spec.rarity.to_owned(),
            alignment: spec.alignment.map(str::to_owned),
            mana: Some(spec.mana),
            power: spec.power,
            health: spec.health,
            ability: spec.ability.to_owned(),
            variants: spec.variants.iter().map(|v| (*v).to_owned()).collect(),
            art: None,
            portrait: None,
        })
        .collect();
    cards.sort_by_cached_key(|c| c.name.to_lowercase());

    let decks = vec![
        Deck {
            name: "Solar Vanguard".into(),
            keys: SOLAR_DECK.iter().map(|k| (*k).to_owned()).collect(),
        },
        Deck {
            name: "Wind & Spark (Draft)".into(),
            keys: TEMPO_DECK.iter().map(|k| (*k).to_owned()).collect(),
        },
    ];

    let match_1 = r#"{"t":"match","logId":"sample-01","queue":"Ranked","localSeat":0,"players":[{"seat":0,"name":"You","deck":{"name":"Solar Vanguard","cards":[{"key":"C90001_MC_V00000"},{"key":"C90003_MB_V00000"},{"key":"C90004_MB_V00000"},{"key":"C90005_MB_V00000"},{"key":"C90006_MB_V00000"},{"key":"C90007_SB_V00000"},{"key":"C90008_MB_V00000"},{"key":"C90009_MB_V00000"},{"key":"C90010_SB_V00000"},{"key":"C90011_MB_V00000"},{"key":"C90012_MB_V00000"},{"key":"C90013_MB_V00000"},{"key":"C90015_SB_V00000"}]}},{"seat":1,"name":"Rival"}]}
{"t":"phase","round":1,"hand":[4,4],"deck":[21,21],"mana":[1,1],"maxMana":[1,1]}
{"t":"location","index":0,"name":"Sunlit Courtyard","description":"Minions played here gain +1<sprite name=health>."}
{"t":"reveal","seat":0,"card":{"id":10,"base":"C90004_MB","name":"Lantern Scout"},"pos":{"location":0,"space":0}}
{"t":"reveal","seat":1,"card":{"id":11,"base":"C90003_MB","name":"Dawnwatch Squire"},"pos":{"location":0,"space":0}}
{"t":"phase","round":2,"hand":[4,4],"deck":[20,20],"mana":[2,2],"maxMana":[2,2]}
{"t":"location","index":1,"name":"Windward Bridge","description":"First minion to move here gains +2<sprite name=power>."}
{"t":"reveal","seat":0,"card":{"id":12,"base":"C90005_MB","name":"Ironhide Sentinel"},"pos":{"location":1,"space":0}}
{"t":"reveal","seat":1,"card":{"id":13,"base":"C90016_MB","name":"Dusk Stalker"},"pos":{"location":1,"space":0}}
{"t":"phase","round":3,"hand":[4,4],"deck":[19,19],"mana":[3,3],"maxMana":[3,3]}
{"t":"location","index":2,"name":"High Bastion","description":"Cards with Shield have +1<sprite name=power>."}
{"t":"reveal","seat":0,"card":{"id":14,"base":"C90009_MB","name":"Gale Strider"},"pos":{"location":1,"space":1}}
{"t":"move","seat":0,"card":10,"pos":{"location":1,"space":2}}
{"t":"damage","source":14,"target":13,"amount":4}
{"t":"kill","seat":1,"card":13}
{"t":"phase","round":5,"hand":[3,3],"deck":[17,17],"mana":[5,5],"maxMana":[5,5]}
{"t":"reveal","seat":0,"card":{"id":15,"base":"C90001_MC","name":"Sunblade Commander"},"pos":{"location":2,"space":0}}
{"t":"reveal","seat":1,"card":{"id":16,"base":"C90002_MC","name":"Nightveil Sovereign"},"pos":{"location":2,"space":0}}
{"t":"damage","source":15,"target":16,"amount":5}
{"t":"kill","seat":1,"card":16}
{"t":"end","utc":"2026-12-20T18:40:00Z","outcome":"Win","reason":"Score","round":5}
{"t":"result","vp":{"before":120,"after":132}}"#;

    let match_2 = r#"{"t":"match","logId":"sample-02","queue":"Ranked","localSeat":1,"players":[{"seat":0,"name":"Rival"},{"seat":1,"name":"You","deck":{"name":"Solar Vanguard","cards":[{"key":"C90001_MC_V00000"},{"key":"C90003_MB_V00000"},{"key":"C90004_MB_V00000"},{"key":"C90005_MB_V00000"},{"key":"C90006_MB_V00000"},{"key":"C90007_SB_V00000"},{"key":"C90008_MB_V00000"},{"key":"C90009_MB_V00000"},{"key":"C90010_SB_V00000"},{"key":"C90011_MB_V00000"},{"key":"C90012_MB_V00000"},{"key":"C90013_MB_V00000"},{"key":"C90015_SB_V00000"}]}}]}
{"t":"phase","round":1,"hand":[4,4],"deck":[21,21],"mana":[1,1],"maxMana":[1,1]}
{"t":"location","index":0,"name":"Ashen Market","description":"Spells cost 1 less mana here."}
{"t":"reveal","seat":1,"card":{"id":20,"base":"C90003_MB","name":"Dawnwatch Squire"},"pos":{"location":0,"space":0}}
{"t":"reveal","seat":0,"card":{"id":21,"base":"C90006_MB","name":"Ember Duelist"},"pos":{"location":0,"space":0}}
{"t":"phase","round":3,"hand":[3,4],"deck":[19,19],"mana":[3,3],"maxMana":[3,3]}
{"t":"location","index":1,"name":"Clockwork Foundry","description":"At end of round, deal 1 damage to the weakest minion."}
{"t":"reveal","seat":0,"card":{"id":22,"base":"C90017_MB","name":"Rift Scribe"},"pos":{"location":1,"space":0}}
{"t":"reveal","seat":1,"card":{"id":23,"base":"C90012_MB","name":"Clockwork Archer"},"pos":{"location":1,"space":0}}
{"t":"damage","source":23,"target":22,"amount":3}
{"t":"phase","round":6,"hand":[2,2],"deck":[16,16],"mana":[6,6],"maxMana":[6,6]}
{"t":"reveal","seat":0,"card":{"id":24,"base":"C90018_MB","name":"Obsidian Colossus"},"pos":{"location":2,"space":0}}
{"t":"reveal","seat":1,"card":{"id":25,"base":"C90011_MB","name":"Valkyrie Lancer"},"pos":{"location":2,"space":0}}
{"t":"damage","source":24,"target":25,"amount":7}
{"t":"kill","seat":1,"card":25}
{"t":"end","utc":"2026-12-19T21:15:00Z","outcome":"Loss","reason":"Score","round":6}
{"t":"result","vp":{"before":128,"after":120}}"#;

    let match_3 = r#"{"t":"match","logId":"sample-03","queue":"Casual","localSeat":0,"players":[{"seat":0,"name":"You","deck":{"name":"Wind & Spark (Draft)","cards":[{"key":"C90001_MC_V00000"},{"key":"C90004_MB_V00000"},{"key":"C90006_MB_V00000"},{"key":"C90007_SB_V00000"},{"key":"C90009_MB_V00000"},{"key":"C90010_SB_V00000"},{"key":"C90012_MB_V00000"},{"key":"C90014_MB_V00000"},{"key":"C90015_SB_V00000"},{"key":"C90017_MB_V00000"}]}},{"seat":1,"name":"Rival"}]}
{"t":"phase","round":1,"hand":[4,4],"deck":[21,21],"mana":[1,1],"maxMana":[1,1]}
{"t":"location","index":0,"name":"Open Meadow","description":"No special effect."}
{"t":"reveal","seat":0,"card":{"id":30,"base":"C90004_MB","name":"Lantern Scout"},"pos":{"location":0,"space":0}}
{"t":"phase","round":4,"hand":[3,3],"deck":[18,18],"mana":[4,4],"maxMana":[4,4]}
{"t":"location","index":2,"name":"Starfall Ridge","description":"On Reveal abilities trigger twice on round 4."}
{"t":"reveal","seat":0,"card":{"id":31,"base":"C90014_MB","name":"Cinder Phoenix"},"pos":{"location":2,"space":0}}
{"t":"reveal","seat":1,"card":{"id":32,"base":"C90013_MB","name":"Ashwood Stag"},"pos":{"location":2,"space":0}}
{"t":"move","seat":0,"card":30,"pos":{"location":2,"space":1}}
{"t":"end","utc":"2026-12-18T14:05:00Z","outcome":"Win","reason":"Concede","round":4}"#;

    let games = [match_1, match_2, match_3]
        .into_iter()
        .filter_map(sample_game)
        .collect();

    Library {
        root: PathBuf::from("Sample library"),
        cards,
        decks,
        games,
        logging: true,
        skipped: 0,
        extra: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_library_has_cards_decks_codes_and_timelines() {
        let lib = library();
        assert_eq!(lib.cards.len(), 18);
        assert_eq!(lib.decks.len(), 2);
        assert_eq!(lib.games.len(), 3);
        for deck in &lib.decks {
            let code = deck.game_code(&lib).expect("valid sample deck code");
            assert!(code.starts_with("OTCG2"));
        }
        for game in &lib.games {
            let events = game.events(&lib).expect("valid sample timeline");
            assert!(!events.is_empty());
        }
    }
}
