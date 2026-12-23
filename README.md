# Nox

**Less memory. More magic.**

Nox is a native macOS menu bar utility written in Rust with AppKit and Core Animation. It places an interactive panel beneath the camera or creates a virtual notch. The application is still in development. Linking, launch, permissions, display behavior and resource use need validation on macOS.

## Try the design without a Mac

```sh
cargo run --locked --example preview > Nox.html
```

Open Nox.html to try the six cards, run a sample timer or stopwatch and scrub the silent demo track. Tap any scene below to replay its opening. The standalone preview uses the same Rust drawing instructions for the cards, synthetic data and approximate CSS motion. It never accesses files, music, the calendar or the clipboard.

## Build locally on Apple Silicon

Use macOS 14 or newer, Apple command line tools and current stable Rust. Run from the repository root.

```sh
cargo test --locked --all-features
scripts/build-mac.sh
```

Open Nox.app at the printed path. Each build creates a new folder under dist with a local app, a ZIP and a DMG. The ad hoc signature is only for local testing. Keep Gatekeeper enabled. No Developer ID, notarization or automatic update service is configured.

## Use Nox

- Hover over the island. Click a page marker to jump directly to a card, swipe horizontally on the trackpad or click the title to cycle through Today, Focus, Stopwatch, Music, System and Agenda. The Nox menu offers the same three contextual controls as the active card.
- Open a player and select Connect Apple Music or Connect Spotify. Automation access may be required. The selected player is remembered for this session only.
- Drop local files on the island. Use File Shelf to drag them back out, preview, share or forget them.
- Open Clipboard, enable history and use Capture for each entry. Calendar requests access from Connect. These tools can be cleared and disabled in Settings.
- Settings includes display selection, reduced motion, energy saving and optional alerts for audio, Bluetooth audio and power. Local progress reports require opt-in and a cooperating application.

See [implementation status and limits](docs/06-etat.md) and [Mac checks](docs/05-mac.md) before testing.

## Diagnostics

```sh
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
python3 -m unittest discover -s benchmarks/tests
```

On a fresh Mac test session the following two commands exercise the native renderer and the actual panel. The first requires a new output directory named nox-gallery. Neither captures the desktop.

```sh
cargo run --locked --features gallery -- --render-gallery
cargo run --locked --features gallery -- --smoke
```

The [manual macOS workflow](.github/workflows/mac.yml) checks the build, exercises the panel and exports ten sample scenes. No job runs on push. Private macOS runners may incur costs.

## Project notes

- [Product brief](docs/brief.txt)
- [Technical decision](docs/01-decision.md)
- [Architecture and interactions](docs/02-architecture.md)
- [Measurement plan](docs/03-validation.md) and [reporting](benchmarks/ANALYZE.md)
- [Decision log](docs/04-suivi.md)
- [Optional offline verification](docs/07-distribution.md)
