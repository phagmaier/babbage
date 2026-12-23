# Babbage

A desktop puzzle game where the player builds a language model piece by piece. Read [docs/SPEC.md](docs/SPEC.md) for intended behavior, [docs/LEVELS.md](docs/LEVELS.md) for the curriculum, and [docs/TASKS.md](docs/TASKS.md) for what to do next.

## Rules

- Keep Godot out of the core Rust library. Wiring, tests, and training must be checkable without opening the game, and godot-rust can still introduce breaking changes.
- Don't build on the code in `docs/prototypes/`. It shows the intended feel and was written to be thrown away.
- Before adding or reordering a level, check that it only needs parts and ideas from earlier levels. Players start with algebra and basic programming, and nothing else.
- Check every backward part against small nudges of its inputs. A wrong gradient can still appear to train, and here it would also teach something false.
- Follow the terms in the spec. Say "blame" in level text before 2.6, and "gradient" may appear from 2.6 onward.
