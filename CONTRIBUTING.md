# Contributing to ParseCore

Thanks for taking the time! This project follows a [Code of Conduct](CODE_OF_CONDUCT.md).

### Keep the values exact

ParseCore gives the same values as the game, to the last bit. Every change has to keep it that way.

* Don't tidy up the arithmetic. `a * b + c`, `x * x * x` and `f32` are written like that on purpose, and a nicer formula
  gives a different number.
* Use the helpers in `math.rs`. `pow` stops the compiler from choosing another formula, `pow_whole` multiplies out and
  `blend` rounds only once.
* Check your results against the game, not against what ParseCore said before. The files in `tests/values` came from the
  game. If a value there has to change, say in the pull request how you checked it.
* Write your own code. Read what the game does, then solve it in our own way. Don't translate its classes.
* Put our licence at the top of every `.rs` file, with the same text as in the other files.
* Give every function, type and public field a short line of documentation that says what it is for.

### Where things are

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
  gradual.rs   live pp and strain graphs
tests/
  made_up/     makes maps, so that no real one has to be here
  values/      what the game says about them
  values.rs    stars, pp, old points, notes and hit windows against the game
  maps.rs      reading and writing
  mods.rs, modes.rs, scores.rs
  safety.rs    broken files on purpose
  gradual.rs   live pp and strain graphs
examples/      a small command for the stars of a map
benches/       how fast it is: `cargo bench`
```

### Checking your work

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The tests compare every digit on Windows and allow for tiny differences elsewhere, because every system has its own `pow`.
Please never add real maps, because they belong to their mappers.

### Reporting a wrong value

Tell us the map, the mode, the mods, what ParseCore says and what the game says. We also need your version and operating
system. Other calculators are often behind the game, so please compare with the game itself.

### Pull requests

Titles follow [Conventional Commits](https://www.conventionalcommits.org/), like `fix(catch): ...`. The scopes are
`beatmap`, `osu`, `taiko`, `catch`, `mania`, `mods`, `pp`, `scoring`, `readme`, `docs`, `ci` and `packaging`. We
don't accept new dependencies or `unsafe`.

<div align="center">

<img src="https://raw.githubusercontent.com/catppuccin/catppuccin/main/assets/footers/gray0_ctp_on_line.svg?sanitize=true" />

<code>&copy; 2026 <a href="https://github.com/O-Lib">O!Lib Team</a></code>

</div>
