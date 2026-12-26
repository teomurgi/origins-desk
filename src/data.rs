use crate::history::{self, Game};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Default, Debug, Clone)]
pub struct Library {
    pub root: PathBuf,
    pub cards: Vec<Collectible>,
    pub decks: Vec<Deck>,
    pub games: Vec<Game>,
    pub logging: bool,
    pub skipped: usize,
    pub extra: usize,
}

#[derive(Debug, Clone)]
pub struct Collectible {
    pub key: String,
    pub name: String,
    pub kind: String,
    pub rarity: String,
    pub alignment: Option<String>,
    pub mana: Option<u64>,
    pub power: Option<u64>,
    pub health: Option<u64>,
    pub ability: String,
    pub variants: Vec<String>,
    pub art: Option<PathBuf>,
    pub portrait: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Deck {
    pub name: String,
    pub keys: Vec<String>,
}

impl Library {
    pub fn card(&self, key: &str) -> Option<&Collectible> {
        self.cards.iter().find(|c| c.key == key)
    }
    pub fn name<'a>(&'a self, key: &'a str) -> &'a str {
        self.card(key).map(|c| c.name.as_str()).unwrap_or(key)
    }
}

pub fn base(key: &str) -> &str {
    key.split_once("_V").map_or(key, |(id, _)| id)
}

pub(crate) fn plain_description(s: &str) -> String {
    let mut plain = String::new();
    for (i, part) in s.split('<').enumerate() {
        if i > 0
            && let Some((tag, rest)) = part.split_once('>')
        {
            match tag {
                "sprite name=power" => plain.push_str(" power"),
                "sprite name=health" => plain.push_str(" health"),
                _ => {}
            }
            plain.push_str(rest);
        } else {
            plain.push_str(part);
        }
    }
    plain
}

fn ability(card: &Value) -> String {
    let Some(s) = card["AbilityDescription"].as_str() else {
        return String::new();
    };
    let mut plain = plain_description(s);
    if let Some(args) = card["DescriptionArguments"].as_object() {
        for (key, arg) in args {
            if let Some(value) = arg["DefaultValue"].as_str() {
                plain = plain.replace(&format!("{{{key}}}"), value);
            }
        }
    }
    plain
}

fn list(root: &Path, depth: usize) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(root).with_context(|| format!("Cannot open {}", root.display()))? {
        let entry = entry?;
        if depth == 0 {
            paths.push(entry.path());
        } else if entry.file_type()?.is_dir() {
            paths.extend(list(&entry.path(), depth - 1)?);
        }
    }
    Ok(paths)
}

fn inventory(root: &Path) -> Result<Value> {
    let mut files = list(&root.join("beamable/cache"), 3)?;
    files.retain(|p| p.extension().is_some_and(|ext| ext == "json"));
    files.sort_by_cached_key(|p| p.metadata().and_then(|m| m.modified()).ok());
    for file in files.iter().rev() {
        let bytes = fs::read(file)?;
        if !bytes.windows(7).any(|s| s == b"\"items\"") {
            continue;
        }
        let value: Value = serde_json::from_slice(&bytes)
            .context("Inventory is being updated. Try refreshing.")?;
        if value["items"].as_array().is_some_and(|groups| {
            groups.iter().any(|g| {
                g["id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("items.CardVariant."))
            })
        }) {
            return Ok(value);
        }
    }
    anyhow::bail!("No card inventory yet. Open your collection in Origins TCG, then refresh.")
}

fn property<'a>(item: &'a Value, key: &str) -> Option<&'a str> {
    item["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == key)?["value"]
        .as_str()
}

fn collection(root: &Path, storage: &Path) -> Result<Library> {
    let mut variants = BTreeMap::<String, Vec<String>>::new();
    let mut decks = vec![];
    let inv = inventory(root)?;
    for group in inv["items"]
        .as_array()
        .context("Missing inventory groups")?
    {
        let id = group["id"].as_str().unwrap_or_default();
        for item in group["items"].as_array().into_iter().flatten() {
            if id.starts_with("items.CardVariant.") {
                let Some(key) = property(item, "CardKey") else {
                    continue;
                };
                let card = property(item, "BaseCardKey").unwrap_or_else(|| base(key));
                if !card.starts_with('C') {
                    continue;
                }
                let entries = variants.entry(card.to_owned()).or_default();
                if !entries.iter().any(|v| v == key) {
                    entries.push(key.to_owned());
                }
            } else if id == "items.Deck.Web2Deck" {
                let Some(config) = property(item, "Config") else {
                    continue;
                };
                let d: Value = serde_json::from_str(config).context("Cannot read saved deck")?;
                let keys = d["Cards"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|c| c["CardId"] != 0)
                    .filter_map(|c| c["CardKey"].as_str())
                    .filter(|key| key.starts_with('C'))
                    .map(|k| base(k).to_owned())
                    .collect();
                decks.push(Deck {
                    name: d["DisplayName"].as_str().unwrap_or("Untitled").to_owned(),
                    keys,
                });
            }
        }
    }
    let catalog = list(&root.join("Data/production"), 1)?
        .into_iter()
        .map(|p| p.join("CardBaseData"))
        .filter(|p| p.is_dir())
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
        .context("No game card catalog found")?;
    let artwork = storage.join("Artwork");
    let mut cards = vec![];
    for file in list(&catalog, 0)? {
        if file.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let c: Value = serde_json::from_slice(&fs::read(&file)?)
            .with_context(|| format!("Invalid card file {}", file.display()))?;
        if c["IsCollectible"] != true || c["Status"] != "Active" {
            continue;
        }
        let key = c["Key"].as_str().context("Missing card key")?;
        if c["Type"] == "Commander" {
            continue;
        }
        cards.push(Collectible {
            key: key.to_owned(),
            name: c["Name"].as_str().unwrap_or(key).to_owned(),
            kind: c["Type"].as_str().unwrap_or_default().to_owned(),
            rarity: c["Rarity"].as_str().unwrap_or_default().to_owned(),
            alignment: c["SubType"]
                .as_str()
                .filter(|s| matches!(*s, "Good" | "Evil"))
                .map(str::to_owned),
            mana: c["ManaCost"].as_u64(),
            power: c["Power"].as_u64(),
            health: c["Health"].as_u64(),
            ability: ability(&c),
            variants: variants.remove(key).unwrap_or_default(),
            art: cached_image(&artwork, key, "-window"),
            portrait: cached_image(&artwork, key, "-portrait"),
        });
    }
    ensure!(
        !cards.is_empty(),
        "No active cards in the current game catalog"
    );
    cards.sort_by_cached_key(|c| c.name.to_lowercase());
    decks.sort_by_cached_key(|d| d.name.to_lowercase());
    Ok(Library {
        root: root.into(),
        cards,
        decks,
        extra: variants.len(),
        ..Default::default()
    })
}

fn cached_image(dir: &Path, key: &str, suffix: &str) -> Option<PathBuf> {
    if !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    let file = dir.join(format!("{key}{suffix}.png"));
    file.is_file().then_some(file)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn storage_dir() -> Result<PathBuf> {
    #[cfg(windows)]
    let base = PathBuf::from(env::var_os("LOCALAPPDATA").context("Missing LOCALAPPDATA")?);
    #[cfg(not(windows))]
    let base = PathBuf::from(env::var_os("HOME").context("Missing home directory")?)
        .join("Library/Application Support");
    Ok(base.join("Origins Desk"))
}

#[cfg(target_os = "linux")]
pub(crate) fn storage_dir() -> Result<PathBuf> {
    let base = match env::var_os("XDG_DATA_HOME").map(PathBuf::from) {
        Some(path) if path.is_absolute() => path,
        _ => PathBuf::from(env::var_os("HOME").context("Missing home directory")?)
            .join(".local/share"),
    };
    Ok(base.join("origins-desk"))
}

pub(crate) fn artwork_dir() -> Result<PathBuf> {
    Ok(storage_dir()?.join("Artwork"))
}

fn game_dir() -> Result<PathBuf> {
    if let Some(path) = env::var_os("ORIGINS_GAME_DIR").filter(|p| !p.is_empty()) {
        return Ok(path.into());
    }
    #[cfg(windows)]
    let root = PathBuf::from(env::var_os("USERPROFILE").context("Missing USERPROFILE")?)
        .join(r"AppData\LocalLow\Koin Games\Origins TCG");
    #[cfg(target_os = "linux")]
    let root = {
        let home = PathBuf::from(env::var_os("HOME").context("Missing home directory")?);
        let proton = "steamapps/compatdata/4429430/pfx/drive_c/users/steamuser/AppData/LocalLow/Koin Games/Origins TCG";
        [
            ".local/share/Steam",
            ".steam/steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ]
        .into_iter()
        .map(|steam| home.join(steam).join(proton))
        .find(|path| path.is_dir())
        .context(
            "Origins TCG Proton data not found. Open your collection or set ORIGINS_GAME_DIR.",
        )?
    };
    #[cfg(not(any(windows, target_os = "linux")))]
    let root = {
        if let Some(saved) = crate::macos_access::saved_game_dir()? {
            saved
        } else if crate::macos_access::is_sandboxed() {
            anyhow::bail!(
                "Select your Origins TCG data folder to connect your collection, decks and match history."
            );
        } else {
            storage_dir()?.with_file_name("io.koingames.originstcg.game")
        }
    };
    Ok(root)
}

fn load_library(read_only: bool) -> Result<Library> {
    let storage = storage_dir()?;
    let root = game_dir()?;
    let mut lib = collection(&root, &storage)?;
    lib.logging = history::logging(&root)?;
    let db = storage.join("history.sqlite3");
    (lib.games, lib.skipped) = if read_only {
        history::snapshot(&root, &db)?
    } else {
        fs::create_dir_all(&storage)?;
        history::import(&root, &db)?
    };
    Ok(lib)
}

pub fn load() -> Result<Library> {
    load_library(false)
}

pub(crate) fn snapshot() -> Result<Library> {
    load_library(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_game_values_and_inline_stats_in_ability_text() {
        let card = serde_json::json!({
            "AbilityDescription": "<b>On Reveal:</b> I get {DescriptionPower}<sprite name=power> and {DescriptionHealth}<sprite name=health>.",
            "DescriptionArguments": {
                "DescriptionPower": {"DefaultValue":"+3"},
                "DescriptionHealth": {"DefaultValue":"+1"}
            }
        });
        assert_eq!(ability(&card), "On Reveal: I get +3 power and +1 health.");
    }
}
