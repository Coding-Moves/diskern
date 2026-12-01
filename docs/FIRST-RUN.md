# First run: understand a folder before you clean it

Diskern helps you inspect disk use without making a change during the scan.
Start with a folder where you expect regenerable files, such as Downloads or a
development project. Avoid treating a scan as a recommendation to remove
everything it lists.

## Desktop app

1. Download the installer for Windows or Linux from the
   [download page](https://coding-moves.github.io/diskern/). The page reads the
   latest published GitHub release and shows its release notes.
2. Open Diskern and choose **Choose a folder to scan**. The app reads that
   folder; cancelling or completing a scan does not move or delete files.
3. Wait for the final report before acting. Early rows are only a preview;
   quarantine controls remain unavailable until the engine has completed its
   checks.
4. Read the evidence under a finding. A `safe` item is one the rules identify
   as regenerable. A `review` item can be offered for quarantine but needs your
   judgment. `risky` and `protected` items are not offered for quarantine.
5. If you choose **Move to quarantine**, confirm the action. The file is moved
   to Diskern's quarantine area and is recorded so it can be restored later.
   Open the Quarantine section and use **Restore** if you change your mind.
6. Treat **Purge quarantine** as permanent. It is the only action that deletes
   files, and it removes only files listed in the quarantine manifest.

The app is designed to be cautious, but it is not a replacement for a backup.
Keep backups of important data, and use the evidence and your knowledge of the
folder before approving a move. Diskern also has a documented
[power-loss recovery limitation](QUARANTINE-RECOVERY.md): recovery for an
interruption between moving a file and recording it is a proposed design, not
yet a shipped guarantee.

## Command line

The CLI uses the same scanner and rules engine. From a source checkout with
Rust installed, scan a folder without changing it:

```sh
cargo run -p diskern-cli -- scan "$HOME/Downloads"
```

Use a small, known folder first. The report is grouped by verdict and prints
the rule and local evidence for every finding. To save the complete report for
later review, use a new output file:

```sh
cargo run -p diskern-cli -- scan "$HOME/Downloads" --json --output diskern-report.json
```

The CLI never quarantines or deletes files. See the
[CLI guide](../crates/diskern-cli/README.md) for filters, exclusions and JSON
output details.

## More help

- Read the [FAQ](FAQ.md) for privacy, verdict and platform questions.
- Read [how the rules work](RULES.md) if you need to understand a verdict in
  depth or want to contribute a rule.
- Follow [development setup](DEVELOPMENT.md) to build the desktop app or run
  the full test suite.
- Report a reproducible misclassification as an
  [issue](https://github.com/Coding-Moves/diskern/issues/new/choose). For a
  security problem, use the private path in [SECURITY.md](../SECURITY.md).
