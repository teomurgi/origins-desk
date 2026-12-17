# Origins Desk

A Windows and macOS companion for Origins TCG. Browse your collection, build decks, and review logged matches using game data stored on your computer.

## Build and run

Install [Rust 1.90 or later](https://rustup.rs/) with Cargo. Open your collection in Origins TCG at least once so the game caches its catalog and your inventory.

### Windows 10 and 11 (x64)

Install Visual Studio Build Tools with **Desktop development with C++**, including the Windows SDK. Use the default MSVC Rust toolchain. In PowerShell from the project directory:

```powershell
.\build.cmd
.\target\release\origins-desk.exe
```

The executable includes SQLite, fonts and UI assets. You can move it out of the build directory. The Windows GitHub Actions workflow also builds the executable and uploads it as an artifact after the tests pass.

### macOS

Install the Xcode Command Line Tools, then run:

```sh
zsh build.command
open "Origins Desk.app"
```

The build script creates an ad-hoc signed app in the project directory.

### Development and optional artwork

On either platform, run `cargo run --locked` for development and `cargo test --locked` for tests.

For card illustrations, install [uv](https://docs.astral.sh/uv/) and run `uv run prepare_art.py`. This downloads public renders for the active catalog without reading your inventory. Refresh Origins Desk afterward. Run the script again after game updates to fetch new artwork.

## Using the app

- **Cards:** Search by name or ability, filter by ownership and stats, and inspect variants. Hover over a compact card entry to see the full card.
- **Decks:** Inspect saved game decks and their records. Choose **Copy deck code**, then use **Import** in Origins TCG. The code is not the deck's internal ID.
- **Builder:** Start a draft or edit a copy of a game deck. A complete deck has one Legendary and 12 distinct base cards, with two copies of each base card. Saving a draft does not change the game deck.
- **Matches:** Enable match logging, restart Origins TCG, then finish a game. Review reveals by round and hover over locations for their effects. Win rates count logged wins and losses only. Deck records match the starting card list, not the deck name.

## Local data

| Platform | Origins TCG game data | Origins Desk drafts, history and artwork |
| --- | --- | --- |
| Windows | `%USERPROFILE%\AppData\LocalLow\Koin Games\Origins TCG` | `%LOCALAPPDATA%\Origins Desk` |
| macOS | `~/Library/Application Support/io.koingames.originstcg.game` | `~/Library/Application Support/Origins Desk` |

If your game uses a different folder, set `ORIGINS_GAME_DIR` to the directory containing `Data` and `beamable` before launching the app, artwork script or MCP server. The logging toggle edits the `MatchLog` section of the game's `CompanionFiles.ini`.

## MCP access

The app includes a read-only [Model Context Protocol](https://modelcontextprotocol.io/) server. Build the app first. Configure a **stdio** server with `--mcp` as its sole argument and the absolute path to the executable as its command. No HTTP port is required.

- Windows: `target\release\origins-desk.exe`. For a JSON configuration, use forward slashes or escape each backslash as `\\`.
- macOS: `Origins Desk.app/Contents/MacOS/origins-desk`. The included `.mcp.json` uses this path relative to the project root.

Start with `overview`. Use `search_cards`, `search_decks`, or `search_matches`, then pass a returned key or ID to `get_card`, `get_deck`, or `get_match`. `analyze_deck` checks a proposed list of card keys and returns an import code for a complete deck without saving it.

`current_view` requires the desktop app to be open. It includes the current selection, filters, and unsaved Builder draft. The other tools can read local data with the app closed. Only connect clients you trust with this information.
