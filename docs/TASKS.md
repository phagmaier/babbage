# Babbage tasks

Spec: [SPEC.md](SPEC.md) · Levels: [LEVELS.md](LEVELS.md)

## Status

- Next: BAB-028
- Last done: BAB-027

M1 and M3 are done, and M2 only lacks its playtest. The user decided on 2026-12-23 that chapter 2 goes ahead without waiting for it, so what the playtest shows may still change chapters 1 and 2. M5 stays an outline until M4 is done.

## M2: Chapter 1 playable from start to finish

- [ ] BAB-012: Watch someone new play chapter 1
  - Needs a person who knows algebra but not machine learning. Do it whenever the user finds one; no other task waits for it.
  - Note: "Next level" after 1.4 goes straight to 1.5, so the skip challenge can only be found on the map. See whether anyone finds it.
  - Done when: where they got stuck, which hints they used, and what they could explain afterward are recorded, and the resulting changes are added as tasks.

## M4: Chapter 3, where Babbage speaks

Uses the letter models and settings already in `crates/core`. The names, which of them are held out, and the counts of letter pairs are in `names.rs`. The map finds new level files by itself. Every wrong answer needs its own explanation, as in chapters 1 and 2.

- [ ] BAB-028: Train the name model in level 3.10
  - Spec: LEVELS.md 3.10, Letter models, Pace of training, Acceptance (3.10)
  - Files: `crates/core/`, `crates/bridge/`, `game/training/`, `game/levels/`
  - Note: the riskiest change here. One round takes about 12 ms, more than the 8 ms that training may use between frames, so it needs a thread of its own. The model has 13,979 dials, and the save is one text file rewritten after every change and every 2 seconds of training, so decide where big sets of dials are kept. Only lists of 27 are summed up, so longer ones would still be written out in full. The recorded settings are 128 hidden neurons, a step size of 2, and 1,300 rounds. `training/letters.rs` trains the one-letter model of 3.9 through the `Machine` trait in `training.rs`, and the name model can join it there. Each round guesses twice, once for the blame and once for the error afterward, so using the second guess again in the next round would save almost half of the guessing. Saving during training already holds up one frame for about 40 ms every 2 seconds, because it waits for the disk between frames.
  - Done when: the level shows the machine doing better with three letters than any one-letter machine can; training to the error limit takes under a minute on the i5-9400 while the game stays responsive; stopping, leaving the level, and closing the game in the middle each keep the best dials; the same seed and settings give the same dials twice; a damaged file of dials is kept aside and reported; saving anything else is no slower than before; the Name model is unlocked.

- [ ] BAB-029: Catch the machine memorizing in level 3.11
  - Spec: LEVELS.md 3.11, Overfitting in 3.11 · Depends on: BAB-028
  - Files: `crates/core/`, `game/training/`, `game/levels/`
  - Note: with 500 training names and the settings from 3.10, a run of 1,300 rounds takes about 5 s. The error on held-out names is lowest near round 130, at 2.33, then climbs to 2.98 while the training error falls to 1.35. This level leaves the model from 3.10 alone, because 3.12 speaks with it.
  - Done when: both errors are drawn during training, told apart by more than color, and the held-out one is seen turning upward; the player passes by choosing settings with a low enough held-out error, and the lowest training error alone fails with an explanation; no held-out name is ever trained on; the Test split is unlocked.

- [ ] BAB-030: Let Babbage speak in level 3.12 and end chapter 3
  - Spec: LEVELS.md 3.12, Code levels, Story, Chapter endings, Acceptance (3.12) · Depends on: BAB-028, BAB-029
  - Files: `crates/core/`, `crates/bridge/`, `game/level/`, `game/levels/`, `game/ending/`
  - Note: the player's code gets the chances from their own model and picks with their Picker, so the player code language needs a way to call functions the game supplies. Judge the loop on a small made-up model with known results first, so luck doesn't decide. `Trial` in `picking.rs` runs code between frames, and `game/code` can show any code. A Picker that adds up chances may return nothing for a roll within a rounding error of 1. If the model from 3.10 was reset, say which level to train again.
  - Done when: a loop that never moves the letters along, one that ignores the end mark, and one that starts from the wrong letters each get their own message; turning the temperature up and down visibly changes the names; new names are told apart from ones in the training data; in the ending scene Babbage says names the player's model has just invented, at least one of them new, and none come from a script; the scene can be seen again with other names.

- [ ] BAB-031: Skip probability and surprise with two challenges
  - Spec: Hints and skipping, Skip challenges
  - Files: `game/levels/skip-3-02-and-3-03.toml`, `game/levels/skip-3-04-and-3-05.toml`, `crates/core/src/campaign.rs`
  - Note: the first can be one piece of code that goes from counts and a roll to a letter. A player who passes it has no Picker of their own, so 3.12 uses the game's. The reset warning for a skipped level speaks of a board, which 3.3 doesn't have. The second has to supply Log, because Surprise isn't unlocked yet.
  - Done when: passing each one unlocks the same parts as its two levels and opens the level after them, with both levels still playable; each asks for more than either level does alone.

- [ ] BAB-032: Review what the chapter 3 tasks share
  - Range: `a4b105f`..HEAD · Depends on: BAB-028 to BAB-031
  - Check that saves from before chapter 3 open with nothing cleared, that code and big sets of dials can't damage or slow down other progress, that no input can change a machine while its thread trains, that player code can't outlive its level, and that 3.1 to 3.12 can be solved in order using only parts and ideas from earlier levels.

## M5: First release (outline)

Goal: other people can download and play it. Spec: Acceptance for the first version.

Outcomes: Linux and Windows builds, with the Rust library copied inside `game/` because Godot can't export the `res://../target` paths used in development, `*.toml` added to the export filter so level files are included, and a decision on macOS; sound and final visual polish; room for machines that are bigger than the window, since the four parts of 2.6 overlap at 1280 × 720, the three parts of 2.10 overlap at 1366 × 768 once the whole toolbox is on screen, and at 1040 × 600 the last part of 3.8 lies under the end of the board and the three parts of 3.9 overlap; a check that every level is solvable with the parts available at that point; a full playthrough by newcomers; decisions on the game's name and whether it is sold.
