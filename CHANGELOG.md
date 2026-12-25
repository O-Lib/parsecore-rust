# Changelog

## Unreleased

### Features
- **pp:** show live pp during a play with `map.gradual(mode, &mods)`, which gives you the stars and pp after every object
- **pp:** draw strain graphs with `map.strains(mode, &mods)`, which gives you the strain of every note; `bars` cuts it down to the number of bars you need

### Performance
- osu! takes about 10% less time and taiko about 5%, measured on made-up maps; the values stay the same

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
