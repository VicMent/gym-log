# Gym log

A training and food log for Windows and Android, with its own sync server. Written in Rust.

![Progress, with example numbers](docs/progress.png)

Type or paste a note the way you would write it anyway, such as `Bench 80 x 7`. The app turns it into sets, counts them per muscle and plans your next session.

## What it does

- **Reads free-form notes** and asks only what it can't know, such as which muscles a new exercise trains.
- **Plans the next session** from your split, your priorities and what you already did this week.
- **Keeps a calorie budget** from your weight, steps and training. Log food by text or with a photo.
- **Shows progress**: strength, weight, steps and training days.
- **Works offline.** Every device keeps all data itself, and syncs when the server is in reach.

<img src="docs/food.png" alt="The food tab, with example numbers" width="600">

## How it is built

| Folder | What |
|---|---|
| `core` | All logic without a screen: notes, planning, energy, storage and sync. Also the server |
| `app` | The app for Windows and Android, drawn with [Rune](https://github.com/anomalyco/rune) |
| `server` | The systemd service, and a script that deploys it over SSH |
| `assets` | The script that draws the pixel art |

Some choices worth knowing:

- **Sync merges, it doesn't overwrite.** Two devices that changed different things while offline end up with the same data.
- **Nothing counts as saved until it is on disk.** Data is written to a temporary file, flushed and renamed. A damaged file is reported, never overwritten. The server keeps 30 daily backups.
- **Devices pair with a 6-digit code** that works once and changes after five wrong tries.
- **AI output is checked.** The server can ask Claude Code to read photos and write summaries. Only valid answers within set limits are used, and the app works without it.

## Run it

Needs [Rust](https://rustup.rs/). On Windows:

```
cargo run --release -p gym-app
```

To sync, run the server, and pair each device in Settings with the code from the server's log:

```
cargo run --release -p gym-core --bin gym-server -- ./data 100.1.2.3
```

The address is the one the server listens on. Use one inside a VPN such as Tailscale, because the sync itself is not encrypted. `server/deploy.sh` installs it on a Linux server, and `build-phone.sh` builds the Android app.

## Tests

```
cargo test
```

They cover the note reader, the planner, the energy formulas, storage, sync between two devices, and the screens. They also run on every push.

## Credits

The figure in the app is fan art of Clawd, the mascot of Claude Code by Anthropic. This project is not affiliated with Anthropic. The Barlow font is used under the [Open Font License](app/assets/OFL.txt).
