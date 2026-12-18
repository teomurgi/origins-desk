# Origins Desk

**Find the missing card. Build the deck. See what happened in lane three.**

Origins Desk is an **unofficial, fan-made companion** for [Origins TCG](https://www.origins-tcg.com/) on Windows, macOS and Omarchy Linux. It reads your local collection, saved decks and match logs. No account or manual card entry required.

[Get started](#get-started) · [Decks](#read-the-curve) · [Builder](#find-the-last-two-copies) · [Matches](#what-happened-in-lane-three) · [MCP](#ask-your-deck-a-question)

![Cards gallery with full card text, collection progress by rarity and Aladdin’s variants and saved decks](docs/screenshots/cards.png)

Search for an ability like `discard`, set a mana ceiling and choose **Owned**. You can read the cards side by side, switch to a list to compare stats, or pick a card to see which decks use it.

## Read the curve

The **Decks** tab puts the mana curve, stats and ability text on one screen. Spot a gap? Choose **Build a copy** to try a change without touching your in-game deck.

![Legion’s mana curve and 13 slots, with mana, power, health and abilities shown side by side](docs/screenshots/decks.png)

## Find the last two copies

The Legion draft below is at **23/25**. It already has its Legendary, so one more base card fills both remaining spaces. Search `on reveal` in **Builder** to compare candidates while the deck stays in view.

![Builder showing On Reveal cards next to a Legion draft with one base slot left](docs/screenshots/builder.png)

A complete deck has one Legendary and 12 distinct base cards, two copies each. Save as many local drafts as you like. Choose **Copy deck code** in Builder or Decks, then **Import** in Origins TCG. You can copy a partial deck with as little as one card, even without a Legendary. Empty slots stay empty. Complete the deck before playing.

## What happened in lane three?

**Matches** shows each reveal in order, who played it and which location was in that lane. Hover over a location to read its effect. If a location changed mid-game, earlier plays keep the original location. Cards played before a location turned face up are marked **Unrevealed**.

Select a match and choose **Build from rival cards** to start a new Builder draft. It takes the first Legendary and up to 12 distinct base cards your rival revealed from the active catalog, even if you don’t own them. The log can include generated cards and won’t show cards they never revealed. Adjust the list, then choose **Save draft**.

![Match timeline showing both players’ reveals, locations and card abilities alongside the starting deck](docs/screenshots/matches.png)

Enable **match logging** in Matches, restart Origins TCG and finish a game. Records follow the starting card list, so renaming a deck won’t split its results. Win rates count only wins and losses in available logs.

*Screenshots show the native app with example decks and anonymized match dates.*

## Get started

Open your collection in Origins TCG once so the game caches the catalog and inventory. Then choose a build below. To get the illustrated gallery shown above, follow [Add card artwork](#add-card-artwork).

### Windows 10 and 11 (x64)

**Prebuilt:** Download `origins-desk-<version>-windows-x64.zip` from the [latest release](https://github.com/teomurgi/origins-desk/releases/latest), unzip it and run `origins-desk.exe`. The executable is unsigned, so Windows may show a SmartScreen prompt.

**From source:** Install [Rust 1.90+](https://rustup.rs/) with the default MSVC toolchain and Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK. Run in PowerShell from the project directory:

```powershell
.\build.cmd
.\target\release\origins-desk.exe
```

SQLite, fonts and UI assets are bundled in the executable.

### macOS

**Prebuilt:** Download `origins-desk-<version>-macos-universal.zip` from the [latest release](https://github.com/teomurgi/origins-desk/releases/latest) and unzip it. The universal app runs on Apple silicon and Intel Macs. It is ad-hoc signed rather than Apple-notarized, so remove the download quarantine before first launch:

```sh
xattr -dr com.apple.quarantine "Origins Desk.app"
open "Origins Desk.app"
```

**From source:** Install the Xcode Command Line Tools and [Rust 1.90+](https://rustup.rs/). Run from the project directory:

```sh
zsh build.command
open "Origins Desk.app"
```

The script creates an ad-hoc signed app in the project directory.

### Omarchy Linux (Arch, x86_64)

Run [Origins TCG](https://store.steampowered.com/app/4429430/) through Steam Proton and open your collection once. Origins Desk runs natively.

**Prebuilt:** Download the `origins-desk-<version>-1-x86_64.pkg.tar.zst` package from a [release](https://github.com/teomurgi/origins-desk/releases) with Linux builds, or unzip the `origins-desk-omarchy-x86_64` artifact from GitHub Actions. Install from the download directory:

```sh
sudo pacman -U ./origins-desk-*-x86_64.pkg.tar.zst
```

**From source:** In the repository, run `sudo pacman -S --needed base-devel rust`, then build and install as your regular user:

```sh
cd linux
makepkg -si
```

Open **Origins Desk** from the app launcher or run `origins-desk`. For artwork, install `uv` and run `uv run /usr/share/origins-desk/prepare_art.py`. If your Steam library is on another drive, set `ORIGINS_GAME_DIR` to the game data folder shown below, not the game installation folder.

For development on any platform, use `cargo run --locked` and `cargo test --locked`.

### Add card artwork

The list view works without artwork. To enable illustrated cards, install [uv](https://docs.astral.sh/uv/) and run this from the source directory:

```sh
uv run prepare_art.py
```

The script downloads public renders for the active card catalog without reading your inventory. Choose **Refresh** in Origins Desk afterward. Run the script again after game updates to fetch new cards.

## Ask your deck a question

Origins Desk includes a read-only [Model Context Protocol](https://modelcontextprotocol.io/) server. Connect an MCP client and try:

> I have one slot left. Which On Reveal cards do I own that cost three mana or less and fit my current draft?

> Compare my ranked record with this exact deck against games where my opponent revealed Watson. Show the sample sizes.

<details>
<summary><strong>Connect an MCP client and explore the nine tools</strong></summary>

Configure a **stdio** server with the absolute executable path as the command and `--mcp` as its sole argument. No HTTP port is required.

- **Windows:** `target\release\origins-desk.exe` or the extracted executable. Use forward slashes or escaped backslashes in JSON.
- **Omarchy Linux:** `/usr/bin/origins-desk`.
- **macOS:** `Origins Desk.app/Contents/MacOS/origins-desk`. The included [.mcp.json](.mcp.json) uses this path relative to the project root.

| Task | Tools |
| --- | --- |
| Check collection progress, logging and overall record | `overview` |
| See the active tab, filters, selection and unsaved draft | `current_view` |
| Find cards, inspect variants and request artwork | `search_cards`, `get_card` |
| Inspect game decks and saved drafts | `search_decks`, `get_deck` |
| Check a proposed list and generate an import code without saving | `analyze_deck` |
| Filter by matchup or location and inspect individual reveals | `search_matches`, `get_match` |

Use the keys and IDs returned by searches for detail lookups. Only `current_view` needs the desktop app open. Connect clients you trust with your collection, match history and unsaved edits.

</details>

<details>
<summary><strong>Where your data lives</strong></summary>

| Platform | Origins TCG game data | Origins Desk drafts, history and artwork |
| --- | --- | --- |
| Windows | `%USERPROFILE%\AppData\LocalLow\Koin Games\Origins TCG` | `%LOCALAPPDATA%\Origins Desk` |
| macOS | `~/Library/Application Support/io.koingames.originstcg.game` | `~/Library/Application Support/Origins Desk` |
| Omarchy Linux | `steamapps/compatdata/4429430/pfx/drive_c/users/steamuser/AppData/LocalLow/Koin Games/Origins TCG` under the native or Flatpak Steam directory | `$XDG_DATA_HOME/origins-desk` (default `~/.local/share/origins-desk`) |

If the game uses a different folder, set `ORIGINS_GAME_DIR` to the directory containing `Data` and `beamable` before launching the app, artwork script or MCP server. The logging toggle edits the `MatchLog` section of the game’s `CompanionFiles.ini`.

</details>

## Releases

GitHub Actions builds and tests all three platforms on pushes to `main`, version tags and pull requests. For a release, update `Cargo.toml` and `Cargo.lock`, then use [git-cliff](https://git-cliff.org/) to prepend the new section to the [changelog](CHANGELOG.md):

```sh
git-cliff --unreleased --tag vX.Y.Z --prepend CHANGELOG.md
# Commit the version and reviewed changelog before tagging.
git tag -a vX.Y.Z -m "vX.Y.Z"
git push --atomic origin main vX.Y.Z
```

The tag must match `Cargo.toml` and a `## vX.Y.Z` heading in `CHANGELOG.md`. Once all builds pass, GitHub publishes that section as the release notes alongside the macOS and Windows ZIPs, the Omarchy package and `SHA256SUMS.txt`. Each download includes the app and `prepare_art.py`.

## Copyright and fan project notice

The screenshots show the Origins Desk app. The card designs shown within them are © [Origins TCG](https://www.origins-tcg.com/).

Origins Desk is an independent, unofficial fan project. It is not affiliated with, sponsored by or endorsed by Origins TCG or Koin Games.

## License

The Origins Desk code is released under the [MIT License](LICENSE). This license does not cover Origins TCG cards, artwork, imagery or other third-party content, which remains subject to its owners’ rights.
