# Releasing KitDoctor

The [public repository](https://github.com/kitdoctor/kitdoctor.github.io) contains the application and the source of [kitdoctor.github.io](https://kitdoctor.github.io/). One [GitHub Actions workflow](../.github/workflows/release.yml) builds the app and deploys the site. Keep Pages set to GitHub Actions.

## From a change to a download

1. Open a pull request to `main`. The owner reviews it. Changes must pass the **Verify packages** check, which depends on the native build jobs. Forks receive no release permissions.
2. The workflow runs the tests and launches the demo on Windows x64, Linux x64, Intel macOS and Apple silicon. Linux uses Debian 12 and Xvfb. Windows uses software OpenGL in the test directory. The Windows download is unsigned.
3. The Mac job combines both native executables using `lipo`, signs the app ad hoc, checks its signature and launches the extracted package. The app targets macOS 12 or later. Apple notarization and Developer ID signing are not configured.
4. The workflow checks the archive contents against the source manifest and creates SHA-256 checksums. It renders the page with links to that build’s exact commit, workflow run and release assets.
5. After a merge, the upstream workflow publishes a GitHub release and checks the uploaded digests before deploying Pages. The site contains only HTML and screenshots. Each button downloads directly from the matching release.

Release tags use the package version and build number, for example `v1.5.0-build.3`. The first GitHub build continues after build 2. Retain published tags and assets so old links and counts remain valid. Re-run failed jobs for a transient failure. For a fresh build of main, use **Actions → KitDoctor → Run workflow**.

## Download counts

[Latest release data](https://api.github.com/repos/kitdoctor/kitdoctor.github.io/releases/latest) includes a public `download_count` for each uploaded file. This counts downloads through GitHub Releases, including repeats and automated requests. A person can download multiple versions. To list all releases with GitHub CLI, run

```sh
gh api --paginate repos/kitdoctor/kitdoctor.github.io/releases --jq '.[] | .tag_name as $tag | .assets[] | [$tag, .name, .download_count] | @tsv'
```

## Maintenance

When bumping a version, change Cargo.toml and Cargo.lock together. Update `ci/source.txt` for tracked file changes and review the diff for personal information. The Mac bundle identifier remains stable across the hosting move. To package a local Windows build, use `package.ps1`.

For dependency changes, install cargo-about 0.9.3, run `cargo fetch --locked` and generate notices with `cargo about generate --frozen -c ci/about.toml -o THIRD_PARTY.txt ci/about.hbs`. Append the font licenses from the locked epaint_default_fonts crate’s fonts directory. Review and commit the notices.
