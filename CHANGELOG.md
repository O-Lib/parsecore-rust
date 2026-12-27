# Changelog

## pp-dev

The stars and pp on this branch are the ones of osu!'s own `pp-dev` branch at commit f83e358ee2. The game doesn't use them yet.

### Features
- **osu:** aim, speed, reading and Flashlight are rated in a new way. Spinners now count for aim, and speed has a separate part for stamina
- **osu:** the aim bonus for long maps is part of the stars now. Before, only the pp had it
- **osu:** very high approach rates count as hard to read on slow parts too
- **osu:** notes that can be hit with a double tap are recognised in a new way
- **osu:** star ratings are 2.5% lower than the pp formula would give. The pp stay the same
- **taiko:** small corrections to how colour and rhythm changes are rated
- **catch:** repeated patterns are worth less, and the bonus for catches at the last moment starts earlier. Long maps only get a length bonus with Flashlight
- **mania:** hard parts count for as long as they really last, no longer in fixed sections of 400 ms
- **pp:** live pp and strain graphs use the new ratings too

### Bug fixes
- **mods:** Difficulty Adjust with AR 10.5 gives the same stars as in osu!
- **mods:** Hidden gives the full Flashlight bonus even if only the approach circles fade
- **mods:** settings of Double Time, Half Time, Deflate and Magnetised are rounded like in osu!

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
