# Babbage tasks

Spec: [SPEC.md](SPEC.md) · Levels: [LEVELS.md](LEVELS.md)

## Status

- Next: BAB-033
- Last done: BAB-032
- Last reviewed: everything through `422cf9e`

M1, M3, and M4 are done, and M2 only lacks its playtest. The user decided on 2026-12-23 that chapter 2 goes ahead without waiting for it, so what the playtest shows may still change chapters 1 and 2. M5 is the last milestone before the first version is out.

## M2: Chapter 1 playable from start to finish

- [ ] BAB-012: Watch someone new play chapter 1
  - Needs a person who knows algebra but not machine learning. Do it whenever the user finds one; no other task waits for it.
  - Note: "Next level" after 1.4 goes straight to 1.5, so the skip challenge can only be found on the map. See whether anyone finds it.
  - Done when: where they got stuck, which hints they used, and what they could explain afterward are recorded, and the resulting changes are added as tasks.

## M5: First release

Goal: other people can download and play it. Spec: Acceptance for the first version. macOS is left for later, for the reasons in SPEC.md.

- [ ] BAB-033: Make a Linux download that runs without Nix
  - Spec: Acceptance (Linux, 3.10), Versions
  - Files: `flake.nix`, `game/export_presets.cfg`, `game/babbage.gdextension`, `.github/workflows/`, `AGENTS.md`
  - Note: nixpkgs has the matching templates as `godot_4_7-export-templates-bin`. Godot can't export the `res://../target` paths used in development, so the library has to be copied inside `game/`. Level files need `*.toml` in the export filter, and `game/checks` should stay out. The names are already built into the library. A library built with Nix looks for glibc in `/nix/store` and needs version 2.34 or newer. Find out whether an exported game accepts `--script`; if not, it needs another way to be checked. `nix run .#shots` ends with an error for a group that saves no pictures, such as `typing`; fix that while in `flake.nix`.
  - Done when: one command makes a compressed folder; unpacked on a system without Nix, such as an Ubuntu 22.04 container with a virtual display, the game opens, lists all 29 levels and 4 challenges, passes a level, and still has it after a restart; a download with a missing library or level file fails the check; 3.10 trains below its limit in under a minute on the i5-9400 with this build; GitHub makes the same download.

- [ ] BAB-034: Make a Windows download
  - Spec: Acceptance (Windows, saving), Save file, Files of dials · Depends on: BAB-033
  - Files: `flake.nix`, `game/export_presets.cfg`, `.github/workflows/`, `crates/core/src/save_file.rs`, `docs/SPEC.md`, `README.md`
  - Note: nothing has run on Windows yet. nixpkgs has a MinGW compiler for building it here, and Wine 11 for a first try, but only GitHub's Windows machines show that it really works. Saving is the likeliest thing to differ: it replaces a file that may be open elsewhere, holds a lock, and moves damaged files aside.
  - Done when: the Rust tests pass on GitHub's Windows machine; the download opens there, passes a level, and keeps it after a restart; a second copy of the game doesn't save over the first; a damaged save is kept aside; the game needs no other installed files; SPEC.md and README.md name the save folder on Windows.

- [ ] BAB-035: Check that the whole game can be solved in order
  - Spec: Acceptance (every level can be solved), Progress and unlocking
  - Files: `crates/core/src/campaign.rs`, `crates/core/fixtures/`
  - Note: no check covers this today. `check.gd` adds parts to the toolbox by changing the level files, and the only test that opens every real file doesn't solve any. Training 3.10 takes about 650 rounds, or 10 s. The finished save is also useful for looking at late levels and endings, so leave a way to write it.
  - Done when: a test starts with an empty save and the real level files, and solves 1.1 to 3.12 in order using only the parts each level offers; a second pass takes all 4 skip challenges instead of the levels they replace and still reaches the end; taking a needed part away from a level file makes the test name that level.

- [ ] BAB-036: Give the board its room back from the toolbox
  - Spec: Playing a level, Smallest window, Opening size · Files: `game/board/`, `game/checks/`
  - Note: in 3.10 about 30 part buttons fill six rows. At 1280 × 720 they take 262 pixels, and the board shrinks to its minimum of 240. Parts the level supplies already come first. Do this before BAB-037, because it changes how much room is missing.
  - Done when: with every part unlocked, the toolbox takes no more than two rows at 1280 × 720 and 1040 × 600; every part can still be found and added with the mouse, with the keyboard alone, and by a screen reader; parts the level supplies are in view without searching; chapter 1 looks as simple as before.

- [ ] BAB-037: Let a machine be bigger than the window
  - Spec: Smallest window, Opening size, Save file, Training · Depends on: BAB-036
  - Files: `game/board/`, `game/level/`, `game/checks/`, `docs/SPEC.md`
  - Note: today a part is pushed back inside the visible board, so parts pile up. This happens to the four parts of 2.6 at 1280 × 720, the three parts of 2.10 and the four of the surprise challenge below or at 1366 × 768, the five parts of 3.10 in every window up to 1366 × 768, and at 1040 × 600 also in 3.8 and 3.9. In 3.10 they can then only be wired by keyboard. A board that scrolls sideways keeps text readable, which zooming out wouldn't. New parts land in the middle, then right, then left, so wires cross even on a big screen; placing them from input to output would help.
  - Done when: at 1040 × 600, 1280 × 720, and 1366 × 768 the machines of 2.6, 2.10, 3.8 to 3.10, and the surprise challenge can be built with the mouse alone, with no part over another or under an end of the board; moving the focus or dragging a wire to the edge brings hidden parts into view; Train and the result can be reached; boards from older saves keep their arrangement; looking around still works while the board is locked for training.

- [ ] BAB-038: Add sound
  - Spec: Engine, Playing a level, Story · Files: a new folder in `game/`, `game/map/`, `game/checks/`
  - Note: there is no sound yet. Effects made by code need no licence and fit the drawn look. Assume short effects and Babbage's voice in the chapter 3 ending, without music, unless the user wants it. How it feels is the user's call, so let them play it before this closes. The volume shouldn't be in `progress.toml`, because resetting all progress would reset it too.
  - Done when: connecting, a refused wire, passing, failing, and Babbage's names each have their own sound; turning a dial or training for a minute doesn't become tiresome; the volume can be changed and muted with mouse or keyboard and is kept after a restart; nothing is told by sound alone; the game runs without a sound device; the user has heard it and agrees.

- [ ] BAB-039: Finish the look
  - Spec: Playing a level · Depends on: BAB-035, BAB-036, BAB-037, BAB-038
  - Files: `game/project.godot`, `game/export_presets.cfg`, `game/map/`, `game/look/`
  - Note: the game still has Godot's own icon. Babbage's face from the endings could be the new one. The map is a plain list of 33 cards. Use the finished save from BAB-035 to take a picture of every real level, because the current pictures use changed ones. The look is the user's call: show them the pictures and ask what seems unfinished before changing the map.
  - Done when: the window, the taskbar, and the Windows file show the game's own icon; in pictures of the map, all 33 levels, and the three endings at 1040 × 600, 1280 × 720, and 1920 × 1080 no text is cut off or overlaps; everything on the user's list is fixed or recorded as left out.

- [ ] BAB-040: Decide what to do when Babbage makes up a rude word
  - Blocked: the user decides whether to filter. Recommended: skip words from a short list and roll again, because the ending is the moment players will share.
  - Spec: Story, Ending of chapter 3, Babbage's voice, Temperature · Files: `crates/core/src/speaking.rs`, `docs/SPEC.md`
  - Note: the names are random, and one of the 12 in the picture `words-solved` is “ass”. Skipping keeps every word the model's own, so nothing comes from a script. Real names that only contain such a word have to stay.
  - Done when: the choice is in SPEC.md; if names are filtered, a test makes 2,000 at each of several temperatures and none on the list is shown, the ending still says five different names with one new, and the counts of new and known names stay right.

- [ ] BAB-041: Settle the name, the price, and the licences
  - Blocked: the user decides whether the game is called Babbage, whether it stays free, and which licence the code gets.
  - Spec: Open questions · Files: `LICENSE`, `README.md`, `game/project.godot`, `docs/SPEC.md`
  - Note: settle the name before release, because the save folder is named after it. The repository is public but has no licence, so nobody else may legally reuse the code. Whatever the user chooses, downloads need the licence of Godot (MIT), including the parts it is made of, and those of the Rust libraries. godot-rust is under MPL-2.0, which also asks for a pointer to its source code.
  - Done when: the choices are in SPEC.md and no longer open questions; the repository has the chosen licence; both downloads hold every notice they need, and the check fails if one is missing.

- [ ] BAB-042: Watch newcomers play the whole game
  - Blocked: needs BAB-033 to BAB-037 and at least two people who know algebra but not machine learning. One of them should use Windows.
  - Spec: Acceptance (1.1 to 3.12 using only what the game teaches), Open questions (difficulty)
  - Note: BAB-012 can still happen earlier with chapter 1 alone. Turing Complete lost players around 70% of the way, so look closely at 3.6 to 3.10.
  - Done when: for each level, where they got stuck, which hints they used, and how long it took are recorded, along with what they could explain afterward and wrong answers whose message didn't help; the resulting changes are added as tasks.

- [ ] BAB-043: Review what the release tasks share
  - Range: `422cf9e`..HEAD · Depends on: BAB-033 to BAB-041, and the changes that come out of BAB-042
  - Check that a save from before M5 opens with nothing cleared or moved on both systems, that the downloads hold the same code and levels as the ones checked, that the new board can't be changed while a machine trains, and that settings and progress can't damage each other.

- [ ] BAB-044: Publish the first version
  - Blocked: the user says when, and whether it also goes somewhere besides GitHub, such as itch.io.
  - Spec: Acceptance for the first version · Depends on: BAB-042, BAB-043
  - Files: `.github/workflows/`, `README.md`
  - Note: without a paid certificate, Windows warns before it opens a downloaded game, so the README has to say what players will see.
  - Done when: every acceptance point in SPEC.md has a named check or a recorded result; a version tag makes both downloads and puts them on a release page with their checksums; the published files, fetched like a player would, open and pass a level on Linux and Windows; the README starts with how to download and play.
