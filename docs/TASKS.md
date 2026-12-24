# Babbage tasks

Spec: [SPEC.md](SPEC.md) · Levels: [LEVELS.md](LEVELS.md)

## Status

- Next: BAB-047
- Last done: BAB-046
- Last reviewed: everything through `422cf9e`

M1, M3, and M4 are done, and M2 only lacks its playtest. The user decided on 2026-12-23 that chapter 2 goes ahead without waiting for it, so what the playtest shows may still change chapters 1 and 2. M5 is the last milestone before the first version is out.

## M2: Chapter 1 playable from start to finish

- [ ] BAB-012: Watch someone new play chapter 1
  - Needs a person who knows algebra but not machine learning. Do it whenever the user finds one; no other task waits for it.
  - Note: "Next level" after 1.4 goes straight to 1.5, so the skip challenge can only be found on the map. See whether anyone finds it.
  - Done when: where they got stuck, which hints they used, and what they could explain afterward are recorded, and the resulting changes are added as tasks.

## M5: First release

Goal: other people can download and play it. Spec: Acceptance for the first version. macOS is left for later, for the reasons in SPEC.md.

- [ ] BAB-047: Keep a screen reader from using what is locked
  - Spec: Screen readers, Locked while training · Files: `game/look/screen_reader.gd`, `game/look/input_lock.gd`, `game/map/level_card.gd`, `game/board/toolbox.gd`, `game/board/built_view.gd`, `game/look/remove_button.gd`
  - Note: found during BAB-046, and older than it. Godot passes on a screen reader's press even if the button is disabled or its input is locked. With nothing solved, pressing the locked card of 3.12 opened the level, and while training was paused, a toolbox button added a part. Dots and dials are already guarded by `ScreenReader.offer`. The other buttons, text fields, lists, and sliders weren't tried. Two smaller things were found with it: after the board scrolls sideways, pointing at the level text can read out the part that is now under it, and in 2.8 the error of a round is read as “100” instead of “Error 100”, because a label's text is read in place of its name. The scripts that read the list are in `target/reader`, which Git ignores, and `target/reader/go deeds locked` shows both presses.
  - Done when: pressing, typing, or choosing through a screen reader changes nothing on a locked card, on the board and its toolbox while a machine trains or is paused, or in the training settings then; the same things still work when unlocked.

- [ ] BAB-040: Decide what to do when Babbage makes up a rude word
  - Blocked: the user decides whether to filter. Recommended: skip words from a short list and roll again, because the ending is the moment players will share.
  - Spec: Story, Ending of chapter 3, Babbage's voice, Temperature · Files: `crates/core/src/speaking.rs`, `docs/SPEC.md`
  - Note: the names are random, and one of the 12 in the picture `words-solved` is “ass”. Skipping keeps every word the model's own, so nothing comes from a script. Real names that only contain such a word have to stay.
  - Done when: the choice is in SPEC.md; if names are filtered, a test makes 2,000 at each of several temperatures and none on the list is shown, the ending still says five different names with one new, and the counts of new and known names stay right.

- [ ] BAB-041: Settle the name, the price, and the licences
  - Blocked: the user decides whether the game is called Babbage, whether it stays free, and which licence the code gets.
  - Spec: Open questions · Files: `LICENSE`, `README.md`, `game/project.godot`, `docs/SPEC.md`
  - Note: settle the name before release, because the save folder is named after it. The repository is public but has no licence, so nobody else may legally reuse the code. Whatever the user chooses, downloads need the licence of Godot (MIT), including the parts it is made of, and those of the Rust libraries. godot-rust is under MPL-2.0, which also asks for a pointer to its source code. The Windows library also contains parts of MinGW-w64 and GCC.
  - Done when: the choices are in SPEC.md and no longer open questions; the repository has the chosen licence; both downloads hold every notice they need, and the check fails if one is missing.

- [ ] BAB-042: Watch newcomers play the whole game
  - Blocked: needs at least two people who know algebra but not machine learning. One of them should use Windows.
  - Spec: Acceptance (1.1 to 3.12 using only what the game teaches), Open questions (difficulty)
  - Note: BAB-012 can still happen earlier with chapter 1 alone. Turing Complete lost players around 70% of the way, so look closely at 3.6 to 3.10.
  - Done when: for each level, where they got stuck, which hints they used, and how long it took are recorded, along with what they could explain afterward and wrong answers whose message didn't help; the resulting changes are added as tasks.

- [ ] BAB-043: Review what the release tasks share
  - Range: `422cf9e`..HEAD · Depends on: BAB-040, BAB-041, BAB-047, and the changes that come out of BAB-042
  - Check that a save from before M5 opens with nothing cleared or moved on both systems, that the downloads hold the same code and levels as the ones checked, that the new board can't be changed while a machine trains, and that settings and progress can't damage each other.

- [ ] BAB-044: Publish the first version
  - Blocked: the user says when, and whether it also goes somewhere besides GitHub, such as itch.io.
  - Spec: Acceptance for the first version · Depends on: BAB-042, BAB-043
  - Files: `.github/workflows/`, `README.md`
  - Note: without a paid certificate, Windows warns before it opens a downloaded game, so the README has to say what players will see.
  - Done when: every acceptance point in SPEC.md has a named check or a recorded result; a version tag makes both downloads and puts them on a release page with their checksums; the published files, fetched like a player would, open and pass a level on Linux and Windows; the README starts with how to download and play.
