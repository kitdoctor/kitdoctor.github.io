# KitDoctor

[![Build status](https://github.com/kitdoctor/kitdoctor.github.io/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/kitdoctor/kitdoctor.github.io/actions/workflows/release.yml) · [Source](https://github.com/kitdoctor/kitdoctor.github.io) · [Issues](https://github.com/kitdoctor/kitdoctor.github.io/issues) · [Releases](https://github.com/kitdoctor/kitdoctor.github.io/releases)

[Downloads](https://kitdoctor.github.io/#downloads) · [Windows](https://github.com/kitdoctor/kitdoctor.github.io/releases/latest/download/KitDoctor-windows.zip) · [macOS](https://github.com/kitdoctor/kitdoctor.github.io/releases/latest/download/KitDoctor-macos.zip) · [Linux](https://github.com/kitdoctor/kitdoctor.github.io/releases/latest/download/KitDoctor-linux.tar.gz) · [Quick start](QUICKSTART.md) · [Privacy](PRIVACY.md) · [Contribute](CONTRIBUTING.md)

KitDoctor helps electronic drummers work out why a combo broke. It captures incoming MIDI, flags possible trigger problems and compares a take with the drum notes in a song. It runs locally. No account, game integration or network connection is needed to analyze a recording.

KitDoctor is free software under the [GNU General Public License version 3](LICENSE) with [project attribution terms](NOTICE). [Download the source ZIP for the latest build](https://github.com/kitdoctor/kitdoctor.github.io/releases/latest/download/KitDoctor-source.zip) or browse this repository to see how MIDI capture, matching and packaging work. Public issues and pull requests are welcome. [Read the contribution guide](CONTRIBUTING.md) before posting logs or screenshots.

[Try the interactive demo](https://kitdoctor.github.io/#demo) in a desktop browser. Choose a gallery view, then **Demo** to explore the sample recording in the same Rust interface. No MIDI hardware or personal files are used. Closing the demo resets your changes. On small or touch-only screens you can browse the screenshots and downloads.

![KitDoctor live monitor with the built-in demo](https://kitdoctor.github.io/kit.png)

## First run

Extract the package for your operating system and open **KitDoctor**. See the [player guide](QUICKSTART.md) for system requirements and installation. Select **Try demo** to review a take without connecting a kit. The sample has an unbound crash edge, soft hits, possible retriggers, menu taps and three possible playing mistakes. **Exit demo** returns to your session. Only appearance preferences carry over.

1. In **Live monitor**, select the physical MIDI input and choose **Connect**. Strike each pad, rim, cymbal edge and bell. Try the hi-hat open and closed.
2. In **Bindings**, match the MIDI notes to your game lanes. In **Settings**, set your brand, velocity threshold and trigger detection limits. You can change the theme in the sidebar or reduce motion in Settings.
3. Press **Record**, play a groove and press **Stop**. Open **Results** for suggested fixes or zoom into **Timeline**. Change one setting on the module or in the game, then repeat the test.
4. **Save recording** keeps the full take as JSON. **Export** copies a report or saves text or CSV for the analyzed range. Review a report before sharing it, since it can include the device name, note labels and raw hits.

If the game already has exclusive access to the kit and accepts virtual MIDI, create a virtual port using loopMIDI on Windows, IAC Driver on Mac, or a virtual ALSA port on Linux. Choose the physical module as input and the virtual port under **MIDI thru** in KitDoctor. Connect, then choose the virtual port in the game. See the [player guide](QUICKSTART.md) for more detail.

## Import drum bindings

KitDoctor suggests lanes as you play. If you already mapped the kit in a game, **Bindings → Import bindings** looks for saved profiles on your computer. Choose a layout and review the changes before applying. For example, if you play your crash as blue, KitDoctor can use that assignment when checking a song.

| Game | What you can import |
| --- | --- |
| YARG | Four- and five-lane MIDI bindings by player and device. Choose `profiles/bindings.json` if the profile is elsewhere. |
| Clone Hero | A device file from `MIDI Profiles`. The filename may have no extension. |
| Phase Shift | Drum devices in `settings/midi_profiles.ini` in the game folder. |
| Stage Tour | An eight-note starting layout for Steam and Xbox on PC. Also reads supported MIDI entries in [StageTourDrumMapper](https://github.com/swiiftex/StageTourDrumMapper) profiles and [StageTourRebinding](https://github.com/CryingLaughing/StageTourRebinding) `Schemes.json`. Native custom bindings from game saves are unsupported. |

You can keep your existing thresholds. **Apply bindings** updates only the listed notes in KitDoctor. It leaves game files, custom labels and song timing alone. **Undo import** is available for the last import in the current session. See the [player guide](QUICKSTART.md#import-a-drum-profile) for details.

## Game compatibility and timing

Live diagnostics work with any kit your computer exposes as a MIDI input. Controllers that appear only as gamepads need another way to send MIDI. This distinction applies to Stage Tour, Clone Hero, YARG and other games. KitDoctor does not read a game’s internal song files, calibration or score.

**Song check** requires the same arrangement in a supported `.chart`, `.mid` or `.midi` file with a drum part. Match the difficulty, speed, double kick and Pro drums settings. Turn Pro drums off when toms and cymbals share the same color lane, as with the four pads and kick in the [Stage Tour FAQ](https://stagetour.com/pages/faq/).

| Game | Initial early / late limits | How to use them |
| --- | --- | --- |
| YARG | 70 / 70 ms | The [default drum preset](https://github.com/YARC-Official/YARG.Core/blob/master/YARG.Core/Game/Presets/EnginePreset.Instruments.cs#L157-L172) uses a 140 ms total window with [equal front and back halves](https://github.com/YARC-Official/YARG.Core/blob/master/YARG.Core/Engine/HitWindowSettings.cs#L120-L140). Check custom engine settings. |
| Clone Hero | 70 / 70 ms | Editable starting estimate. The [game’s modifiers](https://wiki.clonehero.net/books/clone-hero-manual/page/song-modifiers) can shrink the window. This is not a verified fixed drum limit. |
| Stage Tour | 70 / 70 ms | Estimate based on the [reported outer Judgements drum band](https://gamerblurb.com/articles/stage-tour-best-calibration-settings-audio-and-video). Other modes may differ. |
| Custom | 80 / 80 ms | Use for other games and practice. Older saved preferences supply the initial value when available. |

Change **Early** and **Late** independently from 10 to 250 ms. Each game remembers its own limits. **Reset timing** removes its override. The selector changes timing only. Always verify bindings, difficulty and drum mode separately.

### What the results mean

- **Alignment** uses the chart’s tempo changes and song speed. It samples bound strokes above the velocity threshold to find a common time offset, then refines the estimate with nearby notes. Steady latency or a consistent playing delay can be absorbed into the offset. Treat differences as relative to the aligned chart.
- **Range** starts at the first playable drum note minus the early limit and ends at the last plus the late limit, clipped to the recording. Use **Edit range** to isolate one take before alignment. Repeating patterns can produce more than one plausible alignment. Use the timeline to confirm the match. **Reset to auto** removes the cut. A successful comparison also limits Results and exported hits to that range. Removing the chart restores the entire take.
- **Matching** preserves stroke order on each lane. Overlapping windows favor the most valid matches, then clean triggers and smaller timing errors. A hit exactly on the limit counts. A 90 ms late snare against a 70 ms late limit falls 20 ms outside the window. The CSV field `chart_delta_ms` is negative for early, positive for late, and empty when no same-lane timing was assigned.
- **Possible mistake** covers wrong lanes, clean extras and nearby timing misses. For an unmatched note the timing check extends by up to one more window on each side, capped at 100 extra ms. Each stroke can explain at most one note. Timing misses appear in the missed count only. A completely absent stroke stays unresolved because a dropped trigger and an unplayed note can look identical.
- **Hardware clues** include same-note retriggers (35 ms by default), two zones firing together (15 ms), and weak neighboring hits after a stronger strike (25 ms, up to 45% velocity by default). Soft or unbound hits are listed separately. All findings are estimates.

## Development

The app uses Rust, eframe/egui, midir and midly. Use [Rust](https://rustup.rs/) 1.100.1 and your platform linker. Windows needs a Rust-compatible C toolchain, Mac needs Xcode command line tools and Linux needs pkg-config, ALSA, libwayland and libxkbcommon development packages. Run these commands from the folder containing `Cargo.toml`.

```powershell
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets --no-deps -- -D warnings
cargo build --release --locked
```

On Windows, run `.\target\release\KitDoctor.exe --demo --tab=song`. On macOS and Linux, run `./target/release/KitDoctor --demo --tab=song`. Substitute `--smoke-test` for the demo flags to render a frame, check the built-in recording, alignment and export, and exit automatically.

The optional `--compact` flag starts at 900 × 600. You can also pass a recording and chart as file paths. See the [player guide](QUICKSTART.md) for preference locations. Demo files are embedded at build time, so keep the `demo` folder with the source.

Run `cargo test --release --locked long_song_timing -- --ignored --nocapture` for the synthetic 5,000-note benchmark. It asserts every note was matched and prints the median of seven runs. This excludes startup, file parsing and MIDI hardware latency.

| Source | Responsibility |
| --- | --- |
| `src/app.rs`, `src/app/`, `src/design.rs`, `src/design/` | Session state, navigation, native widgets, theme, kit and timeline rendering |
| `src/profiles.rs`, `src/profiles/` | Local discovery, game profile readers and reversible imports |
| `src/midi_in.rs`, `src/model.rs`, `src/drummap.rs` | Capture, MIDI forwarding, preferences and note mappings |
| `src/analysis.rs`, `src/report.rs` | Trigger findings, text reports and CSV |
| `src/chart.rs`, `src/chart/scoring.rs` | Tempo maps, chart parsing, alignment, range selection and hit assignment |

## Automated releases

Changes to `main` go through a pull request and must pass the required checks. [GitHub Actions](.github/workflows/release.yml) runs the test suite and launches KitDoctor on Windows and Linux. Linux runners also cross-compile the Intel and Apple silicon versions, combine them into one Mac app and verify the signed package. CI does not launch the app on macOS. The browser build compiles the shared UI to WebAssembly with only the sample session. A headless browser renders the homepage screenshots and checks that mobile and desktop visitors can reach the downloads. Each merge into `main` publishes the clients, source and checksums to GitHub Releases and updates the website. See the [release guide](pages/README.md).

The [download page](https://kitdoctor.github.io/#source) links to the exact revision and build pipeline. Compare your archive with [SHA256SUMS](https://github.com/kitdoctor/kitdoctor.github.io/releases/latest/download/SHA256SUMS) to check that its bytes match the published download. Inspect the code and build locally if you prefer to run your own copy.

## License

Copyright © KitDoctor contributors

https://kitdoctor.github.io/

You may use, modify and redistribute KitDoctor under [GPL-3.0-only](LICENSE) with the [section 7 attribution and origin terms](NOTICE). When sharing a copy, keep the original project credit and URL in the accompanying notices. Clearly identify any changes and their date. KitDoctor comes without warranty. See [THIRD_PARTY.txt](THIRD_PARTY.txt) for bundled dependency and font notices.
