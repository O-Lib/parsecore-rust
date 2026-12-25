# Changelog

## 1.0.0

Built anew, with its own structure and a much smaller API.

### Features
- **beatmap:** one `Beatmap` for reading, changing and writing; `is_extreme` recognises maps that would keep a server busy
- **pp:** `map.difficulty(mode, &mods)` for the stars in all four modes, `difficulty.pp(&score)` for any number of scores
- **scoring:** combo breaks of scores from before lazer are found by their points
- **mods:** every mod with its settings, and an error for the ones that depend on chance

### Bug fixes
- **scoring:** the last half turn of a spinner counts for old scores
- **taiko:** strong drum rolls give the points and the kiai bonus of the game
- **mania:** the last digit no longer depends on how the library is built

### Performance
- 4 times as fast for osu!, 6 for taiko, 10 for catch and 16 for mania, with about a tenth to a sixth of the memory
- reading a map is 3 to 4 times as fast again: slider curves are only worked out when they are needed, and only as far as they go
