# Babbage tasks

Spec: [SPEC.md](SPEC.md) · Levels: [LEVELS.md](LEVELS.md)

## Status

- Next: BAB-021
- Last done: BAB-020

M1 and M3 are done, and M2 only lacks its playtest. The user decided on 2026-12-23 that chapter 2 goes ahead without waiting for it, so what the playtest shows may still change chapters 1 and 2. M5 stays an outline until M4 is done.

## M2: Chapter 1 playable from start to finish

- [ ] BAB-012: Watch someone new play chapter 1
  - Needs a person who knows algebra but not machine learning. Do it whenever the user finds one; no other task waits for it.
  - Note: "Next level" after 1.4 goes straight to 1.5, so the skip challenge can only be found on the map. See whether anyone finds it.
  - Done when: where they got stuck, which hints they used, and what they could explain afterward are recorded, and the resulting changes are added as tasks.

## M4: Chapter 3, where Babbage speaks

Uses the letter models, settings, and names already in `crates/core` and `data/names`. The names can be built into the library, as `train_names` does. The map finds new level files by itself. Every wrong answer needs its own explanation, as in chapters 1 and 2.

- [ ] BAB-021: Choose the player code language and prove it can be stopped
  - Spec: Code levels, Player code language
  - Files: `crates/core/`, `docs/SPEC.md`
  - Note: comes first because a different language would change 3.3 and 3.12. The [documentation of starlark 0.14.2](https://docs.rs/starlark/0.14.2/starlark/eval/struct.Evaluator.html) lists `set_max_tick_count`, `set_max_heap_size`, and `set_check_cancelled`. A tick is one function call or one trip around a loop, and the heap limit is only checked now and then, so a single huge built-in call may get past both. Starlark has no `while`, so 3.12 would need a `for` with a `break`. Check the license and that it builds with the pinned Rust.
  - Done when: `core` runs a player's function on given values and returns its result; tests stop an endless or very long loop, a function that calls itself forever, a huge list, and a huge text, each within a second and with a message in plain words; a mistake in the code or while it runs names its line; code can't open files or load other code; the choice is recorded in SPEC.md in place of "unconfirmed".

- [ ] BAB-022: Turn letters into lists in level 3.1
  - Spec: LEVELS.md 3.1, Lists
  - Files: `crates/core/src/board.rs`, `crates/core/src/level.rs`, `crates/bridge/`, `game/board/`, `game/level/`, `game/levels/`
  - Note: 27 numbers in brackets don't fit on a part, a wire, or a case card, so this task also settles how a list with one place per letter is shown. Every later level uses it. Wiring all 27 places by hand would be tedious. One way out is to build it for an alphabet of three symbols and unlock the part that does all 27, as 1.4 does with two examples. Record the choice in SPEC.md.
  - Done when: cases show letters and the end mark, not only their numbers; a list of 27 can be read place by place with its letters in the smallest window and by a screen reader; a board that lights the wrong place, several places, or none is told so; Letter input is unlocked.

- [ ] BAB-023: Turn counts into chances in level 3.2
  - Spec: LEVELS.md 3.2, Names data, Subtracting and dividing · Depends on: BAB-022
  - Files: `crates/core/`, `game/board/`, `game/levels/`
  - Note: there is no part for dividing, and a number is never stretched to fit a list. Softmax in 3.6 needs the same step, so supply a part here that divides a list by a number.
  - Done when: the cases are real rows from the names, such as what follows “q”; the chances of a row add up to 1; a board that leaves the counts as they are, or divides by the wrong total, is told so; the Count table is unlocked and gives the same chances as `count_table`.

- [ ] BAB-024: Pick a letter with code in level 3.3
  - Spec: LEVELS.md 3.3, Code levels, Saving · Depends on: BAB-021, BAB-023
  - Files: `crates/core/`, `crates/bridge/`, `game/level/`, `game/levels/`, a new folder for the code view
  - Note: the first level solved by writing code, so it needs its own kind of task, as 2.8 did, and a new kind of saved work. Any order of going through the letters is right, so judge how often each letter comes up over evenly spread rolls, not single picks. Keyboard users must be able to leave the editor.
  - Done when: the code can be written and run with the keyboard alone; a correct picker passes whatever order it uses; always picking the likeliest letter, ignoring the chances, and returning nothing each get their own message; a mistake marks its line in the editor; endless code is stopped while the game keeps responding; the code survives a restart, and older saves still open; the Picker is unlocked.

- [ ] BAB-025: Measure surprise in levels 3.4 and 3.5
  - Spec: LEVELS.md 3.4 and 3.5 · Depends on: BAB-023
  - Files: `crates/core/`, `game/levels/`
  - Note: needs a supplied part for the logarithm, taught without assuming the player remembers it. Use natural logarithms, as the measurements do. A chance of 0 has endless surprise, but adds nothing to an average because it never comes up. Decide what the parts do with it.
  - Done when: a certain letter has no surprise and a rarer one has more; forgetting the minus sign, and averaging without weighing by the chances, are each explained; no board shows an unusable number because of a chance of 0; the count table's average surprise is shown as the best score for a machine that sees one letter, worked out from the same names that 3.9 trains on; Surprise and Entropy meter are unlocked.

- [ ] BAB-026: Grade chances and send the blame back in levels 3.6 to 3.8
  - Spec: LEVELS.md 3.6 to 3.8, Expected blame, Backward parts · Depends on: BAB-025
  - Files: `crates/core/`, `game/board/`, `game/levels/`
  - Note: 3.6 needs a supplied part for the exponential. 3.8 has to subtract one list from another, and multiplying by a dial set to −1 only works on single numbers, so it needs a way to do that. The fast Softmax must survive scores that are too big for the player's own wiring.
  - Done when: the player builds Softmax, Letter error, and their shared backward side, and each unlocks a part that can be placed and opened; dividing the scores by their total without the exponential fails on a case with a score below 0 and says why; a test nudges every score and matches both the player's wiring in 3.8 and the fast equivalent; chances minus truth passes, and truth minus chances is told it points the wrong way.

- [ ] BAB-027: Train a one-letter model in level 3.9 and compare it with the counts
  - Spec: LEVELS.md 3.9, Letter models, Training, Acceptance (3.9) · Depends on: BAB-026
  - Files: `crates/core/src/training.rs`, `crates/core/src/letter_model.rs`, `crates/core/src/board.rs`, `crates/bridge/`, `game/training/`, `game/levels/`
  - Note: Neuron and Layer only take 3 clues, and Layer has only 3 neurons, so this needs a layer from 27 places to 27 scores. Train through `LetterModel` with the player's own Trainer, because the board's general way of running a machine wasn't made for this size. With a step size of 5, the largest gap to the count table is 0.026 after 5,000 rounds, today's most, and 0.0013 after 100,000, which take 1.4 s. So raise the limit for letter models and keep the error plot light. Check whether the limit of −10 to 10 on dials gets in the way.
  - Done when: the player wires and trains the model with the error seen falling toward the count table's, which is 2.394 with one name in ten held out; the learned chances and the counts can be compared letter by letter, and the level passes only when they closely match, with the bar recorded in SPEC.md; pausing, stopping, locking, a runaway step size, and restarting work as in 2.9; wiring that can't be trained is refused with a reason; the 756 dials survive a restart; the Letter model is unlocked.

- [ ] BAB-028: Train the name model in level 3.10
  - Spec: LEVELS.md 3.10, Letter models, Pace of training, Acceptance (3.10) · Depends on: BAB-027
  - Files: `crates/core/`, `crates/bridge/`, `game/training/`, `game/levels/`
  - Note: the riskiest change here. One round takes about 12 ms, more than the 8 ms that training may use between frames, so it needs a thread of its own. The model has 13,979 dials, and the save is one text file rewritten after every change and every 2 seconds of training, so decide where big sets of dials are kept. The recorded settings are 128 hidden neurons, a step size of 2, and 1,300 rounds.
  - Done when: the level shows the machine doing better with three letters than any one-letter machine can; training to the error limit takes under a minute on the i5-9400 while the game stays responsive; stopping, leaving the level, and closing the game in the middle each keep the best dials; the same seed and settings give the same dials twice; a damaged file of dials is kept aside and reported; saving anything else is no slower than before; the Name model is unlocked.

- [ ] BAB-029: Catch the machine memorizing in level 3.11
  - Spec: LEVELS.md 3.11, Overfitting in 3.11 · Depends on: BAB-028
  - Files: `crates/core/`, `game/training/`, `game/levels/`
  - Note: with 500 training names and the settings from 3.10, a run of 1,300 rounds takes about 5 s. The error on held-out names is lowest near round 130, at 2.33, then climbs to 2.98 while the training error falls to 1.35. This level leaves the model from 3.10 alone, because 3.12 speaks with it.
  - Done when: both errors are drawn during training, told apart by more than color, and the held-out one is seen turning upward; the player passes by choosing settings with a low enough held-out error, and the lowest training error alone fails with an explanation; no held-out name is ever trained on; the Test split is unlocked.

- [ ] BAB-030: Let Babbage speak in level 3.12 and end chapter 3
  - Spec: LEVELS.md 3.12, Code levels, Story, Chapter endings, Acceptance (3.12) · Depends on: BAB-024, BAB-028, BAB-029
  - Files: `crates/core/`, `crates/bridge/`, `game/level/`, `game/levels/`, `game/ending/`
  - Note: the player's code gets the chances from their own model and picks with their Picker. Judge the loop on a small made-up model with known results first, so luck doesn't decide. If the model from 3.10 was reset, say which level to train again.
  - Done when: a loop that never moves the letters along, one that ignores the end mark, and one that starts from the wrong letters each get their own message; turning the temperature up and down visibly changes the names; new names are told apart from ones in the training data; in the ending scene Babbage says names the player's model has just invented, at least one of them new, and none come from a script; the scene can be seen again with other names.

- [ ] BAB-031: Skip probability and surprise with two challenges
  - Spec: Hints and skipping, Skip challenges · Depends on: BAB-024, BAB-025
  - Files: `game/levels/skip-3-02-and-3-03.toml`, `game/levels/skip-3-04-and-3-05.toml`, `crates/core/src/campaign.rs`
  - Note: the first can be one piece of code that goes from counts and a roll to a letter. A player who passes it has no Picker of their own, so 3.12 uses the game's.
  - Done when: passing each one unlocks the same parts as its two levels and opens the level after them, with both levels still playable; each asks for more than either level does alone.

- [ ] BAB-032: Review what the chapter 3 tasks share
  - Range: `a4b105f`..HEAD · Depends on: BAB-021 to BAB-031
  - Check that saves from before chapter 3 open with nothing cleared, that code and big sets of dials can't damage or slow down other progress, that no input can change a machine while its thread trains, that player code can't outlive its level, and that 3.1 to 3.12 can be solved in order using only parts and ideas from earlier levels.

## M5: First release (outline)

Goal: other people can download and play it. Spec: Acceptance for the first version.

Outcomes: Linux and Windows builds, with the Rust library copied inside `game/` because Godot can't export the `res://../target` paths used in development, `*.toml` added to the export filter so level files are included, and a decision on macOS; sound and final visual polish; room for machines that are bigger than the window, since the four parts of 2.6 overlap at 1280 × 720 and the three parts of 2.10 overlap at 1366 × 768 once the whole toolbox is on screen; a check that every level is solvable with the parts available at that point; a full playthrough by newcomers; decisions on the game's name and whether it is sold.
