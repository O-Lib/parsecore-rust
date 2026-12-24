<div align="center">

![ParseCore-Rust](https://i.imgur.com/JhpYxMJ.png)

**A Rust library for osu! beatmaps: parsing, mods, star rating and performance points.**

[![Crates.io Version](https://img.shields.io/crates/v/parsecore?style=for-the-badge&color=pink)](https://crates.io/crates/parsecore)
[![Rust](https://img.shields.io/crates/msrv/parsecore?style=for-the-badge&color=blue)](https://www.rust-lang.org)
[![License](https://img.shields.io/github/license/O-Lib/parsecore-rust?style=for-the-badge&color=green)](https://github.com/O-Lib/parsecore-rust/blob/master/LICENSE)
[![Docs](https://img.shields.io/docsrs/parsecore?style=for-the-badge&logo=docsdotrs&logoColor=white&label=docs)](https://docs.rs/parsecore)
[![CI](https://img.shields.io/github/actions/workflow/status/O-Lib/parsecore-rust/ci.yml?branch=master&style=for-the-badge&logo=githubactions&logoColor=white&label=tests)](https://github.com/O-Lib/parsecore-rust/actions/workflows/ci.yml)
[![Discord](https://img.shields.io/discord/1499516844711608350?style=for-the-badge&logo=discord&label=discord&color=5865F2)](https://discord.gg/9p7whE7QxQ)

</div>

### Overview

ParseCore-Rust reads `.osu` beatmaps, writes them back out, and works out star ratings and performance points for all four
game modes: osu!, taiko, catch and mania, including converts and the full mod system.

The values are **bit for bit identical** to the ones the game awards, down to the last digit of the last number. It can do
what [ParseCore for Python](https://github.com/O-Lib/parsecore) and
[ParseCore-JS](https://github.com/O-Lib/parsecore-js) can do, with a design of its own: one type for a map, one call for
the stars.

### Features

* **Everything in one call.** Read a map, name the mods, ask for the stars.
* **All four modes,** also for maps that were made for osu!, with all mods and their settings.
* **Old and new scores.** A score from before lazer tells by its points how often the combo broke.
* **Small and fast.** About 6,200 lines of code, no dependencies, no `unsafe`. Most maps take about a millisecond.
* **Safe with files from strangers.** Broken lines are left out, and maps that are built to keep a server busy can be
  recognised.

### Installation

ParseCore needs Rust 1.88 or newer.

```bash
cargo add parsecore
```

Until the first release is on crates.io, or for the newest state:

```bash
cargo add --git https://github.com/O-Lib/parsecore-rust
```

### Quick start

```rust,no_run
use parsecore::{Beatmap, Mode, Mods};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let map = Beatmap::from_path("map.osu")?;
    let mods = Mods::parse("HDDT", Mode::Osu)?;

    let difficulty = map.difficulty(Mode::Osu, &mods)?;
    println!("{} stars, {}x", difficulty.stars(), difficulty.max_combo());

    let mut score = difficulty.perfect_score();
    println!("{} pp for a perfect play", difficulty.pp(&score));

    score.combo = 500;
    score.accuracy = 0.985;
    score.hits.great -= 12;
    score.hits.ok = 11;
    score.hits.miss = 1;
    println!("{} pp for this one", difficulty.pp(&score));
    Ok(())
}
```

Want to try it without writing code? `cargo run --release --example pp -- map.osu HDDT`

For another mode, name another mode. The difficulty can be kept: it is all that is needed for any number of scores.

#### All the details

```rust,no_run
use parsecore::{Difficulty, Performance, Score};

fn show(difficulty: &Difficulty, score: &Score) {
    if let Difficulty::Osu(osu) = difficulty {
        println!("aim {}, speed {}, reading {}", osu.aim, osu.speed, osu.reading);
    }
    if let Performance::Osu(pp) = difficulty.performance(score) {
        println!("aim {}, speed {}, accuracy {}", pp.aim, pp.speed, pp.accuracy);
    }
}
```

#### Mods

```rust
use parsecore::{Mod, Mode, Mods};

fn main() -> Result<(), parsecore::Error> {
    let from_letters = Mods::parse("HDHR", Mode::Osu)?;
    let from_an_old_score = Mods::from_bits(24, Mode::Osu);
    assert_eq!(from_letters, from_an_old_score);

    let mut faster = Mods::none();
    faster.set(Mod::DoubleTime, "speed_change", 1.3)?;
    assert_eq!(faster.rate(), 1.3);
    Ok(())
}
```

Scores from before lazer also need `Mod::Classic`. Set `score.classic_points` if you know their points.

#### Maps

```rust,no_run
use parsecore::{Beatmap, Mod, Mode, Mods, Notes};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut map = Beatmap::from_path("map.osu")?;
    println!("{} - {}", map.metadata.artist, map.metadata.title);

    // The notes as they are played, here with four columns.
    if let Notes::Mania { keys, notes } = map.notes(Mode::Mania, &Mods::none().with(Mod::Key4))? {
        println!("{} notes in {keys} columns", notes.len());
    }

    map.settings.ar = 9.0;
    std::fs::write("easier.osu", map.to_text())?;
    Ok(())
}
```

If strangers can send you maps, ask `map.is_extreme()` before you rate one.

### Accuracy

Every value was compared with the game itself, osu! 2026.1204.0, without any rounding:

| | Compared | Different |
|---|---|---|
| stars, their parts, pp and its parts: 254 real maps and many random ones, with all kinds of mods | 141,291 values | 0 |
| scores from before lazer: points, bonus and multipliers | 2,564 maps with mods | 0 |
| notes in every mode, and hit windows | 1,962 maps with mods | 0 |
| maps that were read, written and read again | 254 real maps | 0 |

Another 238,143 maps were broken on purpose. None of them made ParseCore panic or hang. A smaller part of all this runs
with `cargo test`, on made-up maps, because real ones belong to their mappers.

`pow`, `sin` and the like come from the operating system, and Linux and macOS round a few of them differently than
Windows. There the last digits can differ, for the game as well as for ParseCore.

A map gives the same values no matter how the library is built. That isn't a given: compilers like to swap `0.125^x`
for a faster formula that rounds differently.

### Speed

Compared with our first Rust version, the average of 162 to 240 real maps, reading the file included:

| | Before | Now | | Memory before | Memory now |
|---|---|---|---|---|---|
| read | 1.83 ms | 0.29 ms | 6x | 6.6 MB | 0.8 MB |
| osu! | 4.67 ms | 1.15 ms | 4x | 11.5 MB | 1.9 MB |
| taiko | 4.41 ms | 0.74 ms | 6x | 10.0 MB | 1.4 MB |
| catch | 3.96 ms | 0.40 ms | 10x | 8.6 MB | 1.0 MB |
| mania | 15.04 ms | 0.93 ms | 16x | 43.5 MB | 3.6 MB |

The memory is the most that one map needed. `cargo bench` measures a made-up map on your machine.

### Coming from Python or JS

| Python and JS | Rust |
|---|---|
| `LegacyBeatmapDecoder` | `Beatmap::from_path(path)` |
| converter, processor, `GetPlayableBeatmap`, `OsuDifficultyCalculator` | `map.difficulty(Mode::Osu, &mods)` |
| `ScoreInfo` and `HitResult` | `Score` and `Hits` |
| `OsuPerformanceCalculator` | `difficulty.performance(&score)` |
| `ModFactory` | `Mods::parse("HDDT", Mode::Osu)` |
| `LegacyBeatmapEncoder` | `map.to_text()` |

### What it doesn't do

Gameplay, skins and anything online. Storyboards are kept as text. Random and Target Practice are refused, because they
change the map by chance.

### Contributing

Please read [CONTRIBUTING.md](https://github.com/O-Lib/parsecore-rust/blob/master/CONTRIBUTING.md) first, and [CHANGELOG.md](https://github.com/O-Lib/parsecore-rust/blob/master/CHANGELOG.md) for what is new. To report a security issue, see [SECURITY.md](https://github.com/O-Lib/parsecore-rust/blob/master/SECURITY.md).

### Licence

MIT, see [LICENSE](https://github.com/O-Lib/parsecore-rust/blob/master/LICENSE). Formulas and constants come from osu!, see [THIRD_PARTY.md](https://github.com/O-Lib/parsecore-rust/blob/master/THIRD_PARTY.md). ParseCore is
not affiliated with ppy.

### Contributors

<!-- contributors:start -->
<!-- contributors:end -->

<div align="center">

<img src="https://raw.githubusercontent.com/catppuccin/catppuccin/main/assets/footers/gray0_ctp_on_line.svg?sanitize=true" />

<code>&copy; 2026 <a href="https://github.com/O-Lib">O!Lib Team</a></code>

</div>
