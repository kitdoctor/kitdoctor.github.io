# Releasing KitDoctor

The [public repository](https://github.com/kitdoctor/kitdoctor.github.io) contains the application and the source of [kitdoctor.github.io](https://kitdoctor.github.io/). One [GitHub Actions workflow](../.github/workflows/release.yml) builds the app and deploys the site. Keep Pages set to GitHub Actions.

## From a change to a download

1. Open a pull request to `main`. The owner reviews it. The five required checks include **Verify packages**, which depends on the four desktop builds and the browser demo. Forks receive no release permissions.
2. The workflow runs the tests and launches KitDoctor on Windows x64 and Linux x64. Linux uses Debian 12 and Xvfb. Windows uses software OpenGL in the test directory. The Windows download is unsigned.
3. The **Mac Intel** and **Mac Apple silicon** jobs run on Linux. They use Rust's linker and the link definitions in [ci/macos_links.py](../ci/macos_links.py) to cross-compile for macOS 12 and later. The packaging job combines both executables, signs the universal app ad hoc with `rcodesign` and checks both architectures, display framework imports, signature hashes and bundle metadata inside the ZIP. CI does not launch KitDoctor on macOS. Apple notarization and Developer ID signing are not configured.
4. The **Browser demo** job compiles the shared Rust UI to WebAssembly. **Verify packages** checks the archive contents against the source manifest and creates SHA-256 checksums. It renders the page with links to that build’s exact commit, workflow run and release assets. Headless Chrome renders three screenshots from the demo, checks the gallery on touch and desktop screens and tests opening and closing the demo.
5. After a merge, the upstream workflow publishes a GitHub release and checks the uploaded digests before deploying Pages. The site hosts the demo and screenshots. Each download links directly to the matching release. Opening the demo does not increment release asset counts.

Release tags use the package version and build number, for example `v1.5.0-build.3`. The first GitHub build continues after build 2. Retain published tags and assets so old links and counts remain valid. Re-run failed jobs for a transient failure. For a fresh build of main, use **Actions → KitDoctor → Run workflow**.

## Interactive demo

[The browser entry point](../src/app/web.rs) opens the same sample session and draws the same widgets as the desktop app. The WebAssembly build excludes MIDI, profile discovery, personal files, exports and preference storage. The website loads a fresh frame on demand and removes it on exit. The launcher requires a 928 × 660 CSS pixel viewport and a fine pointer with hover support. The gallery and download links remain available independently.

To reproduce the site, follow the **Browser demo** build in the [workflow](../.github/workflows/release.yml). Keep the wasm-bindgen CLI version in sync with Cargo.lock. Set `GITHUB_SHA` to the full commit hash and `GITHUB_RUN_ID` and `GITHUB_RUN_NUMBER` to numeric values. Run `python ci/publish.py site`, then `node ci/demo.cjs` with the workflow’s playwright-core version on `NODE_PATH` and Chrome on `CHROME_BIN`. Serve `public/` over HTTP. The [capture script](../ci/demo.cjs) advances playback with a browser clock and renders the selected views without hard-coded click locations.

## Download counts

[Latest release data](https://api.github.com/repos/kitdoctor/kitdoctor.github.io/releases/latest) includes a public `download_count` for each uploaded file. This counts downloads through GitHub Releases, including repeats and automated requests. A person can download multiple versions. To list all releases with GitHub CLI, run

```sh
gh api --paginate repos/kitdoctor/kitdoctor.github.io/releases --jq '.[] | .tag_name as $tag | .assets[] | [$tag, .name, .download_count] | @tsv'
```

## Maintenance

When bumping a version, change Cargo.toml and Cargo.lock together. Update `ci/source.txt` for tracked file changes and review the diff for personal information. The Mac bundle identifier remains stable across the hosting move. To package a local Windows build, use `package.ps1`.

For dependency changes, install cargo-about 0.9.3, run `cargo fetch --locked` and generate notices with `cargo about generate --frozen -c ci/about.toml -o THIRD_PARTY.txt ci/about.hbs`. Append the font licenses from the locked epaint_default_fonts crate’s fonts directory. Review and commit the notices.
