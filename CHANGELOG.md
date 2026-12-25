# Changelog

## pp-dev

The stars and pp on this branch are the ones of osu!'s own `pp-dev` branch at commit a81848d82a. The game doesn't use them yet.

### Features
- **osu:** aim, speed, reading and Flashlight are rated in a new way. Spinners now count for aim, and speed has a separate part for stamina
- **taiko:** small corrections to how colour and rhythm changes are rated
- **catch:** repeated patterns are worth less, and the bonus for catches at the last moment starts earlier. Long maps only get a length bonus with Flashlight
- **mania:** hard parts count for as long as they really last, no longer in fixed sections of 400 ms

### Bug fixes
- **mods:** Difficulty Adjust with AR 10.5 gives the same stars as in osu!
- **mods:** Hidden gives the full Flashlight bonus even if only the approach circles fade
- **mods:** settings of Double Time, Half Time, Deflate and Magnetised are rounded like in osu!

## 1.0.0

We rebuilt ParseCore from scratch, with its own structure and a much smaller API.

### Features
- **beatmap:** read, change and write maps with one `Beatmap` type, and use `is_extreme` to recognise maps that would keep a server busy
- **pp:** get the stars in all four modes with `map.difficulty(mode, &mods)`, then rate as many scores as you like with `difficulty.pp(&score)`
- **scoring:** work out the combo breaks of scores from before lazer from their points
- **mods:** use every mod with its settings; Random and Target Practice return an error because they depend on chance

### Bug fixes
- **scoring:** count the last half turn of a spinner for old scores
- **taiko:** give strong drum rolls the same points and kiai bonus as the game
- **mania:** get the same last digit no matter how the library is built

### Performance
- compared with our first Rust version, osu! is 4 times as fast, taiko 6, catch 10 and mania 16, with a sixth to a twelfth of the memory
- on top of that, reading a map is now 3 to 4 times as fast, because slider curves are only worked out when they are needed, and only as far as they go
