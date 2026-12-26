<!--
Please write the title as type(scope): subject, for example "fix(catch): correct the hyper dash timing".
Add an exclamation mark before the colon if existing code has to be changed after updating.
-->

### Summary

<!-- What does this pull request change, and why? To close an issue, add "Closes #" followed by its number. -->

### Type of change

- [ ] Bug fix
- [ ] New feature
- [ ] Algorithm update (osu! changed how it calculates a value)
- [ ] Performance
- [ ] Documentation
- [ ] Tests
- [ ] Maintenance (refactoring, CI, packaging)

### Changes

<!-- List the main changes. -->

-

### Accuracy

<!--
Which stars, pp or other values can change? How did you compare them with osu!, and on how many maps or scores?
Passing tests aren't enough here. Their expected values came from the game, so they can't show a mistake if they
were changed together with the code.

If no value can change, say so and explain why.
-->

### Testing

<!-- Describe what you tested beyond the commands in the checklist. Benchmarks and before/after values are welcome. -->

### Breaking changes

<!-- What stops working, and how do users update their code? -->

None

### Checklist

- [ ] `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass
- [ ] Values that already matched the game are unchanged, or the Accuracy section explains why they had to change
- [ ] Calculations keep their order and precision (`f32`, `pow_whole`, integer division, draw order, unstable sorts)
- [ ] Tests and documentation are up to date
- [ ] This adds no dependencies, `unsafe` code or real beatmaps
