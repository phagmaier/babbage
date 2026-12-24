# Spec

Status: ready to implement for the first version (chapters 1 to 3). Chapters 4 to 8 are a draft.

## Goal

A desktop puzzle game that teaches how large language models work by having the player build one, concept by concept, from the underlying math through tokenization, training, transformers, and post-training. Turing Complete does this for computer architecture and is the inspiration. The goal is real understanding, not a strong model.

The player knows high school algebra and very basic programming, such as loops and ifs. The game teaches everything else.

## Scope

**First version:** the 29 levels in [LEVELS.md](LEVELS.md), covering chapters 1 to 3. It ends when Babbage, the machine, speaks names it invented using a model whose important parts the player built.

**Later:** chapters 4 to 8, described under [Later chapters](#later-chapters).

**Out of scope:** AI topics unrelated to LLMs, a browser version, online features, a level editor, and any requirement for a dedicated graphics card.

## Terms

- **Part:** a block with inputs and one or more outputs, either supplied by the game or built by the player.
- **Board:** the area where parts are placed and wired.
- **Machine:** parts connected to make predictions. Babbage is the character formed by the player's machines over the whole game.
- **Dial:** a number the machine can adjust. The usual term is weight or parameter.
- **Error:** one number saying how wrong the machine is. The usual term is loss.
- **Blame:** how much the error changes when a value rises by 1, judged from a tiny nudge. The usual term is gradient. The game says "blame" until level 2.6 introduces "gradient".
- **Backward side:** the wiring inside a part that turns blame for its output into blame for its inputs.
- **Case:** one set of inputs and the expected result, used to test a level.
- **Fast equivalent:** the game's built-in version of a part, used in place of a solved one.

## Behavior

### Playing a level

- A level shows a short goal, the parts available, a board, test cases, and hints.
- The player adds parts, drags from an output to an input to wire them, and sees values move along the wires. One output can feed many inputs. An input accepts one wire, and a new wire replaces the old one.
- A wire that would create a loop is refused with a reason.
- Teal marks forward values and orange marks blame. Labels or shapes carry the same meaning, so color is never the only signal.
- Level 2.4 in the game is the reference for wiring, feedback, and look. It replaced the [sample level prototype](prototypes/blame-the-inputs.html), whose code is disposable.
- Every action works with the keyboard as well as the mouse.

### Testing a solution

- The player runs tests when ready. Any correct solution passes.
- A failure shows the first failing case on the board and says what was expected, what the board produced, and what the difference means.
- Tests include generated cases as well as the visible ones, so a circuit that only fits the visible numbers fails. A generated case that fails is shown like any other.
- Backward sides are checked by nudging inputs slightly and comparing the change in error.
- Optional goals reward using fewer parts. They never block progress.

### Hints and skipping

- Each level has three hints: a nudge, an explanation, and a worked example. Using them has no penalty.
- Four topics have a short skip challenge, listed in LEVELS.md. Passing one unlocks the same parts as the levels it replaces, and those levels stay playable.

### Reusing parts

- A solved part joins the toolbox and can be used in later levels.
- When a solved part is used later, the game runs its fast equivalent. The player can still open the part and see their own wiring.
- Editing a solved part doesn't affect later levels until the new version passes. The last passing version stays in use.

### Training

- Training runs on the processor without freezing the interface. The player sees the error fall, and can pause or stop.
- While training runs, changes to the board, the data, and the settings are disabled for that machine.
- If the error grows without limit, training stops, keeps the last usable dials, and explains the likely cause.
- The same seed and settings give the same result on the same computer.

### Code levels

- Levels 3.3 and 3.12 and the skip challenge for 3.2 and 3.3 use a small Python-like language. The player's code can't reach files, the network, or anything else outside the level.
- Errors name the line and explain the problem in plain words. Code that runs too long is stopped, and the game stays responsive.

### Story

- Babbage is the only character. It is silent through chapter 2, babbles invented names at the end of chapter 3, tells stories in chapter 7, and talks with the player in chapter 8.
- At those moments its words come from the model the player trained, not a script.

### Saving

- Progress, solutions, and trained dials save automatically and survive a restart.
- A damaged save is kept aside, not deleted, and the player is told what happened.
- The player can reset one level or all progress from inside the game. Resetting everything asks for confirmation.

## Decisions

### Made by the user

- **Interaction:** wiring first, with small pieces of code only for step-by-step procedures. Wiring-only makes tokenizers and text generation awkward. Mostly-code feels like a course and overlaps with Hidden Layer.
- **Math in context:** no separate math chapter. Each idea arrives just before the player needs it.
- **Platform:** desktop, for better visuals and training speed. See [Measurements](#measurements).
- **First version:** chapters 1 to 3 in full, instead of a thin version of all eight, because it teaches better and shows whether the idea works.
- **Backpropagation by hand:** the player wires the backward side of each basic part once.
- **Story:** the machine as the only character, named Babbage. A full plot costs more and can get in the way of the teaching.
- **Levels:** the list in LEVELS.md.
- **The Godot level replaces the prototype:** after playing both on 2026-12-23, the user found the Godot version of 2.4 good, straightforward, and helpful, and liked its look. They didn't miss the prototype's "Raise a by 1" buttons or its "Use your part" learning demo, so both stay out.

### Delegated to the agent

- **Engine:** Godot 4 for the board, interface, animation, and sound. It is free, open source, strong at 2D, and packaged in Nix. Bevy would mean building more of the interface by hand.
- **Core library:** a standalone Rust library with no Godot dependency. It owns wiring rules, evaluation, tests, training, and level loading, so all of these can be checked without opening the game.
- **Connection:** a thin separate crate using godot-rust. That library has no 1.0 release and warns of breaking changes, so its version is pinned and little code depends on it.
- **Versions:** Godot 4.7.2 and Rust 1.99.1 come from the nixpkgs revision in `flake.lock`, and godot-rust is fixed at 0.5.6 in `crates/bridge/Cargo.toml`. The first two change together with `nix flake update`; keep the `api-4-*` feature no newer than Godot. `.github/workflows/check.yml` names the Rust version once more, for the tests on Windows.
- **Linux download:** a compressed folder with Godot's official release template, the levels and scripts in one file, and the Rust library beside them. Nix builds it from the files Git tracks, so the user's computer and GitHub make the same one. Only the random ids that Godot gives scene nodes on export differ, so the checksums do too. It needs 64-bit Linux with glibc 2.35 or newer, as in Ubuntu 22.04. The library carries no paths into `/nix/store`. `godot-ffi`, which only holds tables of Godot's functions, is compiled without optimization, because optimizing it takes over 5 minutes and training doesn't use it.
- **Windows download:** a zip file with the same contents, for 64-bit Windows 10 or newer. Nix builds it on Linux too, compiling the library with MinGW, so nobody needs a Windows computer to make it. The library uses only files that are part of Windows, and the build fails if that changes. Where the graphics driver lacks OpenGL 3.3, Godot switches to Direct3D 11 by itself.
- **Checking the downloads:** Godot's release templates ignore `--script`, but still read an `override.cfg` beside the game. The check uses one to load a script into the unchanged download, in an Ubuntu 22.04 container with a virtual display and on GitHub's Windows machine. It compares every level with the one in the project, passes 1.1, and opens the game again to see that it is still solved. It then opens a second copy, which must leave the save alone, cuts the save short, which must be noticed and kept aside, and trains 3.10 below its limit. The Rust tests also run on GitHub's Windows machine, with the same kind of compiler as the download.
- **No macOS in the first version:** macOS blocks downloaded apps that aren't signed and approved through a paid Apple developer account, and the game has never been tried on a Mac. The acceptance below asks for Linux and Windows only. Look at it again if players ask for it.
- **Renderer:** Godot's Compatibility renderer, because the game is 2D and must run without a dedicated graphics card.
- **Forward and blame marks:** forward values use circles and blame uses diamonds, on both dots and wires. Filled dots are outputs and hollow dots are inputs. Gray means no value has arrived.
- **Checking the board:** `game/checks/check.gd` plays the board with simulated mouse and key events, because the wiring tests in `core` can't show that the controls work. Any error Godot reports while it plays fails the check.
- **Checking that the game can be finished:** a Rust test starts with an empty save and the real level files, and solves 1.1 to 3.12 in order with the parts each level offers. A second one takes the four skip challenges instead of the levels they replace. Both also compare what each level adds to the toolbox with a list, so a part missing from a level file is reported with its level.
- **Levels as data:** level text, parts, cases, and hints live in TOML files in `game/levels`, so most levels need no new code. A file with a mistake shows its name and the problem in place of the level.
- **Dials:** a dial is a part with no inputs that sends out its setting, and a part can also hold several dials of its own. New dials start at 0. The player turns them between −10 and 10 in steps of 0.01 by dragging the knob, pressing keys, or typing a number, and a typed number out of range is refused with a reason. A dial saves when the player lets go, not at every step of the turn.
- **Expected answers:** a level that asks for a match gives a `pattern`: a weight for each input, and a start. The game works out every answer from it, for visible and generated cases alike. Each case shows its answer next to the board's current guess, and guesses follow the dials as they turn.
- **Tuning by hand:** level 1.7 gives its `pattern` some `noise` and an `error_limit`. The answers miss the pattern by up to 1.2 and are rounded to one decimal, so no setting fits every case and the error never reaches 0. That always leaves level 2.9 something to beat. The score is the average error over the 4 visible and 20 generated cases, and it follows the dials as they turn. A player who adjusts one dial at a time needs roughly 20 to 30 turns to get below the limit of 1, and the best possible error is about 0.26.
- **Best error:** the lowest average error reached is saved with the level each time a dial is let go or the wiring changes. A worse board doesn't replace it, and resetting the level clears it. Level 2.9 compares against it, or against the limit if there is none. The chapter machine in LEVELS.md is this saved board, not a part in the toolbox.
- **Chapter endings:** a level file can hold an `ending`, the narration for a scene that follows it. Once the level is solved, "End of chapter" takes the place of "Next level" and the scene can be seen again. It shows Babbage with up to 16 dials from the solved machine. Babbage says nothing until chapter 3.
- **Ending of chapter 3:** Babbage says five different names that the player's model makes up on the spot, letter by letter, at the temperature kept in 3.12. At least one is new, and a line below says which ones it trained on. If 100 tries at a low temperature don't give that, it goes on at temperature 1. "Let it speak again" and opening the scene again give other names. If the model, the Picker, or the loop has been reset, the scene names the level that brings it back.
- **Smallest window:** 1040 × 600, the narrowest that fits a Neuron between the ends of the board. The board never gets shorter than a Neuron needs. In a short window, the area with the board and cases scrolls instead.
- **Opening size:** the game opens maximized. The four backward parts of 2.6 need two columns of wide parts, which fit from a 1366-pixel screen up. In a window of 1280 × 720 they have to overlap.
- **Short numbers:** two decimals, or the first two digits that aren't 0 for a number from 0.0001 to 0.005. Smaller numbers, and those from 10,000 up, are written like 4.2e−5. If the needed number and the board's would look the same but aren't, both get as many more decimals as it takes to tell them apart.
- **Parts to build:** a level names the parts it asks for in `builds`, one for each output, and the game works out every answer with that part's fast equivalent, so a passing solution also shows that the two agree. Each case shows the result it needs next to the board's own. If an Error lets misses cancel, the message shows two opposite misses adding up to 0.
- **Subtracting and dividing:** there are no parts for these in chapters 1 and 2. Levels 1.3 and 1.4 explain multiplying by a dial set to −1 or 0.5 instead. Divide is supplied in 3.2, because a dial can't stand in for a total that is different for every letter, and it joins the toolbox there. It divides a number, or every place of a list, by a single number. A test that fails because the board divides by 0 says so. Subtract is supplied in 3.8 and joins the toolbox there, because without it a whole list can only be turned around by dividing it by a dial set to −1, which no level teaches. It takes one number or list away from another.
- **Average error:** the part from 1.4 takes the guesses and answers of two examples. A longer pile would mostly repeat the same wiring, and lists arrive in 1.6.
- **Several dials:** the part from 1.5 takes three inputs and has a dial for each. They start at 0 wherever it is placed.
- **Lists:** a wire carries a single number or a list of fixed length. List wires are drawn as a double line with the length on it, and lists are written in brackets. Multiply and Add take two lists of the same length and work place by place. Total, supplied in 1.6, adds up one list. A wire that would give any part the wrong length is refused, even a part further along, and the reason names both lengths. A single number is never stretched to fit a list. A list with one place per letter is shown as described under **Reading long lists**. A level output takes either a single number or a list of one length, whichever its answer is.
- **Letters:** a letter travels as a single number, 0 for the end mark and 1 to 26 for a to z. Cases and the board show both, such as `b (2)`, and the end mark is written “end”. Level files write a letter as itself and the end mark as `.`, and an input's `symbols` says how many of the 27 it can be. If a letter is a level's only input, every symbol it can be is tested, in place of 20 generated cases.
- **Three symbols in 3.1:** the player builds Letter input for the end mark, a, and b, and the part they get does all 27. Wiring 27 places by hand would repeat the same step. Match, which has a dial and sends out 1 for that number and 0 for any other, and Bundle, which joins three numbers into a list, are supplied there and don't join the toolbox. A failure names the places that are 1 and says what Babbage would make of them.
- **Counting pairs in 3.2:** Tally is supplied there and doesn't join the toolbox. It takes a letter and sends out how often each symbol came right after it in the names. The end mark's list counts first letters. The player divides each list by its total, and the part they get, Count table, goes from a letter to its 27 chances. All 27 letters are tested. A failure says that the list is still the counts, or what it was divided by and what it should have been, or else names the chance that is furthest off.
- **Reading long lists:** a list of 27 is too long for a part, a wire, or a card, so those show a summary: `q 1, rest 0`, `most e 0.21` for the largest number, `u −0.33 to end 0.02` for the lowest and highest if any place is below 0, `all 0`, or `too big` if any place is. The list reader, under the level text, shows every place with its letter, four to a row, and shades the larger numbers. It appears when the board has a list with one place per symbol, and it reads the part or dot the player last chose, or else the list closest to the output. Left and Right step through every place, across rows, and a letter key jumps to that letter. E stops at the end mark first. It builds its items again whenever the list changes, because in Godot 4.7.2 a screen reader keeps the old text of an item changed in place.
- **Dot and Neuron:** the player builds both on one board in 1.6. The dials and the start arrive as inputs there, so the tests can try many settings. Later, a Neuron takes a list of 3 clues and has a dial for each plus one for the start.
- **Opening a part:** Open on a part the player built shows the last passing wiring in place of the board, to look at but not change. It carries the numbers reaching the part at that moment, and a Neuron's own dials. If the level built several parts, the caption names the output this one ends at. Several dials instead shows case 1 of its level with the dials as solved, because the wiring doesn't say which of its dials belongs to which input. If its level has been reset, the game says which one to solve again. The wiring from 2.3 and 2.4 works on single numbers, so when lists reach one of those parts, the opened wiring shows the first place of each. Surprise shows the place with the highest chance instead, because the first may have a chance of 0, which a player's own wiring from 3.4 may divide by. Neuron, backward shows case 1 of 2.6, because the wiring there starts at the error and not at the incoming blame. Split, backward shows case 1 of 2.7, because the wiring there starts before the blame from each road is known. Letter input shows case 1 of 3.1, because the wiring there only knows three symbols. If the wiring was built on shorter lists than the ones reaching the part, as with Softmax, it opens with the longer ones. A wiring that can't take them, such as one that adds up with Total, backward, shows case 1 of its level instead.
- **Error curve:** levels 2.1 and 2.2 and their skip challenge have a `curve`: a list of answers that Babbage guesses with the setting of its only dial. `crates/core` works out the average error for every setting from −10 to 10. The curve sits under the level text, so the board keeps its height, with a dial of its own that moves the marker and feeds the board. Cases are settings of that dial, and choosing one turns it. The dial isn't saved. Generated cases also move the bottom of the curve, so a board that always answers with the visible bottom fails.
- **Nudge:** the Nudge tool from 2.1 is a part. It takes the error and the nudged error, measured after turning the dial up by 0.1, and sends out the slope: their difference divided by 0.1. In 2.1 the curve also shows a line through the marker with the slope the board gives.
- **Step:** the part from 2.2 takes a setting and its slope, has a dial for the step size, and sends out setting − step size × slope. Level 2.2 repeats the player's board 10 times from each case and shows every landing on the curve, measuring the slope with Nudge. It passes if every case ends within 0.25 of the bottom. A board that fails is told whether it went uphill, never moved, overshot, or crawled.
- **Slope before blame:** in 2.1 and 2.2 the slope is an ordinary forward value, drawn in teal. Blame and its orange marks start in 2.3, which explains blame as the slope for any value in the machine. A Step fed by blame sends out a setting, so its output is a forward value again.
- **Expected blame:** a level names the part whose backward side is being built, and the game works out the expected blame by nudging that part's inputs. Level files don't list expected values. In 2.5 the error is a curve, so raising the guess by a whole 1 changes it by something other than the blame. Messages there give the blame instead of saying what a rise of 1 does, and a board that answers with the change for a whole 1, or with the slope from a nudge of 0.1, is told so. In 2.6 the game nudges every dial and the start of a whole machine, a Neuron followed by Error. The start isn't on the board, and the game works it out from the guess. A message there names one dial, such as "dial 2", and not the whole list.
- **Two roads:** level 2.7 is about one dial that feeds the guesses of two examples, because that is where Babbage first uses a value twice. Its `backward_side_of` is `split`, which has no forward part: a wire simply forks. The board gives each clue and the blame for each guess, but not the dial's setting. The game rebuilds each guess's miss from its blame and nudges the dial with both errors added up. It also nudges the dial on one road at a time, so a board that kept only one road is told which blame it lost.
- **Backward parts:** the backward side of Add, Multiply, Error, Total, Neuron, Split, and Letter error is a part of its own, such as "Multiply, backward". It takes only the numbers its wiring uses: the incoming blame for Add, a and b as well for Multiply, and the guess and the answer for Error. Error gets no incoming blame, because blame begins there, and it has no output for the answer, which the machine can't change. Backward parts take lists wherever the forward part does. Total, backward is supplied in 2.6, as Total was in 1.6. It takes one number and always sends out a list of 3, the length a Neuron needs. Neuron, backward takes the clues and the incoming blame, and sends out the blame for the dials and for the start. It sends out none for the clues, because they are given. Split, backward adds up the blame from two roads, as single numbers or as lists. Letter error, backward takes the scores and the next letter, and covers Softmax as well.
- **Training loop:** level 2.8 is a level file with a `training_loop` in place of a board. The player puts Guess, Blame, Turn, and Clear in order, each at most once, by dragging or with the arrow keys. The machine is one dial with one example, so every number can be checked by hand: the clue is 2, the answer 10, the step size 0.1, and the best setting 5. Blame adds to the blame the dial already has, as in PyTorch, which is why Clear is needed.
- **Judging a loop:** the order runs for 6 rounds and passes if the error ends below 1, so the result decides and not a list of accepted orders. Five of the 65 possible orders pass. With this step size, blame that piles up or comes from an old guess makes the dial swing past its best setting instead of settling. Blame before any guess stops the run in round 1. A table shows what each step did in each round, with old and new blame written separately when blame piles up.
- **Trainer:** the player's own passing order from 2.8. It is listed in the toolbox, but it isn't a part and can't be placed on a board.
- **Training a machine:** level 2.9 is a tuning level with a `training` table, which names the level to beat and gives the first step size and number of rounds. Its data repeats 1.7, and a test checks that the two match. The player wires the machine, and `crates/core/src/training.rs` runs their own Trainer on it over all 24 cases. Blame goes back through any wiring made of Dial, Multiply, Add, Several dials, Total, Dot, Neuron, Layer, and Bend. Any other part between the clues and the guess is refused by name.
- **Where training starts:** from the dials on the board, so training again carries on. Only 2.10, 3.10, and 3.11 offer random starting dials. Nothing in 2.9 is random, so the same dials and settings always give the same result. The first step size is the 0.1 that worked in 2.8. Here it runs away in 2 rounds, because the clues are bigger and four dials turn at once. Step sizes up to about 0.03 settle, and 0.02 gets within 0.0002 of the lowest possible error in 2,000 rounds.
- **Pace of training:** at least 60 rounds a second, and faster if a run would take longer than 10 seconds. It runs between frames for at most 8 milliseconds at a time, so the game never waits for it. That is enough for the one-letter model, whose 100,000 rounds fit in about 10 seconds. One round of the name model takes about 14 milliseconds, so it trains on a thread of its own, as fast as it can.
- **Training on a thread:** the thread owns a copy of the machine and hands over each finished round with its dials and error. The game picks these up between frames, which takes about 2 milliseconds a frame, showing the new dials and guesses included. The thread may be 4 rounds ahead and then waits, so pausing means not picking anything up. Stopping, leaving the level, or closing the game waits for the round in progress to end. The dials don't depend on when the game looks, so the same seed and settings always give the same ones.
- **Dials that training keeps:** always the ones with the lowest error in the run, whether it finishes, is stopped, or runs away. A run counts as run away once a dial passes −10 or 10, whatever its error, and those dials are never kept. A step size that is too big therefore never costs the player any progress.
- **Locked while training:** the board, step size, rounds, and Reset can't be used, even while paused. The player can still look at other cases. Leaving the level or closing the game stops the run and keeps its dials, and they are also saved every 2 seconds, on another thread so that no frame waits for the disk. Such a save that fails is reported at the next one. Pausing saves at once.
- **Beating the player:** 2.9 passes when training ends below the best error from 1.7, or below its limit if there is no best under it. Both errors are shown with 4 decimals, or as many more as it takes to tell them apart, because the best setting by hand is only 0.0001 above the lowest possible error. The learning machine in LEVELS.md is this saved board, not a part in the toolbox.
- **Bend and Layer:** both are supplied in 2.10, as Total was in 1.6. Bend is `max(0, x)`, as in the letter models, and works place by place on lists. Layer is three Neurons that share one list of 3 clues and send out a list of 3. Its 12 dials are shown as numbers without knobs, because four rows of three knobs would not fit beside a Neuron. Neither has a backward part on the board. Their blame is in `board.rs`, and Layer sends blame back to its clues, so layers can be stacked.
- **The pattern in 2.10:** 24 recipes of milk, sugar, and fruit that always add up to 5 spoons. People like the 12 with 1.5 to 2.5 spoons of sugar and dislike the rest. The level file gives every answer, 0 or 1, and shows the first 3 as cases. Because the clues have a fixed total, one flat triangle shows every possible recipe. The map shades the triangle by the machine's guess, draws the line where the guess is 0.5, and counts the recipes on the right side.
- **Limit in 2.10:** 0.05. No straight machine can get below 0.243, and no machine that only squares or multiplies clues once can get below 0.075, so three parts are the fewest. A machine counts as straight if the clues never go through a Bend and are never multiplied by each other. If it loses, the level file's `when_straight` text explains why.
- **Starting dials:** clue dials start between −0.5 and 0.5 and starts between 0 and 1, in steps of 0.01, handed out from the clues toward the guess, so the order of adding parts doesn't matter. “New starting dials” takes the next seed, and typing a seed from 1 to 9999 picks its dials again. The seed isn't saved, but the dials are. In the Hidden layer and Score layer of 3.10, every dial starts between −0.3 and 0.3, starts included.
- **Reliability in 2.10:** with a step size of 0.05 and 2,000 rounds, 134 of the first 150 seeds get below 0.05, including seeds 1 to 8. The rest settle at a dead end, usually near 0.17 or 0.24, and the message suggests new starting dials. Wider, narrower, or evenly spread starting dials did no better, so this comes from having only three hidden neurons. A step size of 0.1 is faster but passes less often.
- **Several outputs:** a part can have several outputs, each with its own name, value, and dot. A wire remembers which output it comes from. The save leaves this out for a first output, so saves from before parts had several outputs still open.
- **Outputs for blame:** a level output that asks for blame has a diamond from the start, and it turns orange once a value arrives, whatever kind is wired to it. In 2.5, where no blame comes in, that is where a teal value becomes blame.
- **Progress and unlocking:** `crates/core` decides what is open, solved, and in the toolbox. Levels run in the order of their file names, such as `2-04.toml`. A level is open when it is the first, the one before it is solved or skipped, or it is solved or skipped itself. Each level offers the parts its file lists plus the parts unlocked by solved or skipped levels before it.
- **Skip challenges:** a challenge is a level file named for the two levels it skips, such as `skip-1-05-and-1-06.toml`. Its card comes just before the first of them on the map, and it opens at the same time as that level. Passing it gives the parts those levels unlock and opens the level after them. The skipped levels are open but not solved, so opening one of their parts says which level to solve to see the wiring. Its third hint works through the numbers without giving the wiring, because a player who needs that should play the levels instead. The vectors challenge asks for a Neuron only. The slopes challenge gives the setting, the error, and the nudged error, but not the slope (`hides_slope` in its `curve`), so one board has to do the work of both Nudge and Step. It is judged like 2.2, on a curve of its own. The surprise challenge supplies Log and goes from chances straight to the average surprise. It is judged like 3.5 and shows the best possible score too.
- **Probability challenge:** a code level like 3.3, with `gives_counts` in its `picking`, so `pick(counts, roll)` gets the counts after a letter in place of the chances. The code has to turn them into shares and pick from those. It is judged by the same rolls. A roll compared with plain counts, and counts divided by a number other than their total, each have their own message.
- **Resetting a level:** it clears the board and the solution, so the level is unsolved and its parts leave the toolbox until it passes again, unless its skip challenge is passed. Resetting a skip challenge takes back what it gave, except from levels that are solved. Other levels keep their boards. The game asks for confirmation here too, because the work can't be recovered.
- **Save file:** `progress.toml` in the player's data folder, `~/.local/share/Babbage` on Linux and `%APPDATA%\Babbage` on Windows. It is written after every change by replacing the whole file, so an interrupted save can't damage the last one. Windows refuses this while another program, such as a virus scanner, holds the file, so the game tries again for a tenth of a second before it reports a problem. It holds each level's current board, the order of its loop, or its code, and the last passing solution. A save that can't be read, or a board that no longer fits its level, is copied to `progress.damaged-1.toml` and the map says so. If that copy fails, the game stops saving rather than overwrite the original. The file ends with a mark, so a save that was cut short is recognized. While the game is open it holds `progress.lock`, and a second copy can be played but doesn't save. A reset that can't be saved changes nothing.
- **Files of dials:** a part with more than 1,000 dials keeps them outside `progress.toml`, in a file of its own in `progress.dials`. The file's name is a checksum of what is in it, and the save refers to it by that name. So a file never changes once it is written, moving a part or saving another level doesn't write the dials again, and damage is noticed. New files are written before the save that needs them, and files that nothing needs are removed after it, except those that a save kept aside still refers to. If a file is damaged or missing, the save is first copied to `progress.damaged-1.toml`, which also protects the files it refers to. A damaged file is then renamed to end in `.damaged-1.dials`, and the map says where both are. That level keeps its wiring with those dials at 0 and has to be trained again, and nothing else is lost. If a file is there but can't be opened, the game stops saving instead, so that nothing is replaced.
- **Generated cases:** 20 per level, except where every letter is tested, in steps of 0.5, or of 0.01 for the chances in 3.4, from a fixed seed so the same wiring always gets the same result. They are numbered after the visible cases, and the first one that fails joins the row of cases.
- **Player code language:** a small language of our own in `crates/core/src/player_code`, written like Python. It has functions, `if`, `while`, `for`, numbers, text, lists, `.append`, and `abs`, `enumerate`, `int`, `len`, `max`, `min`, `range`, and `sum`. It has no way to open files or load other code. Unlike Python, there is one kind of number, several values separated by commas make a list, `range` makes a whole list, `*=` on a list makes a new one, and all code sits inside functions.
- **Why not an existing language:** Starlark 0.14.3 was tried first. The single line `("a" * 1000000) * 2000000` ended the whole program, because it reserves memory without checking its limits. Monty, a Python subset, warns that a crash inside it ends the program too, and its memory limit needs an allocator of its own. Rhai has firm limits but doesn't look like Python.
- **Stopping player code:** every call may take 1,000,000 steps, and copying a list or text costs a step for each item, so this limits memory as well as time. A list or text holds at most 100,000 items, checked before it is made. Calls and values inside each other are limited too, and a test runs the worst cases on a 512 KB stack. Nothing depends on a clock, so the same code stops at the same place on every computer. The message names the loop that went around most.
- **Code in 3.3:** a level file with `picking` in place of a board gives the code to start from and the letters whose chances are shown as cases. The player writes `pick(chances, roll)`. It gets the 27 chances after a letter and a roll from 0 up to 1, and returns a letter's number. The code to start from runs, but ignores the roll. It is there to show how a loop, a condition, and a place in a list are written, because players may not know Python.
- **Judging a picker:** the chances after all 27 letters are tried with 100 evenly spread rolls each, and every letter has to come up within 2 of 100 times its chance. A picker that adds up the chances is never off by a whole 1, in any order, so the rest is room for one that rounds, such as a bag filled with 1,000 letters. Always taking the likeliest letter, ignoring the chances, ignoring the roll, comparing the roll with one chance at a time, and being one letter too far along each have their own message. The case shown is the visible one with the biggest gap. The list reader shows each chance with the times its letter was picked, three to a row.
- **Slow code:** the picks run between frames for 8 milliseconds at a time, or until the current pick ends, which takes about 20 milliseconds if it uses all of its steps. The whole test stops after 50,000,000 steps, or about a second of work. The code and Reset are locked meanwhile.
- **Writing code:** Tab moves past the code until the player starts typing or clicks in it, and then it indents. Escape leaves for the Run button, and Ctrl+Enter runs the code. A mistake marks its line and moves the caret there. Code saves a second after the last change, and also when the player leaves it, runs it, or closes the game. Code of more than 20,000 characters is neither run nor saved, and the player is told why.
- **Picker:** the player's own passing code from 3.3. Like the Trainer, it is listed in the toolbox but isn't a part. If 3.3 is skipped, the Picker is one from the game, because code that expects counts may not work with chances. Solving 3.3 puts the player's own in its place, and resetting 3.3 brings the game's back.
- **Functions the game supplies:** a level can lend functions to the player's code. They are called like built-in ones, and their mistakes name the line that called them. A function the player writes under the same name comes first. The steps of a supplied function count toward the caller's 1,000,000.
- **Code in 3.12:** a level file with `speaking` in place of a board gives the code to start from and the names each practice machine knows. The player writes `make_name()`, which returns a list of letters' numbers without the end mark. It can call `guess(last)` for 27 chances, `roll()` for a new roll, and `pick(chances, roll)`, which is the Picker. If the Picker returns no letter, the last letter with any chance is used, because adding up chances can miss a roll within a rounding error of 1.
- **Judging the loop in 3.12:** practice machines that know one name leave nothing to luck. One that knows four gets 60 tries and has to say all four. Two of those are “ann” and “anna”, so after “ann” both the end mark and a letter are possible, and only a loop that goes by what `pick` returns says both. Another 12 are unseen, and the last knows a name of 20 letters. After letters a machine has never seen, it is sure of the end mark. The letters handed to `guess` show what went wrong, so starting from the wrong letters, never moving them along, moving them the wrong way, going on after the end mark, stopping early, and returning something else each have their own message. A loop may ask for the same guess more than once, so letters are counted by how the last three change. It is cut off after 100 letters, or after 500 guesses for one letter.
- **Running 3.12:** it needs the Picker from 3.3 and the Name model from 3.10. If either is gone, the message names the level to solve again.
- **Log in 3.4:** the natural logarithm, of a number or of every place of a list. It is supplied there and doesn't join the toolbox. The level text explains it by what halving a number does, so nobody has to remember logarithms.
- **A chance of 0:** Log never goes below −100, so the surprise of a chance of 0 is 100 and not endless. That keeps every number on the board usable, and weighed by its chance of 0 it adds exactly nothing to an average. The level text says so in both levels. Numbers below 0 have no logarithm. The board shows “no answer” for those, and a failed test names the part that got one.
- **Judging a surprise:** 3.4 gives a single chance from 0.01 to 1, never 0, so taking the logarithm of 1 ÷ chance passes too. Leaving the minus sign out, sending out the chance itself, its distance from 1, or 1 ÷ chance each have their own message, given only if the board does the same thing in every case.
- **Entropy meter in 3.5:** the board gets the chances after a letter from the count table, all 27 letters are tested, and a case names its letter. A board whose answer is the plain total of the surprises, or any fixed share of it, is told that it counts every symbol equally.
- **Best possible score:** passing 3.5 shows 2.3939, the average surprise over every letter in the 6,857 names that 3.9 trains on. It is worked out from the same counts as 3.2 and is the lowest error that a machine with one letter can reach.
- **Softmax in 3.6:** Exp is supplied there and doesn't join the toolbox. The goal says that a symbol whose score is 1 higher has to be 2.72 times as likely, because sharing out squares, for example, would also give sound chances. Lists have three places, for the end mark, a, and b, and the part takes any length. Case 1 has a score below 0, so dividing the scores by their total fails there first and the message says why. Leaving the scores as they are, not dividing after Exp, dividing by the wrong total, and chances that add up to 1 but follow another rule each have their own message.
- **Scores that are too big:** Exp shows “too big” for scores above about 709, and so does the player's own wiring. The fast Softmax takes the highest score away from all of them first, which changes no chance, so it works for any score.
- **Letter error in 3.7:** the board gets the chances from the count table after one letter, and any letter can come next. A chance of 0 costs 100, as in 3.4. The chance itself, the surprise weighed by that chance, the total of all surprises, the average from 3.5, and the surprise of the wrong list each have their own message, given only if the board does the same thing in every case.
- **Blame for the scores in 3.8:** the board gets scores and the next letter, and the game nudges each of the 27 scores through Softmax and Letter error. The scores are the logarithm of each count plus 1. Adding 1 keeps every chance above 0, because Log stops at −100 and a nudge there would wrongly show no blame. It also means that they don't add up to 1 after Exp, so Softmax can't be left out. Truth minus chances is told that it points the wrong way. The chances alone, the truth alone, and scores that never went through Softmax have their own messages, and any other list is told about the score that is furthest off.
- **Letter layer:** supplied in 3.9, where it doesn't join the toolbox. It is 27 Neurons that share one list of 27 clues, with 756 dials that all start at 0. No random start is needed, because this machine has no dead ends. The dials are drawn as a picture of 27 by 28 squares, one row for each letter that goes in and the starts at the bottom, from the lowest dial (dark) to the highest (bright).
- **Training on letters:** a `training` table with a `largest_gap` trains on every letter pair in the training names, through the fast letter model and not through the board's general way of running a machine. A test checks that both give the same error, and checks all 756 blames against small nudges. Only Letter input, Letter layer, and Softmax in a row can be trained. A machine that looks the counts up, has no dials, or stops at the scores is refused with its own reason. The step size can go up to 100 and the rounds up to 100,000, against 10 and 5,000 in chapter 2.
- **Bar in 3.9:** every one of the 27 × 27 learned chances has to be within 0.01 of the count table, judged on the dials that training kept. The error can't be the bar, because it is within 0.013 of the best possible score after 1,000 rounds, while “u” after “q” is still off by 0.30. The first settings, a step size of 0.1 and 1,000 rounds, fall short on purpose. A step size of 5 needs about 15,000 to 20,000 rounds, and 10 needs 10,000. At 20 the error bounces and never settles, and at 50 it runs away. A failed run names the chance that is furthest off, and says so if its letter is rare.
- **Dials past 10 in 3.9:** training may turn a dial past −10 or 10 there, because a step size of 10 gets one to 10.6 after 100,000 rounds while the error still falls. A run counts as run away once that happens with an error above 3.30, which is worse than giving every symbol the same chance.
- **Comparing with the counts:** in place of cases, 3.9 lists all 27 letters with the biggest gap after each, rounded up so that a gap never looks smaller than it is. Letters within the bar are shaded. Choosing one, by mouse, arrows, or typing it, puts that letter on the board and shows its learned and counted chances side by side. The error plot sits under the board there and shows only the range around the count table's error, so the fall can be seen.
- **Letter model:** the trained machine from 3.9. Like the Trainer, it is listed in the toolbox but isn't a part.
- **Parts of 3.10:** Context input, Hidden layer, and Score layer are supplied there and don't join the toolbox. Context input is three Letter inputs side by side, which send out one list of 81. Hidden layer is 128 Neurons with 10,496 dials, and Score layer is 27 Neurons with 3,483. Their dials are drawn as in the Letter layer, with one row for each clue, at one pixel per row.
- **Long lists:** lists longer than 27 aren't written out. They are summed up without letters, such as “3 × 1, rest 0” or “−0.8 to 1.2”, and can't be read place by place.
- **Training on three letters:** a level whose only input is the last 3 letters trains on every letter in the training names with the three before it, through the fast letter model. A test checks that it gives the same chances as the board, and compares a sample of its blame with small nudges. Only Context input, Hidden layer, Bend, Score layer, and Softmax in a row can be trained. A machine that looks counts up, has no dials, stops at the scores, has no Bend between its layers, or has every dial of its Hidden layer at 0 is refused with its own reason. The step size can go up to 100 and the rounds up to 5,000.
- **Limit in 3.10:** 2.05. No machine with one letter can get below 2.3939, and three letters without a hidden layer stay above about 2.17, so the limit needs both. The plot and the score show the one-letter mark beside the limit, and a run that ends between the two is told that it already beats every machine with one letter. The first settings, a step size of 0.5 and 500 rounds, end near 2.20 on purpose.
- **Cases in 3.10:** each shows three letters, what most often follows them in the names, and what the machine expects. They are there to compare and don't decide anything, because the limit does.
- **Name model:** the trained machine from 3.10, listed in the toolbox like the Letter model.
- **Names data:** US Social Security national baby names, published as CC0. The game uses the 7,618 names with at least 2,000 uses, each once. See [data/names](../data/names/README.md). One in ten is held out with seed 1, as in the [measurements](#letter-models), and the counts in 3.2 come from the other 6,857, so they match what 3.9 trains on.
- **Letter models:** the one-letter model has no hidden layer. The three-letter model has 128 hidden neurons whose bend is `max(0, x)`, for 13,979 dials. Every step uses the average error over all training names, so chapter 3 needs nothing from chapters 4 and 5. Identical contexts are counted once and weighted, which gives the same result faster. Settings are in `crates/core/src/bin/train_names.rs`, results under [Measurements](#measurements).
- **Overfitting in 3.11:** train on 500 names there. With the full list, held-out error levels off instead of climbing, so the player wouldn't see memorizing happen. The 500 are the first of the 6,857, and the held-out ones are the same 761 as everywhere, which no machine in the game has ever trained on. After every round their error is worked out on the training thread, and it never turns a dial.
- **Start of 3.11:** the board holds the player's own machine from 3.10 with every dial at 0, because wiring the same five parts again teaches nothing. Training there never touches the one in 3.10, which 3.12 speaks with. Starting the level over brings the untrained machine back, as long as 3.10 is still solved. Otherwise the board starts empty.
- **Limit in 3.11:** a held-out error of 2.36. The first settings, a step size of 2 and 1,000 rounds, memorize on purpose. Training keeps the dials with the lowest error on the 500 names, as in every other level, so it never goes back to the best held-out ones by itself. The player has to choose when to stop, by the number of rounds or with Stop. There are separate explanations for memorizing, for starting from dials that already did, for memorizing before the error got low enough, for a step size that is too big, and for stopping too early.
- **Plot in 3.11:** the error on the 500 names is a plain light line that ends in a circle, and the held-out error is a violet line with squares along it. A legend above them names both and the limit. The plot reaches down to 1.17, the error of a table of those 500 names, which no machine can beat.
- **Cases in 3.11:** three letters that few of the 500 names have. Each compares what the held-out names say came next with what the machine expects, so a machine that memorized is sure of the wrong letter.
- **Test split:** the held-out names from 3.11, listed in the toolbox once it is solved. The Name model still comes only from 3.10.
- **Babbage's voice:** the loop that passed 3.12, with the Picker and the Name model. Once the level is solved, 12 made-up names appear under the level text, split into new ones and ones among the 6,857 names 3.10 trains on. Editing the code afterwards changes nothing until it passes again.
- **Temperature:** from 0.1 to 2 in steps of 0.1, starting at 1. Every score is divided by it before Softmax. Turning it keeps the same rolls, so any change in the names comes from the temperature, and "Other names" brings new rolls. It is saved with the level as `temperature` and used by the ending. Resetting the level brings back 1.
- **Longest made-up name:** after 20 letters the end mark is certain, however often the loop calls `guess` for each.
- **"Blame" first:** the plain word comes before the technical one.

## Acceptance for the first version

- A player can go from level 1.1 to 3.12 using only what the game teaches, on a computer without a dedicated graphics card.
- Every level can be solved with the parts available at that point, and every wrong answer gets a specific explanation.
- In 2.9, the player's own training loop beats the error limit from 1.7.
- In 3.9, the trained one-letter model's chances closely match the count table: each is within 0.01.
- In 3.10, the name model trains in under a minute on an Intel i5-9400.
- In 3.12, Babbage speaks names generated by the player's model, including names that aren't in the training data.
- Closing and reopening the game at any point keeps progress.
- The game runs on Linux and Windows.

## Later chapters

A draft, to be detailed after the first version has been played.

4. **Text into numbers:** tokenization and embeddings.
5. **Going deeper:** layers, initialization, normalization, residual connections, batches, better optimizers.
6. **Attention:** queries, keys and values, masking, multiple heads, RoPE.
7. **The full transformer:** assembling blocks, data, pretraining, scaling, fast text generation.
8. **Post-training:** fine-tuning on examples, rewards, reinforcement learning, preferences. Aims for visible behavior changes in a tiny model, such as happier stories or following a simple format, not a useful assistant.

## Open questions

None of these block chapter 1.

- Whether newcomers find the difficulty right. The user found 2.4 straightforward, but had already seen its puzzle in the prototype. Needs playtests.
- Whether the game itself is also called Babbage.
- Whether it will be sold. Assumed to be a free hobby project.
- How long the chapter 7 model takes to train on an ordinary processor, and how good its stories are. Settle this before designing chapters 4 to 8.

## Measurements

Matrix multiplication (192x192, 32-bit floats) on an Intel i5-9400 with 6 cores and no dedicated GPU, 2026-12-22. WebAssembly ran in Node's V8, the engine Chrome uses.

| Version | 1 thread | 6 threads |
| --- | --- | --- |
| Native, AVX2 | 110 GFLOP/s | 600 GFLOP/s |
| WebAssembly, relaxed SIMD | 40 GFLOP/s | 239 GFLOP/s |
| WebAssembly, standard SIMD | 29 GFLOP/s | 170 GFLOP/s |

### Letter models

Same computer, 2026-12-22, one thread, release build, seed 1, one name in ten held out. Error is the average surprise per letter, using natural logarithms. Rerun with `nix develop -c cargo run --release -p babbage-core --bin train_names`, adding settings such as `-- seed=2 hidden=64`.

| Model | Steps | Step size | Time | Training error | Held-out error |
| --- | --- | --- | --- | --- | --- |
| One letter | 100,000 | 5 | 1.4 s | 2.3941 | 2.4050 |
| Three letters, 128 hidden | 1,300 | 2 | 16.4 s | 1.9930 | 2.0961 |

- The count table's training error is 2.3939. No chance in the one-letter model differs from the table by more than 0.0013.
- Seeds 2 and 3 gave the three-letter model held-out errors of 2.041 and 2.082.
- In 3.10, with a step size of 2, seeds 1 to 5 got below 2.3939 after 39 to 43 rounds and below 2.05 after 629 to 651. In the game, seed 1 took 9.6 s to get below 2.05 (2026-12-23). In the Linux download, seed 1 took 11.8 s for 700 rounds, in a container that also drew the screen without a graphics card. On GitHub's Windows machine, also without one, the Windows download took 19.0 s and ended at the same error, 2.0399.
- In 3.10, a step size of 10 got below 2.05 after 519 rounds while the error jumped up and down, and 30 ran away after 2 rounds.
- With 64 hidden neurons, held-out error stayed near 2.09 to 2.11 even after 36 s. With 32 it stayed near 2.12.
- In 3.11, with a step size of 2, seeds 1 to 8 got below 2.36 on the held-out names after 61 to 70 rounds, were lowest at 2.30 to 2.31 after 154 to 194, and climbed back above it for good after about 300 to 385. Step sizes from 0.05 to about 9 can pass, though from 5 up only at some rounds. No stop passed with 10, and 20 runs away in 2 rounds. The held-out error was 0.5 or more above the training error once no later round could pass, which is how the game tells memorizing from stopping too early. 1,000 rounds took 6.7 s (2026-12-23).
- With 500 training names, training error fell to 1.21 while held-out error rose from 2.47 to 3.87 in 20 s, and most invented names were real ones.
- The 20 names from the three-letter model: raci, gardona, lannishannacklynnaya, donnylen, isha, acheliver, shari, kally, strinza, glie, ckandlyn, lynn, croyathyla, slollynn, zella, conson, ezwahla, jailyn, cla, tabyailasarco. Isha, shari, lynn, zella, and jailyn are real. Most of the rest read as names, a few are too long or hard to say, and they are far better than the one-letter model's (ondevarie, th, q, ldiacrya).
- Names from the three-letter model at each temperature, after 700 rounds at step size 2 (error 2.05), 2,000 names each:

  | Temperature | New | Different names | Average letters | Cut off at 20 letters |
  | --- | --- | --- | --- | --- |
  | 0.1 | 56% | 70 | 4.5 | 0% |
  | 0.5 | 64% | 1,114 | 4.5 | 0% |
  | 1 | 86% | 1,808 | 5.1 | 0.1% |
  | 1.5 | 95% | 1,945 | 6.5 | 1% |
  | 2 | 98% | 1,975 | 8.2 | 5.9% |

## References

- [Turing Complete](https://store.steampowered.com/app/1444480/Turing_Complete), and an [AI summary of its reviews](https://vaporlens.app/app/1444480/turing_complete.md): vague level text, too few hints, a clunky interface, and a difficulty spike around 70%.
- [Hidden Layer](https://store.steampowered.com/app/5577420), planned for Q1 2027: Python puzzles from 1958 neural networks through attention.
- [Five-minute laptop training experiment](https://www.seangoedecke.com/model-on-a-mbp/): about 1.8M parameters, using Apple's GPU backend.
- [godot-rust compatibility and stability](https://godot-rust.github.io/book/toolchain/compatibility.html)
- [US baby names, national data](https://catalog.data.gov/dataset/baby-names-from-social-security-card-applications-national-data)
