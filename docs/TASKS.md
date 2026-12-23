# Babbage tasks

Spec: [SPEC.md](SPEC.md) · Levels: [LEVELS.md](LEVELS.md)

## Status

- Next: BAB-001
- Last done: none

M1 and M2 are detailed. Later milestones are outlined, because what M1 and M2 show about the board and the difficulty will change them.

## M1: One real level, and proof the ending works

- [ ] BAB-001: Open a Godot window that shows a number computed in Rust
  - Spec: Decisions, delegated · Depends on: nothing
  - Files: `flake.nix`, `Cargo.toml`, `crates/core/`, `crates/bridge/`, `game/`, `AGENTS.md`
  - Start a git repository and commit the planning documents first. Pin Godot, Rust, and godot-rust versions.
  - Done when: one documented command builds and opens the game, and the window shows the result of a `core` function; a second command checks the same result without a window and fails if the Rust library is missing; `core` has no Godot dependency. Both commands are recorded in `AGENTS.md`.

- [ ] BAB-002: Train a name model in Rust and choose its size
  - Spec: Training, Acceptance (3.9 to 3.12) · Depends on: BAB-001
  - Files: `crates/core/`, `data/names/`
  - An investigation that ends in a decision. It comes early because the first version's ending depends on it.
  - Done when: a command-line run trains the one-letter and three-letter models on the CC0 names data and prints training time, error on held-out names, and 20 generated names. Gradients match small nudges in a test. The chosen model size, settings, name list, and results are recorded in SPEC.md, and the three-letter model trains in under a minute on the i5-9400. If the names aren't convincing or training is too slow, record what must change in chapter 3.

- [ ] BAB-003: Wire a board and watch values move
  - Spec: Playing a level · Depends on: BAB-001
  - Files: `crates/core/`, `crates/bridge/`, `game/board/`
  - Done when: with the parts from level 2.4, the player can add, move, remove, and wire parts by mouse and by keyboard; values update at once; a second wire into an input replaces the first; a loop is refused with a reason. Wiring rules are tested in `core`.

- [ ] BAB-004: Solve "Blame the inputs" in the real game
  - Spec: Testing a solution, Hints and skipping, Levels as data · Depends on: BAB-003
  - Files: `crates/core/`, `game/level/`, `levels/2-04.*`
  - Done when: the level loads from a data file; the correct wiring passes; replacing one Multiply with Add fails and names the case, the expected value, and the board's value; a circuit that only fits the visible cases fails on a generated one; three hints appear in order; a malformed level file reports its name and the problem.

- [ ] BAB-005: User compares the Godot level with the prototype
  - Depends on: BAB-004
  - Done when: the user has played both, and their verdict on feel, readability, and difficulty is recorded in SPEC.md, with any changes added as tasks before M2 starts.

## M2: Chapter 1 playable from start to finish

- [ ] BAB-006: Move between levels and keep progress
  - Spec: Saving, Reusing parts · Depends on: BAB-005
  - Files: `crates/core/`, `game/map/`
  - Done when: solving a level unlocks the next and adds its part to the toolbox; progress and wiring survive a restart; a damaged save is kept aside and reported; one level or all progress can be reset, with confirmation for all.

- [ ] BAB-007: Play levels 1.1 and 1.2
  - Spec: LEVELS.md 1.1 and 1.2 · Depends on: BAB-006
  - Files: `game/board/`, `levels/`
  - Done when: a dial can be turned by mouse, keyboard, or typing a number; guesses and answers for all examples are visible while turning; both levels can be solved and a wrong setting explains which example misses and by how much.

- [ ] BAB-008: Play levels 1.3 to 1.5
  - Spec: LEVELS.md 1.3 to 1.5 · Depends on: BAB-007
  - Files: `crates/core/`, `levels/`
  - Done when: the player builds Error, Average, and a three-input weighted sum; an Error part that lets positive and negative misses cancel fails with a case that shows it; the solved Error part is reused in 1.4 and can be opened to show the player's own wiring.

- [ ] BAB-009: Send lists along wires in level 1.6
  - Spec: LEVELS.md 1.6, Reusing parts · Depends on: BAB-008
  - Files: `crates/core/`, `game/board/`, `levels/`
  - Done when: list wires look different from single-number wires and show their length; connecting mismatched lengths is refused with both lengths named; the player builds Dot and Neuron; a test shows fast equivalents match the wired versions on generated inputs.

- [ ] BAB-010: Finish chapter 1 with "Tune it by hand"
  - Spec: LEVELS.md 1.7 · Depends on: BAB-009
  - Files: `levels/`, `game/level/`
  - Done when: the error limit is reachable by hand but takes patience; the best error reached is saved for level 2.9 to beat; the chapter ends with a short scene of Babbage, still silent.

- [ ] BAB-011: Skip a topic with a challenge
  - Spec: Hints and skipping · Depends on: BAB-009
  - Files: `game/map/`, `levels/`
  - Done when: passing the vectors challenge unlocks the parts from 1.5 and 1.6 and leaves both levels playable; failing it changes nothing.

- [ ] BAB-012: Watch someone new play chapter 1
  - Depends on: BAB-010, BAB-011
  - Blocked: resume when the user finds at least one person who knows algebra but not machine learning.
  - Done when: where they got stuck, which hints they used, and what they could explain afterward are recorded, and the resulting changes are added as tasks.

## M3: Chapter 2 (outline)

Goal: Babbage learns by itself. Spec: Training, LEVELS.md chapter 2.

Outcomes: slope and step levels with a visible error curve; backward sides for Add, Multiply, Error, and Split; whole-machine blame checked by nudging; a training loop built by ordering steps; training that can be paused and handles runaway error; Babbage beating the player's 1.7 result; the bend and hidden layers; the slopes skip challenge.

## M4: Chapter 3 (outline)

Goal: Babbage speaks. Spec: Code levels, Story, LEVELS.md chapter 3. Uses the model settings from BAB-002.

Outcomes: letter input and count tables; a choice of player code language, with proof that endless code can be stopped; code levels 3.3 and 3.12; surprise, entropy, softmax, and cross-entropy parts; the comparison between the trained model and the counts; the three-letter model; held-out names; the first-words scene; the probability and entropy skip challenges.

## M5: First release (outline)

Goal: other people can download and play it. Spec: Acceptance for the first version.

Outcomes: Linux and Windows builds, and a decision on macOS; sound and final visual polish; a check that every level is solvable with the parts available at that point; a full playthrough by newcomers; decisions on the game's name and whether it is sold.
