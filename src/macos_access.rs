use anyhow::Result;
use std::path::{Path, PathBuf};

const GAME_FOLDER_NAME: &str = "io.koingames.originstcg.game";

pub fn is_sandboxed() -> bool {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("APP_SANDBOX_CONTAINER_ID").is_some()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

pub fn can_pick_folder() -> bool {
    cfg!(target_os = "macos")
}

/// If the user selected `Application Support` (or another parent folder) rather
/// than `io.koingames.originstcg.game` directly, descend automatically.
pub(crate) fn normalize_game_root(selected: PathBuf) -> PathBuf {
    let nested = selected.join(GAME_FOLDER_NAME);
    if !selected.join("beamable").is_dir() && nested.is_dir() {
        nested
    } else {
        selected
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::{GAME_FOLDER_NAME, is_sandboxed, normalize_game_root};
    use crate::data;
    use anyhow::{Context, Result, anyhow};
    use objc2::rc::Retained;
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::{
        MainThreadMarker, NSData, NSString, NSURL, NSURLBookmarkCreationOptions,
        NSURLBookmarkResolutionOptions,
    };
    use std::{
        ffi::CStr,
        fs,
        path::{Path, PathBuf},
        sync::Mutex,
    };

    const BOOKMARK_FILE: &str = "game_dir.bookmark";
    const PATH_FILE: &str = "game_dir.path";

    struct ActiveScope {
        url: Retained<NSURL>,
        path: PathBuf,
    }

    // NSURL is immutable and start/stopAccessingSecurityScopedResource are thread-safe.
    unsafe impl Send for ActiveScope {}

    impl Drop for ActiveScope {
        fn drop(&mut self) {
            unsafe {
                self.url.stopAccessingSecurityScopedResource();
            }
        }
    }

    static ACTIVE_SCOPE: Mutex<Option<ActiveScope>> = Mutex::new(None);

    fn real_home_dir() -> Option<PathBuf> {
        // Inside App Sandbox, $HOME points to the container; getpwuid returns the real home.
        unsafe {
            let pw = libc::getpwuid(libc::getuid());
            if pw.is_null() || (*pw).pw_dir.is_null() {
                return std::env::var_os("HOME").map(PathBuf::from);
            }
            let raw = CStr::from_ptr((*pw).pw_dir);
            Some(PathBuf::from(raw.to_string_lossy().into_owned()))
        }
    }

    fn suggested_initial_dir() -> Option<PathBuf> {
        let home = real_home_dir()?;
        let app_support = home.join("Library/Application Support");
        let game = app_support.join(GAME_FOLDER_NAME);
        if is_sandboxed() || game.is_dir() {
            // In sandbox, NSOpenPanel runs out-of-process in Powerbox and can navigate
            // to the real path if it exists, falling back cleanly if it does not.
            Some(game)
        } else if app_support.is_dir() {
            Some(app_support)
        } else {
            Some(home)
        }
    }

    fn url_to_path(url: &NSURL) -> Result<PathBuf> {
        let path = unsafe { url.path() }.context("Selected item has no filesystem path")?;
        Ok(PathBuf::from(path.to_string()))
    }

    fn save_bookmark(storage: &Path, url: &NSURL) -> Result<()> {
        fs::create_dir_all(storage)?;
        let options = NSURLBookmarkCreationOptions::NSURLBookmarkCreationWithSecurityScope;
        let data = unsafe {
            url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
                options, None, None,
            )
        }
        .map_err(|err| anyhow!("Cannot save folder permission: {err}"))?;
        let dest = storage.join(BOOKMARK_FILE);
        fs::write(&dest, data.bytes())
            .with_context(|| format!("Cannot write {}", dest.display()))?;
        Ok(())
    }

    fn save_plain_path(storage: &Path, path: &Path) -> Result<()> {
        fs::create_dir_all(storage)?;
        let dest = storage.join(PATH_FILE);
        fs::write(&dest, format!("{}\n", path.display()))
            .with_context(|| format!("Cannot write {}", dest.display()))?;
        Ok(())
    }

    fn activate_scoped_url(url: Retained<NSURL>) -> Result<PathBuf> {
        let started = unsafe { url.startAccessingSecurityScopedResource() };
        if !started {
            anyhow::bail!(
                "macOS denied access to the saved Origins TCG folder. Choose the folder again."
            );
        }
        let path = normalize_game_root(url_to_path(&url)?);
        let mut guard = ACTIVE_SCOPE.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(ActiveScope {
            url,
            path: path.clone(),
        });
        Ok(path)
    }

    pub fn saved_game_dir() -> Result<Option<PathBuf>> {
        let storage = data::storage_dir()?;
        if is_sandboxed() {
            {
                let guard = ACTIVE_SCOPE.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(active) = guard.as_ref() {
                    return Ok(Some(active.path.clone()));
                }
            }
            let bookmark_path = storage.join(BOOKMARK_FILE);
            if !bookmark_path.is_file() {
                return Ok(None);
            }
            let raw = fs::read(&bookmark_path)
                .with_context(|| format!("Cannot read {}", bookmark_path.display()))?;
            let ns_data = NSData::with_bytes(&raw);
            let mut is_stale = objc2::runtime::Bool::NO;
            let url = unsafe {
                NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                    &ns_data,
                    NSURLBookmarkResolutionOptions::NSURLBookmarkResolutionWithSecurityScope,
                    None,
                    &mut is_stale,
                )
            }
            .map_err(|err| {
                anyhow!(
                    "Saved Origins TCG folder access expired ({err}). Choose the folder again."
                )
            })?;
            let path = activate_scoped_url(url.clone())?;
            if is_stale.as_bool() {
                let _ = save_bookmark(&storage, &url);
            }
            Ok(Some(path))
        } else {
            let path_file = storage.join(PATH_FILE);
            if !path_file.is_file() {
                return Ok(None);
            }
            let raw = fs::read_to_string(&path_file)
                .with_context(|| format!("Cannot read {}", path_file.display()))?;
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            Ok(Some(normalize_game_root(PathBuf::from(trimmed))))
        }
    }

    pub fn pick_game_folder() -> Result<Option<PathBuf>> {
        let mtm = MainThreadMarker::new()
            .context("Folder picker must be opened from the main UI thread")?;
        let panel = unsafe { NSOpenPanel::openPanel(mtm) };
        unsafe {
            panel.setCanChooseFiles(false);
            panel.setCanChooseDirectories(true);
            panel.setAllowsMultipleSelection(false);
            panel.setCanCreateDirectories(false);
            panel.setShowsHiddenFiles(true);
            panel.setTitle(Some(&NSString::from_str("Select Origins TCG Data Folder")));
            panel.setMessage(Some(&NSString::from_str(
                "Choose your Origins TCG data folder (usually ~/Library/Application Support/io.koingames.originstcg.game).",
            )));
            panel.setPrompt(Some(&NSString::from_str("Grant Access")));
            if let Some(dir) = suggested_initial_dir()
                && let Some(dir_str) = dir.to_str()
            {
                let ns_dir = NSString::from_str(dir_str);
                let dir_url = NSURL::fileURLWithPath(&ns_dir);
                panel.setDirectoryURL(Some(&dir_url));
            }
        }
        let response = unsafe { panel.runModal() };
        if response != NSModalResponseOK {
            return Ok(None);
        }
        let Some(url) = (unsafe { panel.URL() }) else {
            return Ok(None);
        };
        let storage = data::storage_dir()?;
        if is_sandboxed() {
            save_bookmark(&storage, &url)?;
            let path = activate_scoped_url(url)?;
            Ok(Some(path))
        } else {
            let path = normalize_game_root(url_to_path(&url)?);
            save_plain_path(&storage, &path)?;
            Ok(Some(path))
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use anyhow::Result;
    use std::path::PathBuf;

    pub fn saved_game_dir() -> Result<Option<PathBuf>> {
        Ok(None)
    }

    pub fn pick_game_folder() -> Result<Option<PathBuf>> {
        Ok(None)
    }
}

pub fn saved_game_dir() -> Result<Option<PathBuf>> {
    imp::saved_game_dir()
}

pub fn pick_game_folder() -> Result<Option<PathBuf>> {
    imp::pick_game_folder()
}

pub fn default_game_folder_hint() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "~/Library/Application Support/io.koingames.originstcg.game"
    }
    #[cfg(windows)]
    {
        "%USERPROFILE%\\AppData\\LocalLow\\Koin Games\\Origins TCG"
    }
    #[cfg(target_os = "linux")]
    {
        "Steam Proton compatdata/4429430/.../Koin Games/Origins TCG"
    }
}

#[allow(dead_code)]
fn _assert_path_used(_: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn normalizes_parent_application_support_selection() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let parent = std::env::temp_dir().join(format!("origins-desk-norm-{stamp}"));
        let nested = parent.join(GAME_FOLDER_NAME);
        fs::create_dir_all(&nested).unwrap();

        assert_eq!(normalize_game_root(parent.clone()), nested);
        assert_eq!(normalize_game_root(nested.clone()), nested);

        let _ = fs::remove_dir_all(&parent);
    }
}
