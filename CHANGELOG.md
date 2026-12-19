# Changelog

## v0.6.0 (2026-12-19)

### Added

- Compare damage, movement and card performance across matches.

[Full changelog](https://github.com/teomurgi/origins-desk/compare/v0.5.0...v0.6.0)
## v0.5.0 (2026-12-19)

### Added

- Record full game timelines with movement, combat and progression details.

### Documentation

- Show card movement filters in the Matches preview.

[Full changelog](https://github.com/teomurgi/origins-desk/compare/v0.4.1...v0.5.0)
## v0.4.1 (2026-12-18)

### Fixed

- Keep health icons out of results for “heal”.

[Full changelog](https://github.com/teomurgi/origins-desk/compare/v0.4.0...v0.4.1)
## v0.4.0 (2026-12-18)

### Added

- Check for new releases at startup with changelog popup. Check GitHub Releases asynchronously on launch and show an in-app modal with the parsed changelog, a link to the website download section, Later dismissal with a top-bar update badge, and Skip this version persistence.

[Full changelog](https://github.com/teomurgi/origins-desk/compare/v0.3.1...v0.4.0)

## v0.3.1 (2026-12-18)

### Fixed

- Use the bundled Montserrat font as the default UI font so regular text renders consistently across platforms and does not depend on system fonts (including Wine/Proton environments without Windows core fonts).

[Full changelog](https://github.com/teomurgi/origins-desk/compare/v0.3.0...v0.3.1)

## v0.3.0 (2026-12-18)

### Added

- Automatic card artwork in Rust. Replaces `prepare_art.py` and the `uv`/Python dependency with a pure-Rust background sync that caches active catalog card renders on launch and after game updates, showing live progress and offline retry in the header.
- Omarchy Linux package (Arch `x86_64`). Builds and publishes `.pkg.tar.zst` releases, resolving Steam Proton game data and XDG storage on Linux.
- Promotional website and GitHub Pages deployment.

[Full changelog](https://github.com/teomurgi/origins-desk/compare/v0.2.0...v0.3.0)

## v0.2.0 (2026-12-18)

### Added

- Build a draft from cards your rival revealed. Choose Build from rival cards in Matches. Each base card counts twice even when revealed only once. Unseen slots stay empty, and unsaved edits are protected.
- Copy OTCG2 codes for partial decks. Copy deck code now works with as little as one card, even without a Legendary. The MCP tools also return partial codes. A complete deck is still required to play.

### Documentation

- Add MIT license. Clarify that Origins TCG content is not covered by the MIT license.

### Fixed

- Keep card artwork and stats inside the gallery while scrolling. Cards and Builder no longer draw images over search and filter controls at fractional card sizes.

[Full changelog](https://github.com/teomurgi/origins-desk/compare/v0.1.0...v0.2.0)
