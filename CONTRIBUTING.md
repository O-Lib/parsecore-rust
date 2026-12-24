# Contributing to ParseCore

Thank you for taking the time! This project follows a [Code of Conduct](CODE_OF_CONDUCT.md).

## The one rule that matters

The values are the ones of the game, to the last bit. Every change has to keep it that way.

* **Don't tidy the arithmetic.** `a * b + c`, `x * x * x` and `f32` are written like that on purpose. A nicer formula is
  a different number.
* **Use the helpers in `math.rs`.** `pow` stops the compiler from choosing another formula, `pow_whole` multiplies out,
  `blend` rounds only once.
* **Compare with the game, not with the last answer.** The files in `tests/values` came from the game. If a value there has to
  change, say in the pull request how you checked it.
* **Write it yourself.** Read what the game does, then solve it in our own way. Don't translate its classes.
* **Start every `.rs` file with our licence,** the same text as in the other files.
* **Say what it is for.** Every function, type and public field has a short line of documentation.

## Where things are

```
src/
  map/         reading, writing, timing
  osu/         one folder per mode: its notes, what is measured
  taiko/       between them, the skills and pp
  catch/
  mania/
  mods.rs      all mods, their settings and what they change
  path.rs      the curves of sliders
  slider.rs    ticks and repeats
  skill.rs     strain that fades, and how its peaks are added up
  classic.rs   points from before lazer
  math.rs      everything that has to round like the game
  result.rs    one type for all modes
tests/
  made_up/     makes maps, so that no real one has to be here
  values/      what the game says about them
  values.rs    stars, pp, old points, notes and hit windows against the game
  maps.rs      reading and writing
  mods.rs, modes.rs, scores.rs
  safety.rs    broken files on purpose
examples/      a small command for the stars of a map
benches/       how fast it is: `cargo bench`
```

## Checking your work

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The tests compare every digit on Windows and allow for tiny differences elsewhere, because every system brings its own
`pow`. Please never add real maps: they belong to their mappers.

## Reporting a wrong value

Name the map, the mode, the mods, what ParseCore says and what the game says, and your version and operating system.
Other calculators often lag behind the game, so please compare with the game itself.

## Pull requests

Titles follow [Conventional Commits](https://www.conventionalcommits.org/), like `fix(catch): ...`. The scopes are
`beatmap`, `osu`, `taiko`, `catch`, `mania`, `mods`, `pp`, `scoring`, `readme`, `docs`, `ci` and `packaging`. New
dependencies and `unsafe` aren't accepted.

<div align="center">

<img src="https://raw.githubusercontent.com/catppuccin/catppuccin/main/assets/footers/gray0_ctp_on_line.svg?sanitize=true" />

<code>&copy; 2026 <a href="https://github.com/O-Lib">O!Lib Team</a></code>

</div>
