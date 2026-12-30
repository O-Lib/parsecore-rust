# Changelog

## 1.0.1

The emails in 1.0.0 are on olib.dev, but our domain is o-lib.dev. The code hasn't changed, so all stars and pp are the
same as before.

### Bug fixes
- **security:** send reports to security@o-lib.dev; please don't use the address from 1.0.0
- **packaging:** the authors have their emails on o-lib.dev, and the homepage is https://o-lib.dev/rust/

## 1.0.0

This is the first public release of ParseCore for Rust. We rebuilt it from scratch, with its own structure and a much
smaller API. All values are bit for bit the same as in osu! 2026.1204.0.

### Features
- **beatmap:** read, change and write maps with one `Beatmap` type, and use `is_extreme` to recognise maps that would keep a server busy
- **pp:** get the stars in all four modes with `map.difficulty(mode, &mods)`, then rate as many scores as you like with `difficulty.pp(&score)`
- **pp:** use `map.gradual(mode, &mods)` to show pp while someone is still playing; you get the stars and pp after every object
- **pp:** use `map.strains(mode, &mods)` to draw a graph of how hard a map is; you get the strain of every note, and `bars` turns them into as many bars as you want
- **scoring:** for scores from before lazer, work out from the points how often the combo broke
- **mods:** use every mod with its settings; Random and Target Practice return an error, because they change the map at random

### Bug fixes
These were wrong in our first Rust version:

- **scoring:** count the last half turn of a spinner for old scores
- **taiko:** give strong drum rolls the same points and kiai bonus as the game
- **mania:** get the same last digit no matter how the library is built

### Performance
- on made-up maps with 1,000 objects, ParseCore is about 5 to 11 times as fast as osu! itself, depending on the mode
- compared with our first Rust version, osu! is 4 times as fast, taiko 6, catch 10 and mania 16, and they need a sixth to a twelfth of the memory
- ParseCore only works out slider curves when it needs them, and only as far as they go
- a map only keeps the lines of its sliders once you rate it a second time, so rating it with many mods stays fast
