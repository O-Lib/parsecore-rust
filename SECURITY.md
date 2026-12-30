<div align="center">

## Security Policy

**If you found a vulnerability, please tell us privately first. Thank you!**

</div>

### Supported versions

Security fixes go to the latest stable release. If you're on an older version,
please update before reporting, because the issue may already be fixed.

### Reporting a vulnerability

Please don't open a public GitHub issue for a security vulnerability.

Send a report to [security@o-lib.dev](mailto:security@o-lib.dev) with the subject
line:

```
[parsecore-rust] Security Vulnerability Report
```

Please include:

* The affected versions (`cargo tree -p parsecore`).
* Steps to reproduce. For a parser issue, attach the crafted `.osu` file.
* What it can cause (a panic, resource exhaustion, and so on).
* A suggested fix, if you have one.

### What counts as a security issue

ParseCore reads untrusted `.osu` files, because bots and websites feed it maps
from their users. Security issues include:

* Crafted beatmap files that cause panics, hangs, or unbounded memory or CPU
  usage (decompression bombs, pathological object counts, malformed sections).
* Arithmetic that overflows or indexes out of bounds on input the decoder
  accepts.
* Ways to cause a denial of service while decoding or calculating.

If strangers can send you maps, limit the size of the files and check
`Beatmap::is_extreme` before rating one. A map with millions of slider ticks only
needs a few lines, and even the game itself gives up on those.

The crate has no dependencies and forbids `unsafe`, so memory safety bugs would
have to come from the compiler. Please still report a panic on untrusted input.
Programs that rate maps from their users can't catch one without unwinding.

### Response timeline

* We confirm that we got your report within 48 hours.
* We assess it within five business days.
* We release a fix within fourteen business days, depending on severity.

### Disclosure policy

We follow responsible disclosure. Once a fix is publicly available, we publish a
GitHub Security Advisory and, where it applies, a RustSec advisory. If you
want to be credited, we name you in the release notes.

<div align="center">

<img src="https://raw.githubusercontent.com/catppuccin/catppuccin/main/assets/footers/gray0_ctp_on_line.svg?sanitize=true" />

<code>&copy; 2026 <a href="https://github.com/O-Lib">O!Lib Team</a></code>

</div>
