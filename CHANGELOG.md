# Changelog

## pp-dev

The stars and pp on this branch are the ones of osu!'s own `pp-dev` branch at commit a81848d82a. The game doesn't use them yet.

### Features
- **osu:** aim, speed, reading and Flashlight are rated in a new way. Spinners now count for aim, and speed has a separate part for stamina
- **taiko:** small corrections to how colour and rhythm changes are rated
- **catch:** repeated patterns are worth less, and the bonus for catches at the last moment starts earlier. Long maps only get a length bonus with Flashlight
- **mania:** hard parts count for as long as they really last, no longer in fixed sections of 400 ms
- **pp:** live pp and strain graphs use the new ratings too

### Bug fixes
- **mods:** Difficulty Adjust with AR 10.5 gives the same stars as in osu!
- **mods:** Hidden gives the full Flashlight bonus even if only the approach circles fade
- **mods:** settings of Double Time, Half Time, Deflate and Magnetised are rounded like in osu!

### Performance
- osu! takes about 35% less time on this branch and needs about 55% less memory, with the same values as before
- taiko takes about 20% less time, and catch needs about 40% less memory

## Unreleased

### Features
- **pp:** show pp while someone is still playing: `map.gradual(mode, &mods)` gives you the stars and pp after every object
- **pp:** draw strain graphs: `map.strains(mode, &mods)` gives you the strain of every note, and `bars` cuts that down to as many bars as you want to draw

### Performance
- osu! takes about 40% less time and 55% less memory, with the same values as before
- taiko takes about 20% less time, catch and mania a little less
- catch needs about 35% less memory
- reading a map needs about 45% less memory, which helps every mode
- a map only keeps the lines of its sliders once you rate it a second time, so rating it with many mods stays fast

We measured this on made-up maps with about 1,000 objects.

## 1.0.0

We rebuilt ParseCore from scratch. It has its own structure now, and a much smaller API.

### Features
- **beatmap:** read, change and write maps with one `Beatmap` type, and use `is_extreme` to recognise maps that would keep a server busy
- **pp:** get the stars in all four modes with `map.difficulty(mode, &mods)`, then rate as many scores as you like with `difficulty.pp(&score)`
- **scoring:** work out the combo breaks of scores from before lazer from their points
- **mods:** use every mod with its settings; Random and Target Practice return an error, because they change the map at random

### Bug fixes
- **scoring:** count the last half turn of a spinner for old scores
- **taiko:** give strong drum rolls the same points and kiai bonus as the game
- **mania:** get the same last digit no matter how the library is built

### Performance
- osu! is 4 times as fast as in our first Rust version, taiko 6, catch 10 and mania 16, with a sixth to a twelfth of the memory
- on top of that, reading a map is 3 to 4 times as fast, because ParseCore only works out slider curves when it needs them, and only as far as they go
