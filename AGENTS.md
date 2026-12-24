# Babbage

A desktop puzzle game where the player builds a language model piece by piece. Read [docs/SPEC.md](docs/SPEC.md) for intended behavior, [docs/LEVELS.md](docs/LEVELS.md) for the curriculum, and [docs/TASKS.md](docs/TASKS.md) for what to do next.

## Commands

Run these from the repository root. Nix supplies every tool.

- `nix run .#play` builds the Rust library and opens the game. It saves to the user's own progress, so when you open the game yourself, set `XDG_DATA_HOME` to a temporary folder. `check` and `shots` already use temporary saves.
- `nix run .#check` checks formatting, lints, and Rust tests, then runs `game/checks/check.gd` without a window. It fails if Godot can't load the Rust library. The scenarios run in parallel groups, listed in `game/checks/groups.json`; add each new `check_` function to one, after any scenario it continues from.
- `nix run .#shots` plays the same scenarios on a virtual display and saves pictures to `target/shots`. Name groups to run only those, as in `nix run .#shots -- learning`. For a visual change, add `await picture("name")` to the scenario that shows it.
- `nix run .#tour` solves the whole game, then saves pictures of the level list, every level, and the endings in three window sizes to `target/tour`. It fails if text is cut off or overlaps, or if parts cover each other. It can't measure text that a plot or wire draws itself, so look at the pictures for that.
- `nix run .#download` makes `target/downloads/babbage-linux-x86_64.tar.gz`, the game for Linux without Nix. It leaves out `game/checks`, and only sees files that Git tracks. The release libraries in `babbage.gdextension` are in `game/bin`, which exists only while Nix makes a download.
- `nix run .#check-download` plays that file in an Ubuntu 22.04 container, so it needs Docker. Name another file to check that one instead. Godot's release templates ignore `--script`, so `play_download.sh` writes an `override.cfg` beside the unpacked game that loads `start_check.gd`.
- `nix run .#download-windows` makes `target/downloads/babbage-windows-x86_64.zip` in the same way as the Linux one, also on Linux. Only GitHub plays it, on a Windows machine, and it keeps the pictures as `pictures-from-windows`. On Windows, `bash game/checks/download/play_download.sh` with the file does the same.
- `nix develop -c cargo run -p babbage-core --bin finish_game -- target/finished` solves every level in order and writes the save to `target/finished`. Add `challenges` to take the skip challenges instead of the levels they replace. Open the save with `XDG_DATA_HOME="$PWD/target/finished" nix run .#play`. The solutions are in `finish_game.rs`, and its tests play both ways through, so add one there for each new level.
- `nix develop` opens a shell with the same pinned tools, for anything else.

GitHub runs the same check on every push to `main`, makes and plays both downloads, runs the Rust tests on Windows, and refuses to let `main` be force-pushed or deleted.

## Layout

- `crates/core`: the game's logic, with no Godot dependency.
- `crates/bridge`: the thin godot-rust layer that exposes `core` to Godot.
- `game`: the Godot project.
- `game/map`: the level list the game opens on, with Babbage beside the title.
- `game/ending`: the scene that closes a chapter.
- `game/sound`: the sound effects, which code makes when the game starts, and the volume.
- `game/levels`: one TOML file per level or skip challenge. Godot reads the text and `core` parses and checks it.
- `licences/collect.sh`: gathers the licence notices that go into both downloads. If you add something to a download that isn't a Rust library, such as a font or a sound, add its notice there and to the list in `play_download.sh`.

`play` and `check` write `game/.godot/extension_list.cfg` before importing. Without it, Godot 4.7.2 crashes on the first headless import because it finds the extension partway through.

## Rules

- Keep Godot out of the core Rust library. Wiring, tests, and training must be checkable without opening the game, and godot-rust can still introduce breaking changes.
- Don't build on the code in `docs/prototypes/`. It was written to be thrown away, and level 2.4 in the game has replaced it as the reference for feel.
- Before adding or reordering a level, check that it only needs parts and ideas from earlier levels. Players start with algebra and basic programming, and nothing else.
- Check every backward part against small nudges of its inputs. A wrong gradient can still appear to train, and here it would also teach something false.
- Follow the terms in the spec. Say "blame" in level text before 2.6, and "gradient" may appear from 2.6 onward. A test checks this in every level file.
