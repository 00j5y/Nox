# Contributing to Nox

Thanks for taking a look. Nox is a small native notch utility for macOS, and it has to stay small: quiet when idle, private by default, smooth when it moves.

## Where help matters most

Nox has only run on GitHub's virtual Macs so far. Tests on real hardware are the most useful thing you can bring:

- a MacBook with a real notch, and a 120 Hz display
- an Intel Mac
- several displays, full screen apps and Spaces
- AirPods, Apple Music and Spotify
- locking and unlocking the session

The [Mac checklist](docs/05-mac.md) lists what to try, and [the state of the project](docs/06-etat.md) lists the known limits. Both are in French. Reports in English or French are welcome.

## Report a problem

Open an issue with:

- your Mac model, macOS version and displays
- the Nox version or commit
- what you did, what you expected, and what happened
- a short screen recording if it is about motion or position

Issues are public. Hide names, calendar events, clipboard text and file names before you attach a picture.

## Suggest a change

Small fixes can go straight to a pull request. For a new feature, a new dependency or a change of structure, open an issue first so nobody works for nothing.

## Set up

On a Mac you need macOS 14 or later, Apple's command line tools and stable Rust.

```sh
xcode-select --install
scripts/build-mac.sh
```

The app lands in a new `dist/local.*` folder, built for your Mac's processor. For a build that covers both Apple Silicon and Intel:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
NOX_UNIVERSAL=1 scripts/build-mac.sh
```

No Mac? The portable core builds and tests on Linux, and the scenes can be viewed in a browser:

```sh
cargo run --locked --example preview > Nox.html
```

## Find your way

| Path | What it holds |
| --- | --- |
| `src/*.rs` | Portable core: scenes, wings, icons, activities. No AppKit here. |
| `src/mac/` | Everything that talks to macOS: windows, rendering, system events |
| `scripts/` | Build and measurement |
| `benchmarks/` | Memory and CPU probe, with its report tools |
| `docs/` | Brief, decisions, architecture and checklists |

Put logic in the portable core whenever you can, so it can be tested without a Mac.

## Check your work

Run these before you open a pull request:

```sh
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
python3 -m unittest discover -s benchmarks/tests
```

On a Mac, also run the quick launch test and draw every scene to `nox-gallery/`. That folder must not exist beforehand.

```sh
cargo run --locked --features gallery -- --smoke
cargo run --locked --features gallery -- --render-gallery
```

From Linux, you can still check the Mac code without linking it:

```sh
rustup target add aarch64-apple-darwin
cargo clippy --locked --target aarch64-apple-darwin --all-targets --all-features -- -D warnings
```

For each pull request, GitHub runs the format, Clippy and test commands above on Linux, with Clippy for the Mac code too. The tests also check the docs: linked files, the first option after `…/MacOS/Nox` or `cargo run … --`, and full settings paths in bold must exist.

The Mac workflow on GitHub is started by a maintainer. It does not run on pull requests.

## House rules

- **Light.** The targets are 15 MB at most and under 0.1% CPU at idle. No polling while nothing happens: listen for system events.
- **Private.** No account, no telemetry, no network call without a switch the user turned on. Never read the clipboard in the background.
- **Few dependencies.** Each new one needs a good reason.
- **Comfortable for everyone.** Respect Reduce Motion and give controls a VoiceOver label.
- **Careful with private macOS interfaces.** Use one only when there is no public way, with a fallback, and document it.
- **Honest numbers.** Publish a measurement only with the Mac, the macOS version and the method behind it.
- **Original work.** Do not copy code, artwork or sounds from other notch apps, including Alcove and Boring Notch.

## Pull requests

- Keep one subject per pull request.
- Say why the change is needed and how you tested it, including what you could not test.
- Add before and after pictures when something visible changes.
- Add a test when you change the portable core.
- Update the docs when behaviour changes.

A maintainer reviews every change before it is merged.

## Licence

Nox is released under the [MIT licence](LICENSE). By sending a contribution, you agree that it is shared under the same licence and confirm that you have the right to share it.
