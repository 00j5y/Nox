<div align="center">

<a href="https://20ch.github.io/Nox/"><img src="docs/assets/banner.png" alt="Nox" width="100%"></a>

<h3>Less memory. More magic.</h3>

<p>Your Mac's notch, awake when you need it and silent when you don't.<br>
Native from end to end: Rust, AppKit and Core Animation. No web view, no account, no telemetry.</p>

<p>
<img alt="macOS 14 or newer" src="https://img.shields.io/badge/macOS-14%2B-0b0b12?style=flat-square&logo=apple&logoColor=white">
<img alt="Apple silicon and Intel" src="https://img.shields.io/badge/Universal-Apple%20silicon%20%2B%20Intel-0b0b12?style=flat-square">
<img alt="Written in Rust" src="https://img.shields.io/badge/Rust-2024-0b0b12?style=flat-square&logo=rust&logoColor=white">
<img alt="Development preview" src="https://img.shields.io/badge/Status-0.4%20preview-c6b2ff?style=flat-square">
</p>

<p><a href="https://github.com/20ch/Nox/releases/latest/download/Nox.dmg"><b>Download Nox.dmg</b></a> · <a href="https://20ch.github.io/Nox/"><b>Visit the website</b></a></p>

<p><a href="#install">Install</a> · <a href="#beside-the-camera">Notch</a> · <a href="#six-cards-one-notch">Cards</a> · <a href="#light-by-design">Footprint</a> · <a href="#privacy">Privacy</a> · <a href="#build-it-yourself">Build</a> · <a href="#status">Status</a></p>

<img src="docs/assets/nox.gif" alt="Nox launches, opens under the pointer, starts a focus session and closes with the countdown still visible" width="700">

<sub>Recorded on macOS 15. Launch, hover, one click, and the countdown stays in the notch.</sub>

</div>

## A guide on first launch

The night pours out of the notch, asks four short questions and goes back. The notch plays an example of each answer, and nothing changes before the last click.

<table>
<tr>
<td width="50%"><img src="docs/assets/guide/welcome.jpg" alt="Welcome page with the Nox orb over a night sky"></td>
<td width="50%"><img src="docs/assets/guide/listen.jpg" alt="Question about music, with a music card open in the notch"></td>
</tr>
<tr>
<td><img src="docs/assets/guide/alerts.jpg" alt="Question about alerts, with AirPods levels in the notch"></td>
<td><img src="docs/assets/guide/ready.jpg" alt="Last page with the icons of the chosen features"></td>
</tr>
</table>

<sub>Photographed on macOS 15, with invented content in the notch.</sub>

## Beside the camera

Short news stays level with the menu bar, on each side of the camera, then folds away.

<table>
<tr>
<td width="50%"><img src="docs/assets/wings/lock.png" alt="Closed padlock beside the camera"><br><b>Lock</b><br>The shackle drops shut. Every private activity hides behind it.</td>
<td width="50%"><img src="docs/assets/wings/unlock.png" alt="Open padlock beside the camera"><br><b>Unlock</b><br>The shackle springs open, then your activity comes back.</td>
</tr>
<tr>
<td><img src="docs/assets/wings/volume.png" alt="Volume bar below the camera"><br><b>Volume</b><br>One thick bar with its number, while you change it.</td>
<td><img src="docs/assets/wings/charging.png" alt="Charging state beside the camera"><br><b>Power</b><br>Charging, charged or on battery.</td>
</tr>
<tr>
<td><img src="docs/assets/wings/focus.png" alt="Focus countdown beside the camera"><br><b>Running clock</b><br>A focus session or the stopwatch, always in sight.</td>
<td><img src="docs/assets/wings/music-timer.png" alt="Album cover and countdown share the notch"><br><b>Two at once</b><br>Music on one side, your countdown on the other.</td>
</tr>
<tr>
<td><img src="docs/assets/wings/airpods.png" alt="AirPods Pro card with left, right and case levels"><br><b>AirPods</b><br>Your model, with left, right and case levels.</td>
<td><img src="docs/assets/wings/low-battery.png" alt="Low battery card"><br><b>Low battery</b><br>A larger card, because this one matters.</td>
</tr>
</table>

**Three at once.** Music and one clock share the notch. When more is running, up to two small bubbles hold the rest: time on the left, music and progress on the right.

<table>
<tr>
<td width="50%"><img src="docs/assets/wings/bubbles-out.png" alt="Two bubbles still linked to the notch by a thin neck"><br><b>They grow out of the notch</b><br>The neck thins and breaks. They go back the same way.</td>
<td width="50%"><img src="docs/assets/wings/bubbles.png" alt="Focus countdown in the notch, stopwatch bubble on the left, music bubble on the right"><br><b>One sign each</b><br>An album cover, or a ring whose colour tells which clock it is. Click to open its card.</td>
</tr>
</table>

They take a little room in the menu bar and can cover a menu title. Turn them off in **Settings → Appearance → Side bubbles**.

**Claude Code, Codex and Antigravity.** While one of them works, its icon stays on the left of the camera with **Working** on the right, or the first words of your prompt if you turn on **Show the prompt**. When the task ends, the notch opens for four seconds and says so. Claude Code and Antigravity also report a task that fails. With several at work, the most recent task shows. A Claude Code or Codex task started from [T3 Code](https://github.com/pingdotgg/t3code) shows as **T3 Code**, with the icon of that app, so you know where to go back. A Claude Code task from [OpenBot](https://github.com/openbot-hub/openbot) shows as **OpenBot** in the same way, once you [turn its hooks on there](#see-tasks-from-openbot). Off by default, see how to connect [Claude Code](#connect-claude-code), [Codex](#connect-codex) or [Antigravity](#connect-antigravity).

## Six cards, one notch

Hover to open. Swipe, click a page marker or click the title to move between cards.

<table>
<tr>
<td width="50%"><img src="docs/assets/cards/today.png" alt="Today card"><br><b>Today</b><br>Time, date, Mac and AirPods batteries, one-click starts.</td>
<td width="50%"><img src="docs/assets/cards/focus.png" alt="Focus card"><br><b>Focus</b><br>A 25-minute session you can pause, reset or extend.</td>
</tr>
<tr>
<td><img src="docs/assets/cards/stopwatch.png" alt="Stopwatch card"><br><b>Stopwatch</b><br>Keeps counting while the Mac sleeps.</td>
<td><img src="docs/assets/cards/music.png" alt="Music card"><br><b>Music</b><br>Apple Music or Spotify, with scrubbing, shuffle and repeat.</td>
</tr>
<tr>
<td><img src="docs/assets/cards/system.png" alt="System card"><br><b>System</b><br>CPU, memory, network and battery, sampled only while visible.</td>
<td><img src="docs/assets/cards/calendar.png" alt="Calendar card"><br><b>Agenda</b><br>Your next event, a countdown and the meeting link.</td>
</tr>
</table>

<sub>Rendered by the app's own macOS drawing code, with sample data.</sub>

## Music, all the way

The open notch lets your desktop through, with the clear glass of macOS 26 or a blur on earlier versions. Click the cover for the full screen player.

<table>
<tr>
<td width="50%"><img src="docs/assets/music/card.jpg" alt="Transparent music card over the desktop"><br><b>Clear card</b><br>Black at the camera, glass below. The cover turns over with each track.</td>
<td width="50%"><img src="docs/assets/music/player.jpg" alt="Full screen player with a large cover"><br><b>Full screen player</b><br>Colours from the cover, scrubbing, volume, shuffle and repeat.</td>
</tr>
<tr>
<td><img src="docs/assets/music/lyrics.jpg" alt="Lyrics beside the cover"><br><b>Lyrics</b><br>They follow the song. The ones saved in Apple Music, then LRCLIB if you agree.</td>
<td><img src="docs/assets/music/locked.jpg" alt="Small player above the lock screen"><br><b>Lock screen player</b><br>Off by default. Turn it on in System Alerts.</td>
</tr>
</table>

<sub>Photographed on macOS 26, with invented tracks, covers and lyrics. The lock was simulated.</sub>

## Windows that match

<table>
<tr>
<td width="50%"><img src="docs/assets/windows/settings.png" alt="Settings window"><br><b>Settings</b></td>
<td width="50%"><img src="docs/assets/windows/shelf.png" alt="File Shelf window"><br><b>File Shelf</b></td>
</tr>
<tr>
<td><img src="docs/assets/windows/calendar.png" alt="Calendar window"><br><b>Calendar</b></td>
<td><img src="docs/assets/windows/clipboard.png" alt="Clipboard window"><br><b>Clipboard</b></td>
</tr>
</table>

<sub>Photographed on macOS 15 with sample content. Each window is built when you open it.</sub>

### Good to know

| | |
|---|---|
| **File Shelf** | Drop files on the notch, then preview, share or drag them back out. Originals stay in place. |
| **Clipboard** | Off by default. Saves an entry only when you press Capture. |
| **System alerts** | Padlock, volume, charging, low battery and Bluetooth audio, each with its own switch. The macOS indicators stay in place. |
| **Any display** | Follows the real notch, or draws a virtual one on screens without it. |
| **Claude Code, Codex, Antigravity** | Shows when a task runs or ends, each with its own switch. Opt-in. |
| **Local progress** | Cooperating apps can show a download, build or transfer. Opt-in. |
| **Setup guide** | Four short questions on first launch, with a live example in the notch. Every window and layer is freed when it closes. |
| **Calm motion** | Animations reverse mid-flight and respect Reduce Motion. |

## Install

Nox needs **macOS 14 or newer**. One app covers Apple silicon and Intel.

1. [Download `Nox.dmg`](https://github.com/20ch/Nox/releases/latest/download/Nox.dmg), open it and drag **Nox** to **Applications**.
2. Open Nox. macOS blocks this first launch because the preview is not notarized by Apple.
3. Go to **System Settings → Privacy & Security**, scroll down and choose **Open Anyway**.
4. The setup guide opens once. Pick what Nox should follow, or choose **Set up later**.
5. Move the pointer to the top center of the screen.

You only do this once per version. Leave Gatekeeper on, and only open a copy from the [releases page](https://github.com/20ch/Nox/releases).

Nox has no Dock icon. Look for **Nox** in the menu bar to open Settings or quit.

> [!NOTE]
> Nothing changes before the last click of the guide, and macOS asks for calendar or player access only after it. Nox then remembers the player you chose and follows it each time both are open. **Disconnect player** in the menu makes it forget. **Setup guide…** in the same menu opens the guide again.

### Connect Claude Code

1. Update Claude Code to **2.1.335 or later**. `claude --version` shows yours.
2. Open **Settings → Assistants**, choose **Connect**, read which file changes, then click again to confirm.

Nox adds one [hook](https://code.claude.com/docs/en/hooks) to five events of `~/.claude/settings.json` and leaves the rest of the file as it is. **Disconnect** removes only these hooks.

Before each change, Nox keeps one copy of the file as it was, in `~/Library/Application Support/Nox/claude-settings-backup.json`. After **Disconnect**, that copy is the version that still had the hooks. It can hold the same secrets as your settings: only your account can read it, and it stays there until you delete it. If Nox cannot keep a copy, or cannot change the file safely, it writes nothing. **Copy lines** then gives you the hooks to add yourself, and **Listen** turns Nox on without touching the file.

> [!WARNING]
> With these hooks, **a Claude Code older than 2.1.101 ignores the whole settings file, your permission rules included**. From 2.1.101 to 2.1.334, it can show a warning when a terminal session starts. Update first, or disconnect to put everything back.

What each event does and the known limits are in [features and limits](docs/06-etat.md#suivre-claude-code).

### Connect Codex

1. Update Codex to **0.150 or later**. `codex --version` shows yours.
2. Open **Settings → Assistants**, choose **Connect** beside Codex, read which file changes, then click again to confirm.
3. **Review and approve the hooks in Codex**: `/hooks` in the terminal, or **Settings → Hooks** in the app. Nox shows nothing before that. It cannot approve them for you, and cannot tell whether you did.

Nox adds one [hook](https://learn.chatgpt.com/docs/hooks.md) to four events of `~/.codex/hooks.json`, after your own, and leaves the rest of the file as it is. It never opens `config.toml`. The copy of the file, **Disconnect**, **Copy lines** and **Listen** work as for Claude Code, with a copy of its own: `codex-hooks-backup.json`.

If you move Nox, choose **Connect** again. Codex can then ask for your approval again.

What each event does and the known limits are in [features and limits](docs/06-etat.md#suivre-codex).

### Connect Antigravity

1. Update Antigravity. For its CLI, **1.5.22 or later** is best. The desktop app needs **2.28.0 or later** to pass on your prompt.
2. Open **Settings → Assistants**, choose **Connect** beside Antigravity, read which file changes, then click again to confirm.

Nox adds one entry named `nox`, with one [hook](https://antigravity.google/docs/hooks) for `PreInvocation` and one for `Stop`, to `~/.gemini/config/hooks.json`. The desktop app, the CLI and the editors share this file and show under the same name. If the file already has a `nox` entry from someone else, Nox leaves it alone and says so.

Antigravity runs the first hook before every call to the model. It answers an empty `{}`, tells Nox and ends. It is built to take less than 150 ms, even when Nox is closed or does not answer. It never adds to your prompt or decides anything.

The copy of the file, **Disconnect**, **Copy lines** and **Listen** work as for Claude Code, with a copy of its own: `antigravity-hooks-backup.json`. If you move Nox, choose **Connect** again.

> [!NOTE]
> This connection follows the public documentation. It has not run with a real Antigravity yet.

What each event does and the known limits are in [features and limits](docs/06-etat.md#suivre-antigravity).

### See tasks from OpenBot

1. [Connect Claude Code](#connect-claude-code) in Nox.
2. In OpenBot, open **Settings → Providers → Claude** and turn on **Use my Claude Code setup**. OpenBot keeps it off by default, and Nox never changes it.

> [!IMPORTANT]
> That switch does more than run the hook of Nox. OpenBot then loads the rest of your Claude Code files too: instructions, skills, agents, plugins and all your other hooks. Each request gets heavier.

Only the Claude agents of an OpenBot that runs on this Mac can show. With an API key, they show as **Claude Code**. **Show the prompt** follows the switch of Claude Code, and the words can come from a routine or another agent as well as from you.

The known limits are in [features and limits](docs/06-etat.md#openbot).

## Light by design

Nothing runs just to look alive. Core Animation handles the motion, cards refresh only while visible, and the app sleeps between events.

| At rest | Goal | First reading |
|---|---:|---:|
| Memory footprint | ≤ 15 MB | **about 12 MB** |
| CPU, once settled | < 0.1 % of a core | **about 0 %** |
| Wakeups, once settled | < 1 per second | **about 0** |
| App on disk | | **2.5 MB** |

<sub>Short samples on a GitHub-hosted virtual Mac running macOS 15.8, main process only, with no player or calendar connected. Launch activity settled within about 15 seconds. This is an early indication, not a benchmark. The <a href="docs/03-validation.md">full protocol</a> still has to run on a physical Mac.</sub>

## Privacy

- No account, analytics or advertising. Nox makes no network request until you turn on **Lyrics and Spotify covers**.
- With that switch on, the title, artist and length of the current track go to [LRCLIB](https://lrclib.net) while lyrics are on screen, and Spotify covers load from Spotify. Nothing else leaves your Mac.
- The clipboard is never read in the background.
- The calendar is only read, never edited.
- Claude Code, Codex and Antigravity are only followed after you connect them, and all of it stays on this Mac. They hand your prompt to the hook, which drops it at once unless **Show the prompt** is on for that assistant. Nox then keeps its first words in memory until the task ends, the Mac locks or Nox quits, and never writes them to disk. Answers are never kept or shown.
- To tell a task started from T3 Code or OpenBot, the hook of Claude Code and the one of Codex each read one environment variable and look for the exact values these apps leave there: two for Claude Code, one for Codex. What they read is never sent, shown or kept. Only a fixed word written in Nox says which app it was.
- File Shelf stores references and never moves or deletes your files.
- While the Mac is locked, the notch shows a padlock and nothing else. A small music player can join it, only if you ask for it in Settings.

## Build it yourself

You need macOS 14 or newer, the Apple command line tools and current stable Rust.

```sh
cargo test --locked --all-features
scripts/build-mac.sh
```

The script prints a new folder in `dist` holding the app, a ZIP and a DMG. For one app that runs on both processor families:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
NOX_UNIVERSAL=1 scripts/build-mac.sh
```

<details>
<summary><b>Try the design without a Mac</b></summary>

```sh
cargo run --locked --example preview > Nox.html
```

Open `Nox.html` in a browser. It uses the same card drawing instructions, sample data and approximate motion.

</details>

<details>
<summary><b>Checks and diagnostics</b></summary>

```sh
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
python3 -m unittest discover -s benchmarks/tests
```

On a Mac, these exercise the native renderer and the real panel. The first needs `nox-gallery` not to exist yet.

```sh
cargo run --locked --features gallery -- --render-gallery
cargo run --locked --features gallery -- --smoke
```

The [macOS workflow](.github/workflows/mac.yml) runs by hand or on a `build-*` tag, never on an ordinary push. It tests, builds, measures and films the app, then saves the result to the `builds` branch. A `v*` tag [publishes that build](.github/workflows/release.yml) as a release, with the notes in `docs/releases`.

</details>

## Status

Nox 0.4 is a development preview.

| Seen working on macOS 15 | Still to check on a physical Mac |
|---|---|
| Launch and welcome animation | A real camera notch and several displays |
| Hover to open, leave to close | 120 Hz smoothness and trackpad swipes |
| Starting a focus session with a click | Apple Music, Spotify and calendar access |
| Padlock animation, with simulated lock events | The padlock above the real lock screen |
| AirPods card, with sample levels | Levels from real AirPods |
| Compact countdown in the notch | File Shelf drops and a real clipboard |
| Side bubbles, their movement and a click on each one | Clicks around the bubbles, VoiceOver |
| | Claude Code, Codex and Antigravity: connection, real tasks, icon of each app |
| | Codex: approval of the hooks |
| | T3 Code: a task started from it, its name and its icon |
| | OpenBot: a task started from it, its name and its icon |
| | Antigravity: whether it accepts the hooks and their `{}` |
| Virtual notch, menu bar item and every window | Intel Macs, sleep and long sessions |
| Clear card, full screen player and lyrics, with sample tracks | Player controls, covers and lyrics with real tracks |

Nox is not notarized and does not update itself. Details are in [features and limits](docs/06-etat.md).

## License

Nox is available under the [MIT license](LICENSE).

Nox is not affiliated with T3 Tools or OpenBot. T3 Code and OpenBot are named only to say where a task was started, and their icons are read from the apps installed on your Mac.

## Project notes

[Contributing](CONTRIBUTING.md) · [Product brief](docs/brief.txt) · [Technical decision](docs/01-decision.md) · [Architecture](docs/02-architecture.md) · [Measurement plan](docs/03-validation.md) · [Report guide](benchmarks/ANALYZE.md) · [Decision log](docs/04-suivi.md) · [Mac checklist](docs/05-mac.md) · [Distribution](docs/07-distribution.md)

<div align="center">
<br>
<img src="docs/assets/logo.png" alt="Nox logo" width="88">
<br>
<sub><b>Nox</b> · Less memory. More magic.</sub>
</div>
