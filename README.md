# Origins Desk

A macOS companion for Origins TCG. Browse your collection, build decks, and review logged matches using game data stored on your Mac.

## Build and run

Install the Xcode Command Line Tools and Rust 1.90 or later with Cargo. Open your collection in Origins TCG at least once so the game caches its catalog and your inventory.

```sh
zsh build.command
open "Origins Desk.app"
```

The build script creates an ad-hoc signed app in the project directory. For development, run `cargo run --locked`. Run the tests with `cargo test --locked`.

For card illustrations, install [uv](https://docs.astral.sh/uv/) and run `uv run prepare_art.py`. This downloads public renders for the active catalog without reading your inventory. Refresh Origins Desk afterward. Run the script again after game updates to fetch new artwork.

## Using the app

- **Cards:** Search by name or ability, filter by ownership and stats, and inspect variants. Hover over a compact card entry to see the full card.
- **Decks:** Inspect saved game decks and their records. Choose **Copy deck code**, then use **Import** in Origins TCG. The code is not the deck's internal ID.
- **Builder:** Start a draft or edit a copy of a game deck. A complete deck has one Legendary and 12 distinct base cards, with two copies of each base card. Saving a draft does not change the game deck.
- **Matches:** Enable match logging, restart Origins TCG, then finish a game. Review reveals by round and hover over locations for their effects. Win rates count logged wins and losses only. Deck records match the starting card list, not the deck name.

Origins Desk reads `~/Library/Application Support/io.koingames.originstcg.game/`. The logging toggle edits the `MatchLog` section of the game's `CompanionFiles.ini`. Drafts, imported history, and artwork live in `~/Library/Application Support/Origins Desk/`.

## MCP access

The app includes a read-only [Model Context Protocol](https://modelcontextprotocol.io/) server. Build the app first. Clients that load `.mcp.json` from the project root can use the included configuration. For other clients, configure a **stdio** server with the absolute path to `Origins Desk.app/Contents/MacOS/origins-desk` as the command and `--mcp` as its sole argument. No HTTP port is required.

Start with `overview`. Use `search_cards`, `search_decks`, or `search_matches`, then pass a returned key or ID to `get_card`, `get_deck`, or `get_match`. `analyze_deck` checks a proposed list of card keys and returns an import code for a complete deck without saving it.

`current_view` requires the desktop app to be open. It includes the current selection, filters, and unsaved Builder draft. The other tools can read local data with the app closed. Only connect clients you trust with this information.
