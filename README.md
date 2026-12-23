# Nox

Less memory. More magic.

Native macOS notch utility in development. No published benchmarks or release builds yet.

- [Product brief](docs/brief.txt)
- [Technical decision](docs/01-decision.md)
- [Architecture and interactions](docs/02-architecture.md)
- [Measurement plan](docs/03-validation.md)
- [Decision log](docs/04-suivi.md)

## Phase 1 · Local prototype

Requires macOS 14+, Apple command line tools and current stable Rust. Apple Silicon is the initial target. Run from the repository root.

```sh
cargo test --locked
scripts/build-mac.sh
```

Open the new Nox.app at the printed path. Each build has an isolated directory. The ad hoc signature is only for local testing. This is not a notarized download. Keep Gatekeeper enabled. A manually triggered GitHub Actions build checks linking, packaging and local signature only. Private macOS runners may incur costs. No build is triggered on push.

The menu bar item toggles virtual notches on all displays without a detected notch, replays the intro or quits. For a control run without the initial animation, quit Nox first and launch the new bundle with:

```sh
open "/path/to/Nox.app" --args --no-intro
```

The prototype renders a brand mark when expanded. It does not include media, HUD, shelf, clipboard, calendar, monitoring, licensing or production updates yet. See [the Mac test sheet](docs/05-mac.md) before treating the prototype as validated.
