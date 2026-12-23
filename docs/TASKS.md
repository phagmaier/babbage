# Babbage tasks

Spec: [SPEC.md](SPEC.md) · Levels: [LEVELS.md](LEVELS.md)

## Status

- Next: BAB-013
- Last done: BAB-011

M1 is done, and M2 only lacks its playtest. The user decided on 2026-12-23 that chapter 2 goes ahead without waiting for it, so what the playtest shows may still change M3. M4 and M5 are outlined, because what M3 shows about training will change them.

## M2: Chapter 1 playable from start to finish

- [ ] BAB-012: Watch someone new play chapter 1
  - Needs a person who knows algebra but not machine learning. Do it whenever the user finds one; no other task waits for it.
  - Note: "Next level" after 1.4 goes straight to 1.5, so the skip challenge can only be found on the map. See whether anyone finds it.
  - Done when: where they got stuck, which hints they used, and what they could explain afterward are recorded, and the resulting changes are added as tasks.

## M3: Chapter 2, where Babbage learns by itself

Say "blame" in level text through 2.5. Level 2.6 introduces "gradient". The map finds new level files by itself. Level 2.4 already exists, so it follows 1.7 until 2.1 to 2.3 are added.

- [ ] BAB-013: Play levels 2.1 and 2.2 on a visible error curve
  - Spec: LEVELS.md 2.1 and 2.2, Terms (Blame)
  - Files: `crates/core/`, `crates/bridge/`, `game/level/`, `game/levels/`
  - Note: `core` works out the curve's points, so the drawing can't disagree with the error. Settle what the Nudge tool and Step take in and send out, and record it in SPEC.md.
  - Done when: the curve shows the error for every setting of one dial, with a marker that follows the dial; in 2.1 the player finds from nudges which way to turn and how steep the curve is, and a slope with the wrong sign is explained; in 2.2 repeated steps show on the curve, and a step size that crawls and one that overshoots each fail with their own explanation; solving them unlocks the Nudge tool and Step.

- [ ] BAB-014: Play levels 2.3 to 2.5 and keep the backward parts
  - Spec: LEVELS.md 2.3 to 2.5, Reusing parts, Expected blame · Depends on: BAB-013
  - Files: `crates/core/src/board.rs`, `crates/core/src/layout.rs`, `crates/bridge/`, `game/board/`, `game/levels/`
  - Note: the riskiest change here. The backward sides of Add and Multiply each send out two results, but a wire can only name the part it comes from, not which output. Existing saves must still load, so a wire saved without an output means the first one. `unlocks` in 2.4 is empty and gains its part here.
  - Done when: a part can have several outputs, each wired by mouse and keyboard; a save written before this change opens with nothing cleared; the player builds the backward sides of Add, Multiply, and Error, and each unlocks a part that can be placed and opened; a test compares each fast equivalent with nudges on generated inputs.

- [ ] BAB-015: Send blame through a whole Neuron in level 2.6
  - Spec: LEVELS.md 2.6, Lists · Depends on: BAB-014
  - Files: `crates/core/`, `game/levels/`
  - Note: the blame reaching a Neuron is one number, but the blame for its dials is a list, and a number is never stretched to fit a list. The plan is to supply Total's backward side here, as 1.6 supplied Total: it gives every place in the list the same blame. Level outputs only accept single numbers today and must accept lists.
  - Done when: blame from Error reaches every dial and the start; a missing link names the dial that gets no blame; a test nudges every dial of the whole machine and matches the player's wiring and the fast equivalent; the level introduces "gradient" as the usual name for blame; the Neuron's backward side is unlocked.

- [ ] BAB-016: Add up blame from two roads in level 2.7
  - Spec: LEVELS.md 2.7 · Depends on: BAB-015
  - Files: `crates/core/`, `game/levels/`
  - Done when: a value that feeds two places gets the sum of both blames; using only one road, or the last one, fails with a case that says which blame was lost; nudging confirms the sum; the backward side of Split is unlocked.

- [ ] BAB-017: Order the training loop in level 2.8
  - Spec: LEVELS.md 2.8 · Depends on: BAB-016
  - Files: `crates/core/`, `crates/bridge/`, `game/level/`, `game/levels/`
  - Note: the first level that isn't solved on the board. The player puts steps in order, so it needs its own kind of task in `core` and its own view.
  - Done when: the steps guess, blame, turn, and clear can be ordered by mouse and keyboard; running an order shows the error over several rounds; every working order passes; leaving out clear shows blame piling up from earlier rounds, and other wrong orders say what went wrong; the order survives a restart; the Trainer is unlocked.

- [ ] BAB-018: Let Babbage beat the player in level 2.9
  - Spec: LEVELS.md 2.9, Training, Best error · Depends on: BAB-017
  - Files: `crates/core/`, `crates/bridge/`, `game/level/`, `game/levels/`
  - Note: a player can come within 0.01 of the best possible error, so show enough decimals for the comparison to be visible.
  - Done when: training runs without freezing the interface and the error is seen falling; it can be paused, resumed, and stopped; the board, data, and settings can't be changed by any input while it runs; an error that runs away stops training, keeps the last usable dials, and explains that the step size is the likely cause; the same seed and settings give the same dials twice; the result beats the saved best from 1.7, or its limit if there is none; trained dials survive a restart, including one in the middle of training.

- [ ] BAB-019: Solve what no straight line can in level 2.10 and end chapter 2
  - Spec: LEVELS.md 2.10, Chapter endings · Depends on: BAB-018
  - Files: `crates/core/`, `game/level/`, `game/levels/`, `game/ending/`
  - Note: use `max(0, x)` for the bend, as the letter models do. Choose a pattern and starting dials that train reliably, and record the settings in SPEC.md.
  - Done when: a machine without a bend visibly can't solve the pattern, and the level explains why; one with a hidden layer trains to a pass from each of at least 10 seeds; blame through Bend and Layer matches nudges; Bend and Layer are unlocked; the chapter ends with a scene in which Babbage is still silent.

- [ ] BAB-020: Skip slopes and steps with a challenge
  - Spec: Hints and skipping, Skip challenges · Depends on: BAB-013
  - Files: `game/levels/skip-2-01-and-2-02.toml`
  - Done when: passing it unlocks the Nudge tool and Step and opens 2.3, with 2.1 and 2.2 still playable; it asks for more than either level does alone.

## M4: Chapter 3 (outline)

Goal: Babbage speaks. Spec: Code levels, Story, LEVELS.md chapter 3. Uses the letter models, settings, and names already in `crates/core` and `data/names`.

Outcomes: letter input and count tables; a choice of player code language, with proof that endless code can be stopped; code levels 3.3 and 3.12; surprise, entropy, softmax, and cross-entropy parts; the comparison between the trained model and the counts; the three-letter model; held-out names; the first-words scene; the probability and entropy skip challenges.

## M5: First release (outline)

Goal: other people can download and play it. Spec: Acceptance for the first version.

Outcomes: Linux and Windows builds, with the Rust library copied inside `game/` because Godot can't export the `res://../target` paths used in development, `*.toml` added to the export filter so level files are included, and a decision on macOS; sound and final visual polish; a check that every level is solvable with the parts available at that point; a full playthrough by newcomers; decisions on the game's name and whether it is sold.
