# KitDoctor

KitDoctor checks the MIDI your electronic drums send to your computer. You can use it alongside Clone Hero, YARG, Stage Tour and other rhythm games, or on its own. Your kit must show up as a MIDI input. A gamepad-only controller needs a separate MIDI output or bridge. KitDoctor runs locally and leaves your game and drum module settings alone.

Get the current release from [kitdoctor.github.io](https://kitdoctor.github.io/). The [source code, build instructions and privacy notes](https://kitdoctor.github.io/#source) are available without an account. Compare your download with [SHA256SUMS](https://github.com/kitdoctor/kitdoctor.github.io/releases/latest/download/SHA256SUMS) before extracting it.

- **Windows x64** — Extract the ZIP and run **KitDoctor.exe**. This unsigned build may trigger a publisher warning.
- **macOS 12 or later** — Extract the universal ZIP and move **KitDoctor.app** to Applications. This works with Apple silicon and Intel architectures. The app has an ad hoc signature and is not notarized. macOS may block its first launch.
- **Linux x64** — Extract the archive with `tar -xzf KitDoctor-linux.tar.gz` and start `./KitDoctor/KitDoctor`. Use a desktop with glibc 2.36 or newer, ALSA sequencer access, OpenGL, X11 or Wayland, and a desktop portal for file dialogs.

## Try it without a kit

Select **Try demo** to watch a sample MIDI session. Use **View results** to explore a crash edge left unbound, soft hi-hat hits and possible double triggers. Open **Song check** to see three excluded menu and outro hits, an early snare, a wrong lane and an extra stroke. Select a timestamp to jump to the timeline. **Exit demo** returns to your session. Only appearance preferences carry over.

Clicking pads while disconnected previews their velocity meters. It does not play audio, emit MIDI or add hits to a recording.

## Record a test

1. In **Live monitor**, select your **MIDI input** and choose **Connect**. If your kit is missing, connect it, turn it on and select the refresh icon beside the input.
2. Play each pad, rim, cymbal bow, edge and bell. Try the hi-hat open and closed. **Notes** shows the distinct MIDI notes. **Messages** includes pedal and aftertouch data.
3. In **Bindings**, match each note to its actual in-game lane or choose **Unbound**. Check **These lanes match my game** when done. Newly discovered notes need review.
4. In **Settings**, choose your module brand and set the velocity threshold used by your game. Zero turns off the soft-hit check. You can override this threshold for individual notes in **Bindings**.
5. Choose **Record**, play for a minute, then **Stop**. Try soft strokes, loud strokes, fills and isolated kicks. Use **Save recording** to keep the take as JSON.
6. Review **Results** and open **Suggested fixes**. Adjust one setting on the kit or in the game and repeat the test. Flags are estimates. Fast intentional strokes can look like double triggers.

In **Results → Timeline**, drag to pan, scroll to zoom and hover over a hit for details. Tick height represents velocity. Yellow rings indicate possible gaps. Use **Export** to copy or save a report or export analyzed hits as CSV. Raw hits are optional in text reports. The saved JSON always contains the full original recording.

## Import a drum profile

If your kit already works, keep playing as usual. Import is optional. To reuse the lane assignments you made in a game, open **Bindings → Import bindings** outside the demo.

1. Pick a game. The number next to its name shows how many layouts KitDoctor found. Choose the player, device or layout you use. If it’s missing, select **Browse** and use the table below.
2. Compare the current and imported lanes. Arrows highlight changes. Clear **Import velocity thresholds** to keep your own soft-hit settings. YARG uses a MIDI velocity of 1 when no override is saved. Notes with conflicting assignments are skipped.
3. Choose **Apply bindings** or **Cancel**. Only the listed notes change. Play your pads, check the lanes and select **These lanes match my game**. To go back, choose **Undo import** before closing KitDoctor. Notes you edited after importing keep those edits.

| Game | Where to look |
| --- | --- |
| YARG | Open `bindings.json` or `profiles.json` in the same profiles folder. On Windows look under `%USERPROFILE%\AppData\LocalLow\YARC\YARG\release\profiles`. For nightly builds, look under `nightly`. Each MIDI device and drum mode appears separately. |
| Clone Hero | Open the device file in `Clone Hero/MIDI Profiles` under Documents on Windows. For portable installations, look in `PlayerData/MIDI Profiles`. Device files often have no extension. |
| Phase Shift | In the game folder, choose `settings/midi_profiles.ini`. This imports the lanes and keeps your velocity settings. |
| Stage Tour | Try the standard preset for Steam and Xbox on PC. If you use StageTourDrumMapper, choose its profile JSON. For StageTourRebinding, choose `Schemes.json`. Check native custom bindings by hand in **Bindings**. |

Import reads a snapshot. If you change the layout in your game later, import again to review the differences. **Song check** keeps its own timing, difficulty and drum mode.

## Play along with a song

If the game and KitDoctor can both access the drum module, use it directly. If the input is busy and your game accepts MIDI, close the game and create a virtual MIDI port using loopMIDI on Windows, IAC Driver in Audio MIDI Setup on macOS, or virtual ALSA MIDI on Linux. In KitDoctor, select the physical module as input and choose the virtual port under **MIDI thru** before connecting. In the game, select the virtual port and check your bindings again.

1. Start recording before the song begins and press **Stop** after it ends. In **Song check**, choose **Load chart** and open the same arrangement using `notes.chart`, `notes.mid` or `notes.midi`. KitDoctor cannot read a game’s internal song library or score.
2. Match difficulty, playback speed and Expert+ kick. Use **Pro drums** to distinguish toms from cymbals. Turn it off for four pads and a kick in Stage Tour.
3. Choose a **Game** and match the **Early** and **Late** limits to your mode. YARG starts at 70 ms on each side for its default drum preset. Clone Hero and Stage Tour Judgements start at 70 ms as estimates. **Custom** starts at 80 ms or your previous value. KitDoctor remembers edits separately for each game. Drag a number to change it or click to type.
4. Check the **Song range**. Auto aligns the MIDI pattern with the chart tempo and excludes taps outside the first and last drum notes plus their timing windows. Select **Edit range**, drag the edges or type times in seconds, then **Apply**. **Reset to auto** restores automatic trimming. Include at least five bound hits above the threshold. If alignment fails, Results shows the full take.
5. Select a timestamp to inspect it. The timing is relative to the aligned chart. A stroke 90 ms late with a 70 ms limit falls 20 ms outside the window. Consistent latency can be absorbed by alignment. Game calibration, modifiers, changing windows and different charts can all affect actual scoring.

## Read the results

- **Possible mistake** marks a wrong lane, a clean extra stroke or a nearby stroke outside the selected window. These are included in missed or extra counts. Purple rings mark them on the timeline. Check your bindings before assuming you played the wrong pad.
- **No matching stroke** means there was no eligible nearby signal. A missed stroke and a trigger that failed can look identical. This does not count as a playing mistake.
- **Below threshold**, **Unbound zone**, **Double trigger**, **Zone double** and **Crosstalk** give you specific settings or hardware to check. An intentional quick double can resemble a retrigger. Tune detection limits in **Settings**.
- Times refer to the original recording. CSV includes a signed `chart_delta_ms` for matches and near timing misses. Negative is early and positive is late.

## Files and preferences

Drop a recording or chart onto the window to open it. The included demo files can also be opened separately using your own bindings. Switch themes in the sidebar. **Settings → Appearance** includes **Reduce motion**. Preferences live in `%APPDATA%\KitDoctor` on Windows, `~/Library/Application Support/KitDoctor` on macOS and `$XDG_CONFIG_HOME/KitDoctor` (usually `~/.config/KitDoctor`) on Linux. Recordings are kept in memory until you save them. MIDI thru forwards messages to the port you choose. Check recordings, exports and screenshots for personal details before sharing.

## License

Copyright © KitDoctor contributors

https://kitdoctor.github.io/

You may modify and redistribute KitDoctor under the GNU General Public License version 3 with the attribution terms in NOTICE. Keep the original project credit and URL in your notices. Mark changes and their date. The app comes without warranty. See the included LICENSE and THIRD_PARTY.txt files.
