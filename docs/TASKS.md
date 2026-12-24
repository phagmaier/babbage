# Babbage tasks

Spec: [SPEC.md](SPEC.md) · Levels: [LEVELS.md](LEVELS.md)

## Status

- Next: BAB-031
- Last done: BAB-030

M1 and M3 are done, and M2 only lacks its playtest. The user decided on 2026-12-23 that chapter 2 goes ahead without waiting for it, so what the playtest shows may still change chapters 1 and 2. M5 stays an outline until M4 is done.

## M2: Chapter 1 playable from start to finish

- [ ] BAB-012: Watch someone new play chapter 1
  - Needs a person who knows algebra but not machine learning. Do it whenever the user finds one; no other task waits for it.
  - Note: "Next level" after 1.4 goes straight to 1.5, so the skip challenge can only be found on the map. See whether anyone finds it.
  - Done when: where they got stuck, which hints they used, and what they could explain afterward are recorded, and the resulting changes are added as tasks.

## M4: Chapter 3, where Babbage speaks

Uses the letter models and settings already in `crates/core`. The names, which of them are held out, and the counts of letter pairs are in `names.rs`. The map finds new level files by itself. Every wrong answer needs its own explanation, as in chapters 1 and 2.

- [ ] BAB-031: Skip probability and surprise with two challenges
  - Spec: Hints and skipping, Skip challenges
  - Files: `game/levels/skip-3-02-and-3-03.toml`, `game/levels/skip-3-04-and-3-05.toml`, `crates/core/src/campaign.rs`
  - Note: the first can be one piece of code that goes from counts and a roll to a letter. A player who passes it has no Picker of their own, so 3.12 uses the game's; `picker_to_speak_with` in `campaign.rs` is the one place that finds it. The reset warning for a skipped level speaks of a board, which 3.3 doesn't have. The second has to supply Log, because Surprise isn't unlocked yet.
  - Done when: passing each one unlocks the same parts as its two levels and opens the level after them, with both levels still playable; each asks for more than either level does alone.

- [ ] BAB-032: Review what the chapter 3 tasks share
  - Range: `a4b105f`..HEAD · Depends on: BAB-031
  - Check that saves from before chapter 3 open with nothing cleared, that code and big sets of dials can't damage or slow down other progress, that no input can change a machine while its thread trains, that player code can't outlive its level, and that 3.1 to 3.12 can be solved in order using only parts and ideas from earlier levels.

## M5: First release (outline)

Goal: other people can download and play it. Spec: Acceptance for the first version.

Outcomes: Linux and Windows builds, with the Rust library copied inside `game/` because Godot can't export the `res://../target` paths used in development, `*.toml` added to the export filter so level files are included, and a decision on macOS; sound and final visual polish; room for machines that are bigger than the window, since the four parts of 2.6 overlap at 1280 × 720, the three parts of 2.10 overlap at 1366 × 768 once the whole toolbox is on screen, at 1040 × 600 the last part of 3.8 lies under the end of the board and the three parts of 3.9 overlap, and the five parts of 3.10 land on top of each other in every window up to 1366 × 768, where they can only be wired by keyboard or after moving each one, and Train is below the fold; a check that every level is solvable with the parts available at that point; a full playthrough by newcomers; decisions on the game's name and whether it is sold.
