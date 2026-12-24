# Babbage

A desktop puzzle game where you build a language model piece by piece.

You wire small parts together, watch numbers move through them, and turn dials until the machine's guesses come out right. The parts you build become the parts you build with: Multiply and Add make a Neuron, and Neurons go on to make a machine that learns by itself. By the end of chapter 3, that machine, Babbage, speaks names it invented using a model you made.

It is inspired by [Turing Complete](https://store.steampowered.com/app/1444480/Turing_Complete), which does the same for computer architecture. You need high school algebra and very basic programming, such as loops and ifs. The game teaches everything else.

![Level 2.2, How big a step? The player's board takes steps that are too big, and a curve shows them jumping from side to side across the bottom.](docs/images/how-big-a-step.png)

## Status

Babbage is in development. All 29 levels planned for the first version can be played today, along with four skip challenges.

| Chapter | What you build | Playable now |
| --- | --- | --- |
| 1. Prediction machine | A neuron, tuned by hand | All 7 levels, and a challenge that skips 1.5 and 1.6 |
| 2. Learning | A machine that turns its own dials | All 10 levels, and a challenge that skips 2.1 and 2.2 |
| 3. Guessing the next letter | A model that invents names | All 12 levels, and challenges that skip 3.2 and 3.3 or 3.4 and 3.5 |

Later chapters are planned to cover tokenization, deeper networks, attention, the full transformer, and post-training.

## Play

You need 64-bit Linux and [Nix](https://nixos.org/download/) with [flakes enabled](https://wiki.nixos.org/wiki/Flakes). Nix supplies Godot, Rust, and everything else. There are no ready-made downloads yet.

```sh
git clone https://github.com/phagmaier/babbage.git
cd babbage
nix run .#play
```

The first run takes longer, because it downloads the tools and builds the game. You don't need a dedicated graphics card.

### Controls

Everything works with the mouse or the keyboard.

| To | Mouse | Keyboard |
| --- | --- | --- |
| Add a part | Click its name above the board | Tab to its name, then Enter |
| Connect two parts | Drag from a filled dot to a hollow dot | Enter on the filled dot, then Enter on the hollow dot |
| Move a part | Drag it | Arrow keys |
| Remove a part | Click its × | Delete |
| Turn a dial | Drag the knob | Arrow keys, with Shift for finer steps, or Page Up and Page Down for bigger ones |
| Set a dial exactly | Click its number and type | Tab to its number, type, then Enter |
| Reorder the steps of a loop | Drag a step | Left and Right arrow keys |
| Write code | Click in it and type | Tab to it and type, then Escape to leave it |
| Run code | Click “Run the code” | Ctrl+Enter while writing |
| Change the volume | Drag the slider above the levels, or click “Mute” | Tab to the slider and use the arrow keys, or Enter on “Mute” |

Teal circles mark values moving forward. Orange diamonds mark blame moving back, which is how the machine finds out what to change.

If you get stuck, each level has three hints, and using them costs nothing.

![Level 1.7, Tune it by hand. A neuron with four dials guesses ice cream sales from the weather, with an average error of 3.39.](docs/images/tune-it-by-hand.png)

### Your progress

The game saves after every change, to `progress.toml` in `~/.local/share/Babbage` on Linux or `%APPDATA%\Babbage` on Windows. You can reset one level or all progress from inside the game. The volume is kept beside it, in `settings.json`.

## Development

The game's logic is a Rust library that knows nothing about Godot, so wiring, tests, and training can be checked without opening the game. A thin [godot-rust](https://godot-rust.github.io/) layer connects it to the Godot project, which handles the interface.

| Folder | Contents |
| --- | --- |
| `crates/core` | Wiring rules, tests, training, level loading, and saves |
| `crates/bridge` | The layer between `core` and Godot |
| `game` | The Godot project |
| `game/levels` | One TOML file for each level or skip challenge |
| `licences` | The script that collects licence notices for the downloads |
| `data/names` | The names Babbage learns from |
| `docs` | The spec, level list, and tasks |

Run these from the repository root:

| Command | What it does |
| --- | --- |
| `nix run .#play` | Builds and opens the game |
| `nix run .#check` | Checks formatting, lints, and Rust tests, then plays the game without a window |
| `nix run .#shots` | Plays the same scenarios and saves pictures to `target/shots` |
| `nix run .#tour` | Saves pictures of every screen in three window sizes to `target/tour` and finds text that doesn't fit |
| `nix run .#download` | Makes a Linux download that runs without Nix, in `target/downloads` |
| `nix run .#check-download` | Plays that download in an Ubuntu container, which needs Docker |
| `nix run .#download-windows` | Makes a Windows download, on Linux, in `target/downloads` |
| `nix develop` | Opens a shell with the same tools |

To learn more, read the [spec](docs/SPEC.md) for how the game should behave and why, the [level list](docs/LEVELS.md) for what each level teaches, and the [tasks](docs/TASKS.md) for what comes next.

## Licence

Babbage is free, and its code is under the [MIT licence](LICENSE). The downloads also contain the work of others, such as Godot and godot-rust. Their notices are in the `licences` folder of each download.

## Credits

The names come from the US Social Security Administration's [baby names data](https://catalog.data.gov/dataset/baby-names-from-social-security-card-applications-national-data), published under CC0. [data/names](data/names/README.md) describes how the list was made.
