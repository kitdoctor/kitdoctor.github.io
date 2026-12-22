# How KitDoctor handles data

**The app works offline.** There is no KitDoctor account, analytics SDK, automatic crash upload or automatic update check. You can try the built-in demo without connecting hardware.

- **MIDI.** KitDoctor lists the ports your operating system exposes and listens to the input you connect. If you choose a MIDI thru output, the app forwards messages to that port. Other software, hardware or a network MIDI service may receive them depending on your routing.
- **Recordings and charts.** Analysis runs on your computer. A take stays in memory until you save it. Saved JSON includes the entire take, including hits outside an edited song range. KitDoctor reads the chart you choose.
- **Game profiles.** Opening **Import bindings** checks common local profile folders and Steam’s library list. You can also choose a file. For YARG, KitDoctor can read the neighboring player list to display names. Game files are read only. KitDoctor saves the applied note settings locally and does not store profile paths or player names in your preferences. The preview can show names, so check screenshots before sharing.
- **Preferences.** Settings and note bindings are stored locally. The [player guide](QUICKSTART.md#files-and-preferences) lists the folders for each platform.
- **Sharing.** Copying a report places it on your system clipboard. Saved reports, CSV files and recordings can include MIDI device names, labels, timing and velocity data. Check the contents and any screenshots before posting. Clipboard and file sync depend on your system settings.
- **Website and downloads.** GitHub Pages serves the website. The page highlights a download locally based on your browser’s platform information. GitHub Releases hosts the files and provides public download counts for each asset. These counts can include repeated downloads. KitDoctor adds no tracker, account or usage telemetry. GitHub handles web requests under its [privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

To inspect these behaviors, start with [MIDI input and forwarding](src/midi_in.rs), [profile discovery](src/profiles/discovery.rs), [session handling](src/app.rs), [reports](src/report.rs) and [the website](pages/index.html).
