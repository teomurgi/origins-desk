#![cfg_attr(feature = "app-store", allow(dead_code))]

use crate::{artwork, data};
use anyhow::Result;
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const RELEASES_API: &str = "https://api.github.com/repos/teomurgi/origins-desk/releases/latest";
pub const DOWNLOAD_URL: &str = "https://teomurgi.github.io/origins-desk/#download";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);

pub fn current_version() -> String {
    std::env::var("ORIGINS_DESK_CURRENT_VERSION")
        .ok()
        .map(|v| v.trim().trim_start_matches('v').to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| CURRENT_VERSION.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    Heading(String),
    Bullet(String),
    Paragraph(String),
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

pub async fn check() -> Option<Release> {
    tokio::task::spawn_blocking(check_blocking)
        .await
        .ok()
        .flatten()
}

fn check_blocking() -> Option<Release> {
    let agent = artwork::http_agent(CHECK_TIMEOUT);
    let mut response = agent
        .get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", &format!("origins-desk/{CURRENT_VERSION}"))
        .call()
        .ok()?;
    let bytes = response.body_mut().read_to_vec().ok()?;
    let release: ApiRelease = serde_json::from_slice(&bytes).ok()?;
    if release.draft || release.prerelease {
        return None;
    }
    let current_str = current_version();
    let current = parse_semver(&current_str)?;
    let latest = parse_semver(&release.tag_name)?;
    if latest <= current {
        return None;
    }
    let version = release.tag_name.trim_start_matches('v').to_owned();
    if is_skipped(&version) {
        return None;
    }
    let notes = parse_notes(&release.body);
    Some(Release { version, notes })
}

fn skipped_file() -> Result<PathBuf> {
    Ok(data::storage_dir()?.join("skipped_update.txt"))
}

fn read_skipped(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let version = raw.trim().trim_start_matches('v');
    (!version.is_empty()).then(|| version.to_owned())
}

fn write_skipped(path: &Path, version: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let clean = version.trim().trim_start_matches('v');
    fs::write(path, format!("{clean}\n"))?;
    Ok(())
}

fn is_skipped(version: &str) -> bool {
    skipped_file()
        .ok()
        .and_then(|path| read_skipped(&path))
        .as_deref()
        == Some(version)
}

pub fn skip_version(version: &str) -> Result<()> {
    write_skipped(&skipped_file()?, version)
}

pub fn open_download_page() -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(DOWNLOAD_URL).spawn()?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open").arg(DOWNLOAD_URL).spawn()?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("cmd")
            .args(["/C", "start", "", DOWNLOAD_URL])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
    }
    Ok(())
}

fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw.trim().trim_start_matches('v');
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn clean_inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find("](") {
            let after_mid = &after_open[close + 2..];
            if let Some(end) = after_mid.find(')') {
                out.push_str(&after_open[..close]);
                rest = &after_mid[end + 1..];
                continue;
            }
        }
        out.push('[');
        rest = after_open;
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "").trim().to_owned()
}

fn parse_notes(body: &str) -> Vec<Note> {
    let mut notes = Vec::new();
    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        // Skip trailing compare links such as `[Full changelog](https://...)`.
        if line.starts_with("[Full changelog](") && line.ends_with(')') {
            continue;
        }
        if let Some(heading) = line.strip_prefix('#') {
            let text = clean_inline(heading.trim_start_matches('#').trim());
            if !text.is_empty() {
                notes.push(Note::Heading(text));
            }
        } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            let text = clean_inline(item);
            if !text.is_empty() {
                notes.push(Note::Bullet(text));
            }
        } else {
            let text = clean_inline(line);
            if !text.is_empty() {
                notes.push(Note::Paragraph(text));
            }
        }
    }
    if notes.is_empty() {
        notes.push(Note::Paragraph(
            "A newer version of Origins Desk is ready to download.".into(),
        ));
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_tags_with_or_without_v_prefix() {
        assert!(parse_semver("v0.4.0") > parse_semver("0.3.0"));
        assert!(parse_semver("v1.0.0") > parse_semver("v0.9.9"));
        assert!(parse_semver("v0.3.0") == parse_semver("0.3.0"));
        assert!(parse_semver("v0.2.9") < parse_semver("0.3.0"));
        assert_eq!(parse_semver("not-a-version"), None);
    }

    #[test]
    fn parses_release_changelog_notes_cleanly() {
        let body = "\
### Added

- Automatic card artwork in **Rust**. Replaces `prepare_art.py` and [uv](https://docs.astral.sh/uv/).
- Omarchy Linux package.

### Fixed

* Keep card artwork inside the gallery.

[Full changelog](https://github.com/teomurgi/origins-desk/compare/v0.2.0...v0.3.0)
";
        let notes = parse_notes(body);
        assert_eq!(
            notes,
            vec![
                Note::Heading("Added".into()),
                Note::Bullet(
                    "Automatic card artwork in Rust. Replaces prepare_art.py and uv.".into()
                ),
                Note::Bullet("Omarchy Linux package.".into()),
                Note::Heading("Fixed".into()),
                Note::Bullet("Keep card artwork inside the gallery.".into()),
            ]
        );
    }

    #[test]
    fn empty_release_body_uses_fallback_message() {
        assert_eq!(
            parse_notes("   \n[Full changelog](https://example.com)\n"),
            vec![Note::Paragraph(
                "A newer version of Origins Desk is ready to download.".into()
            )]
        );
    }

    #[test]
    fn persists_and_reads_skipped_version() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("origins-desk-skip-test-{stamp}"));
        let file = dir.join("skipped_update.txt");
        assert_eq!(read_skipped(&file), None);

        write_skipped(&file, "v0.3.1").unwrap();
        assert_eq!(read_skipped(&file).as_deref(), Some("0.3.1"));

        let _ = fs::remove_dir_all(&dir);
    }
}
