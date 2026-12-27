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

> [!NOTE]
> You are on the `pp-dev` branch. Its stars and pp are the ones of osu!'s own
> [`pp-dev` branch](https://github.com/ppy/osu/tree/pp-dev) at commit `f83e358ee2`, which the game doesn't use yet. For
> the stars and pp that players get today, use
> [`master`](https://github.com/O-Lib/parsecore-rust/tree/master).

<p align="center">
  <picture align="center">
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/O-Lib/parsecore-rust/master/assets/speed-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/O-Lib/parsecore-rust/master/assets/speed-light.svg">
    <img alt="Bar chart: ParseCore-Rust takes 1.2 ms, osu! 6.1 ms, ParseCore-JS 13.7 ms and ParseCore for Python 468 ms." src="https://raw.githubusercontent.com/O-Lib/parsecore-rust/master/assets/speed-light.svg">
  </picture>
</p>

<p align="center">
  <i>Reading an osu! map with 1,000 objects and calculating its stars and pp.</i>
</p>

### Overview

ParseCore-Rust reads and writes `.osu` beatmaps and calculates star ratings and performance points for all four game
modes: osu!, taiko, catch and mania, including converts and the full mod system.

The values are **bit for bit identical** to the ones of that branch. The library can do what
[ParseCore for Python](https://github.com/O-Lib/parsecore) and
[ParseCore-JS](https://github.com/O-Lib/parsecore-js) can do, but we designed it from scratch: a map is one type, and you
get its stars with one call.

### Features

* Get stars and pp in all four modes, with every mod and its settings. osu! maps work in the other modes too.
* Show pp while someone is playing, or draw a graph of how hard a map is.
* Rate old and new scores. For scores from before lazer, ParseCore works out from the points how often the combo broke.
* Read files with broken lines, and spot maps that are built to keep a server busy.
* Most maps take about a millisecond. ParseCore is about 7,100 lines of code, with no dependencies and no `unsafe`.

### Installation

ParseCore needs Rust 1.88 or newer. To use this branch:

```bash
cargo add --git https://github.com/O-Lib/parsecore-rust --branch pp-dev
```

The releases on crates.io have the stars and pp of today's game:

```bash
cargo add parsecore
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

To try it without writing code, run `cargo run --release --example pp -- map.osu HDDT`.

For another mode, pass a different `Mode`. You only need to work out the difficulty once, then you can rate as many
scores with it as you like.

#### Live pp

To show pp while someone is still playing, use `gradual`. It rates the map one object at a time:

```rust,no_run
use parsecore::{Beatmap, Mode, Mods, Score};

fn show(map: &Beatmap, hits_so_far: &Score) -> Result<(), parsecore::Error> {
    let mut gradual = map.gradual(Mode::Osu, &Mods::none())?;
    if let Some(first) = gradual.next() {
        println!("{} stars after the first object", first.difficulty.stars());
    }
    // Skip 99 objects and go straight to the 101st.
    if let Some(moment) = gradual.nth(99) {
        println!("{} pp at {} ms", moment.difficulty.pp(hits_so_far), moment.time);
    }
    Ok(())
}
```

Every moment you ask for adds up the whole map so far, which takes time. If you don't need the values after every object,
skip some with `nth`.

#### Graphs

`strains` gives you the difficulty of every note, separately for aim, speed and the other skills. Call `bars` with the
number of bars you want to draw:

```rust,no_run
use parsecore::{Beatmap, Mode, Mods};

fn draw(map: &Beatmap) -> Result<(), parsecore::Error> {
    let strains = map.strains(Mode::Osu, &Mods::none())?;
    for (skill, heights) in strains.bars(100).skills {
        println!("{skill:?}: {heights:?}");
    }
    Ok(())
}
```

The skills use different scales, so you can't compare an aim bar with a speed bar.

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

If strangers can send you maps, check `map.is_extreme()` before you rate one.

### Accuracy

We built osu!'s `pp-dev` branch and compared our stars and pp with it, without any rounding. Everything else hasn't
changed since osu! 2026.1204.0, so we compared it with that version:

| | Compared | Different |
|---|---|---|
| stars, their parts, pp and its parts: thousands of made-up maps, with all kinds of mods | 4.5 million values | 0, except for Hidden with Freeze Frame |
| stars and pp partway through a map, and the strain of every note: made-up maps with all kinds of mods | over 17 million values | 0, except for the second object and Hidden with Freeze Frame |
| scores from before lazer: points, bonus and multipliers | 2,564 maps with mods | 0 |
| notes in every mode, and hit windows | 1,962 maps with mods | 0 |
| maps that were read, written and read again | 254 real maps | 0 |

On most mania maps and a few osu! maps, osu! shows 0 stars after the second object, because its live pp still remembers
the empty strain from the first one. ParseCore shows the stars that osu! gives a map with just those two objects.

With Hidden and Freeze Frame together, osu! can give two slightly different values, depending on which mod comes first in
the list. ParseCore always gives the ones for Freeze Frame first.

We also broke another 355,283 maps on purpose, and none of them made ParseCore panic or hang. `cargo test` checks a
smaller part of all this. It uses made-up maps, because the real ones belong to their mappers.

`pow`, `sin` and similar functions come from the operating system. Linux and macOS round a few of them differently than
Windows, so the last digits can differ there, in the game as well as in ParseCore.

The values don't depend on how you build the library. Compilers like to swap `0.125^x` for a faster formula that rounds
differently, so ParseCore stops them from doing that.

### Speed

We gave osu! and our three libraries the same made-up maps with 1,000 objects, one for each mode. Each of them had to read
the file and calculate the stars and the pp of a perfect score. All four got the same values:

| | Rust | osu! (C#) | JS | Python |
|---|---|---|---|---|
| osu! | 1.2 ms | 6.1 ms | 13.7 ms | 468 ms |
| taiko | 0.6 ms | 4.4 ms | 8.2 ms | 202 ms |
| catch | 0.5 ms | 5.6 ms | 11.1 ms | 362 ms |
| mania | 0.3 ms | 1.7 ms | 3.7 ms | 77 ms |

The times are medians after a warm-up, measured on the same PC with osu! 2026.1204.0 on .NET 10, Node.js 24.22 and
Python 3.13.

We also compared ParseCore-Rust with our first Rust version, on 162 to 240 real maps. These times are averages and include
reading the file too:

| | Before | Now | | Memory before | Memory now |
|---|---|---|---|---|---|
| read | 1.83 ms | 0.29 ms | 6x | 6.6 MB | 0.8 MB |
| osu! | 4.67 ms | 1.15 ms | 4x | 11.5 MB | 1.9 MB |
| taiko | 4.41 ms | 0.74 ms | 6x | 10.0 MB | 1.4 MB |
| catch | 3.96 ms | 0.40 ms | 10x | 8.6 MB | 1.0 MB |
| mania | 15.04 ms | 0.93 ms | 16x | 43.5 MB | 3.6 MB |

Memory is the most that any one map needed. Run `cargo bench` to measure a made-up map on your own machine.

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

ParseCore doesn't handle gameplay, skins or anything online, and it only keeps storyboards as text. The mods Random and
Target Practice return an error, because they change the map at random.

### Contributing

Please read [CONTRIBUTING.md](https://github.com/O-Lib/parsecore-rust/blob/master/CONTRIBUTING.md) first. You can see what's new in [CHANGELOG.md](https://github.com/O-Lib/parsecore-rust/blob/master/CHANGELOG.md). To report a security issue, see [SECURITY.md](https://github.com/O-Lib/parsecore-rust/blob/master/SECURITY.md).

### Licence

MIT, see [LICENSE](https://github.com/O-Lib/parsecore-rust/blob/master/LICENSE). The formulas and constants come from osu!, see [THIRD_PARTY.md](https://github.com/O-Lib/parsecore-rust/blob/master/THIRD_PARTY.md). ParseCore is
not affiliated with ppy.

### Contributors

<!-- contributors:start -->
<!-- contributors:end -->

<div align="center">

<img src="https://raw.githubusercontent.com/catppuccin/catppuccin/main/assets/footers/gray0_ctp_on_line.svg?sanitize=true" />

<code>&copy; 2026 <a href="https://github.com/O-Lib">O!Lib Team</a></code>

</div>
