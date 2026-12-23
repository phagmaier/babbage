# Babbage tasks

Spec: [SPEC.md](SPEC.md) · Levels: [LEVELS.md](LEVELS.md)

## Status

- Next: turn the M4 outline into tasks, starting at BAB-021
- Last done: BAB-020

M1 and M3 are done, and M2 only lacks its playtest. The user decided on 2026-12-23 that chapter 2 goes ahead without waiting for it, so what the playtest shows may still change chapters 1 and 2. M4 can be detailed now that chapter 2 has shown how training behaves. M5 stays an outline until M4 is done.

## M2: Chapter 1 playable from start to finish

- [ ] BAB-012: Watch someone new play chapter 1
  - Needs a person who knows algebra but not machine learning. Do it whenever the user finds one; no other task waits for it.
  - Note: "Next level" after 1.4 goes straight to 1.5, so the skip challenge can only be found on the map. See whether anyone finds it.
  - Done when: where they got stuck, which hints they used, and what they could explain afterward are recorded, and the resulting changes are added as tasks.

## M4: Chapter 3 (outline)

Goal: Babbage speaks. Spec: Code levels, Story, LEVELS.md chapter 3. Uses the letter models, settings, and names already in `crates/core` and `data/names`. Neuron and Layer only take 3 clues, and Layer has only 3 neurons, so the letter models need bigger ones. The map finds new level files by itself.

Outcomes: letter input and count tables; a choice of player code language, with proof that endless code can be stopped; code levels 3.3 and 3.12; surprise, entropy, softmax, and cross-entropy parts; the comparison between the trained model and the counts; the three-letter model; held-out names; the first-words scene; the probability and entropy skip challenges.

## M5: First release (outline)

Goal: other people can download and play it. Spec: Acceptance for the first version.

Outcomes: Linux and Windows builds, with the Rust library copied inside `game/` because Godot can't export the `res://../target` paths used in development, `*.toml` added to the export filter so level files are included, and a decision on macOS; sound and final visual polish; room for machines that are bigger than the window, since the four parts of 2.6 overlap at 1280 × 720 and the three parts of 2.10 overlap at 1366 × 768 once the whole toolbox is on screen; a check that every level is solvable with the parts available at that point; a full playthrough by newcomers; decisions on the game's name and whether it is sold.
