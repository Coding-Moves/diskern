# Diskern

Diskern is an MIT-licensed [Coding Moves Open Source](https://codingmoves.com/open-source/) project. Its source, releases, development guide and contribution instructions are public.

[![CI](https://github.com/Coding-Moves/diskern/actions/workflows/ci.yml/badge.svg)](https://github.com/Coding-Moves/diskern/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Understand your disk before you clean it.**

Diskern is an open-source desktop disk analyzer for Windows and Linux. It
scans read-only, explains the local evidence behind each finding, and lets you
move selected files to reviewable quarantine instead of deleting them outright.
See the [Coding Moves project page](https://codingmoves.com/open-source/diskern/)
for a concise project overview.

## Download

Get Diskern from the [download page](https://coding-moves.github.io/diskern/)
or the [latest GitHub release](https://github.com/Coding-Moves/diskern/releases/latest).

For this release:

- [Windows `.msi`](https://github.com/Coding-Moves/diskern/releases/download/v0.3.0/Diskern_0.3.0_x64_en-US.msi)
- [Windows `.exe`](https://github.com/Coding-Moves/diskern/releases/download/v0.3.0/Diskern_0.3.0_x64-setup.exe)
- [Debian/Ubuntu `.deb`](https://github.com/Coding-Moves/diskern/releases/download/v0.3.0/Diskern_0.3.0_amd64.deb)
- [Fedora/RHEL `.rpm`](https://github.com/Coding-Moves/diskern/releases/download/v0.3.0/Diskern-0.3.0-1.x86_64.rpm)
- [Linux AppImage](https://github.com/Coding-Moves/diskern/releases/download/v0.3.0/Diskern_0.3.0_amd64.AppImage)

Existing desktop installs check the signed updater manifest at
[`latest.json`](https://github.com/Coding-Moves/diskern/releases/latest/download/latest.json).

New to Diskern? Follow the [safe first-run guide](docs/FIRST-RUN.md) before
acting on a finding. It explains what the verdicts mean, how to review a move,
and how to restore a quarantined file.

![diskern scan grouping findings by verdict, each with the rule that matched and the evidence behind it](docs/images/cli-scan.png)

Findings are grouped by verdict, and every row carries the rule that
matched it. `0 B` on the risky rows is deliberate: bytes on files nothing
will offer to move don't count toward the reclaimable total.

## Principles (non-negotiable)

1. **Read-only by default.** Scanning never modifies anything.
2. **Never hard-deletes.** Actions move files to a reviewable quarantine;
   purging quarantine is a separate, explicit user step.
3. **Rules decide, AI narrates.** Safety verdicts come from a deterministic,
   auditable rules database and local evidence — never from a model or a
   network call. The optional AI layer only explains, in plain language,
   what the engine already found.
4. **Evidence over confidence.** Every finding shows *why* ("matched rule
   chrome-cache", "referenced by 3 projects"), not just a percentage.

## Layout

```
crates/diskern-core   engine: scanner, dedup (BLAKE3), rules, risk, graph, quarantine
crates/diskern-cli    `diskern scan <dir>` — the engine from the terminal
app/                  Tauri v2 desktop app (React frontend)
site/                 landing page (GitHub Pages)
docs/                 architecture and release docs
```

Project docs live in [docs/](docs/README.md) — [running
locally](docs/DEVELOPMENT.md), architecture, the [rules
database](docs/RULES.md), an [FAQ](docs/FAQ.md), and release
instructions. New users should begin with the [safe first-run
guide](docs/FIRST-RUN.md). Each section has its own README:
[core](crates/diskern-core/README.md) ·
[cli](crates/diskern-cli/README.md) ·
[app](app/README.md) ·
[site](site/README.md)

## Development

```sh
# Engine + CLI — no GUI dependencies needed
cargo test -p diskern-core -p diskern-cli
cargo run -p diskern-cli -- scan ~/Downloads

# Desktop app
cd app && npm install && npm run tauri dev
```

[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) has the full setup: what to
install per platform, how to run what CI runs, and what the build
failures mean.

## Releasing

See [docs/RELEASING.md](docs/RELEASING.md). Short version: set the two
updater-key secrets once, then `git tag vX.Y.Z && git push --tags`.

## Contributing
Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) for
setup and guidelines, and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
for how the pieces fit together.

Looking for somewhere to start? Issues are labelled by difficulty:
[`level: beginner`](https://github.com/Coding-Moves/diskern/issues?q=is%3Aopen+label%3A%22level%3A+beginner%22)
is scoped to a single file with the reasoning worked out, and teaching
Diskern about a cache on your platform is a
[rules change](docs/RULES.md) that needs no Rust at all.

## License

[MIT](LICENSE). Unless you explicitly state otherwise, any contribution
you intentionally submit for inclusion in this work shall be licensed as
MIT, without any additional terms or conditions. 

