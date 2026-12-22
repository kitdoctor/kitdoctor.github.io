# Contributing to KitDoctor

## Report a problem

Open an issue with the KitDoctor version and build, your operating system and architecture, and the steps that reproduce it. Include your drum module, game and MIDI routing if relevant. Tell us what you expected and what you saw. A reproduction using **Try demo** is especially helpful.

Public issues, forks and pull requests are visible to anyone. Remove names, email addresses, account IDs, serial numbers, file paths, machine identifiers and song metadata from examples. Crop screenshots and trim logs. Share only files you have permission to distribute.

## Propose a change

1. Review the [attribution and origin terms](NOTICE). Fork the project and create a branch from `main`. Choose your commit name and private commit email before you commit.
2. Follow the [build instructions](README.md#development). Add a focused test for a bug fix. Keep recordings and charts synthetic. For UI changes, check both themes and the compact window.
3. Run `cargo fmt --check`, `cargo test --locked` and `cargo clippy --locked --all-targets --no-deps -- -D warnings`.
4. Keep `ci/source.txt` in sync with tracked files and check the list for personal or unrelated material. Changes to dependencies may require [new license notices](pages/README.md).
5. Open a pull request with a short explanation of the change, how you tested it, and any platform limitations. Submit only code you may contribute under GPL-3.0-only with the terms in NOTICE.

The project owner reviews and merges pull requests. Checks for proposed changes run without release permissions. Only the upstream main branch publishes downloads.
