# Module spec: release (REL)

Owner: `.github/workflows/release.yml` and the bundle/DMG scripts in `subprojects/app/scripts/`
(packaging); the daemon launcher in `subprojects/app` (starting and stopping the bundled daemon);
`cmdmx-daemon` (flush on quit).
Status: **REL-01..16 approved by owner 2026-10-27 (VS4-07)**, with the recommended answers to the
open questions (see *Owner decisions*). **REL-17..23 and the amendments of REL-05, 08, 09, 15, 16
approved by owner 2026-10-28 (VS8-08)**, with the recommended answers (see *Owner decisions
(VS8-08)*). **REL-20 and REL-22 amended by owner 2026-10-28 (VS8-09)**: notarisation waits until
the owner joins the Apple Developer Program; until then a tag builds ad hoc.
Builds on DECISIONS 2026-10-27 (versioned DMG, not notarised; its reversal trigger is reached by
the website, DECISIONS 2026-10-27 *own website*), IPC-01/08 (`ipc.md`), SHW-11
(`showfile.md`), LIB-13 (`fixture-library.md`), CTL-53 (`control-surfaces.md`).

REL-24, REL-25 and the amendment of REL-13: approved by owner 2026-11-01 (IDEA-35 batch A, P1-25).
REL-26..28 and their amendment of REL-25: approved by owner 2026-11-02 (IDEA-35 batch A2, P1-26).
REL-32..34 (CMDMXVIZ in the bundle, VZE-04): **approved by owner 2026-12-11 (every recommendation accepted)**.
REL-35 (an LD run before the tag, `ld-review.md`): approved by owner 2026-12-21 (IDEA-92).
REL-31 (take over when the other engine goes): **approved by owner 2026-12-04 (P1-47, every recommendation accepted)** (IDEA-37).

## Purpose
The church Mac runs CMDMX from a DMG that GitHub builds from a version tag: drag the app
to Applications, open it, and the engine runs. No Rust, no Swift, no build tree, no Terminal on
that Mac. Quitting the app frees the Eurolite for Lightkey (the fallback).

## Definitions
- **Version:** `MAJOR.MINOR.PATCH` (e.g. `0.2.0`), taken from a git tag `v<version>`.
- **Bundled daemon:** the `cmdmx-daemon` binary inside the app bundle.
- **Pid file:** `~/Library/Application Support/CMDMX/daemon.pid`, the process id of the
  bundled daemon the app last started.

## Acceptance criteria

### Version
- **REL-01** The version comes only from the tag: a push of a tag matching
  `v<MAJOR>.<MINOR>.<PATCH>` (digits only) starts the release job, and the version is the tag
  without `v`. Any other `v*` tag (`v1`, `v0.2`, `v0.2.0-rc1`) fails the job before building,
  with a message naming the tag. Cargo crate versions are not the product version and are not
  changed by a release.
- **REL-26** *(amended 2026-11-14, owner: releases go by milestone; 2026-11-16, owner: 1.0.0 after the service;
  2026-12-05, owner: the service runs on 0.11.0; 2026-12-09, owner (P2-12): the service runs on 0.12.0; 2026-12-13, owner (P2-17, approved): 0.13.0 adds a second
  Mac; 2026-12-16, owner: more is built into 0.13.0 before it is cut, and the service runs on 0.13.0 (P2-19,
  approved))* A
  release goes out only when there is something to install, on the owner's word; a finished batch alone is no
  reason. The release the first service runs on (VS4-03) is **0.13.0**, the service candidate, cut from `main`, on the
  owner's word, after the web remote's builds (`remote.md` RMT-17..33, WRB-01..05). It carries what 0.12.0 lacks: Easy
  mode (`easy.md`), Easy on a tablet and operating from a second Mac (`link.md`). 0.11.0 and 0.12.0 are not installed on
  the church Mac. Until then batches land on `main` without a tag. **1.0.0** follows when that service
  has gone well, with the fixes of its gap review and P1-38 measured. No release is kept up
  beside the newest one: a defect that hits someone on an installed release is mended by a new version cut from `main`, and
  they go to that one (the owner's choice, 2026-12-29); other fixes wait for the next release. *(Was: a sub-release per finished batch, a patch for everything
  else; then 1.0.0 as the release the service runs on; then 0.10.0, which was never installed and cannot open a
  schema 16 show; then 0.11.0; then 0.12.0, which has no Easy mode.)* After each milestone release comes a gap
  review from a new angle, with the app running as well as the code read; an angle that gives no daily
  points any more is dropped (owner, 2026-11-02, DECISIONS).
- **REL-35** **An LD run before the tag** (IDEA-92, `ld-review.md`; approved by owner 2026-12-21). Before a release
  tag, the `ld` skill runs an independent lighting designer on the candidate DMG (LDR-09) with at least two scenarios;
  its findings are FIX rows and the owner decides whether the tag waits for any of them (LDR-19, LDR-20). It does not
  replace gate 3.
- **REL-02** The app's `Info.plist` carries `CFBundleShortVersionString` = the version and
  `CFBundleVersion` = the GitHub run number. `CMDMX › About CMDMX` (the
  standard macOS About panel, no own code) shows `Version <version> (<run number>)`.
- **REL-03** A local build (`scripts/bundle-app.sh` without a version) stays possible and is marked
  as such: `CFBundleShortVersionString` `0.0.0`, `CFBundleVersion` `dev`.

### Bundle and DMG layout
- **REL-04** (amended by BRD-04) The release bundle `CMDMX.app` contains:
  - `Contents/MacOS/CMDMX` — the app (release build);
  - `Contents/MacOS/cmdmx-daemon` — the daemon (release build);
  - `Contents/Resources/qlcplus/` — the QLC+ fixture files and the gobo pictures they name, from
    `scripts/fetch-qlcplus.sh` (`fixtures/`, `gobos/` (LIB-46), `LICENSE`, `NOTICE`, `COMMIT`), Apache-2.0 notice kept;
  - `Contents/MacOS/cmdmx-mcp` — the MCP server (`assistant.md` AST-01, amends this list 2026-12-09), universal too;
  - `Contents/Info.plist` as REL-02.
  Both binaries are universal (arm64 and x86_64), so the DMG runs on any Mac with macOS 14 or
  later (`LSMinimumSystemVersion` 14.0, as today).
- **REL-29** (P1-32, amends REL-04, REL-07, REL-08) The bundle holds `Contents/Resources/manual/`, the manual built by mdBook from the tagged commit (WEB-30, with that version on its front page), so it works without internet (owner, 2026-11-05; not chosen: the website only). `make-dmg.sh` builds it with the pinned mdBook (`subprojects/website/install-mdbook.sh`) and fails without it; `check-dmg.sh` fails unless `manual/index.html` is there and names the version. A local build (REL-03) has none.
- **REL-05** (amended by REL-17) Without a signing identity, the bundle is signed ad hoc (`codesign --sign -`), the daemon first, then the app;
  `codesign --verify --deep --strict` passes. This is the local build; a release is signed and notarised as REL-17..20.
- **REL-06** (amended by BRD-04) The DMG is `CMDMX-<version>.dmg`, compressed (UDZO), volume name
  `CMDMX <version>`, and holds exactly two items: `CMDMX.app` and a symlink
  `Applications` → `/Applications` (drag to install). No background image, no window layout.
- **REL-07** One script builds it: `subprojects/app/scripts/make-dmg.sh <version> <build>` runs
  the daemon and app release builds, fills the bundle (REL-04), signs it (REL-05) and writes the DMG
  (REL-06) into `subprojects/app/.build/`. It runs the same on the owner's Mac and in CI.
- **REL-08** (amended by BRD-04, REL-21) `subprojects/app/scripts/check-dmg.sh <dmg> <version>` mounts the DMG read-only and fails unless:
  the two items of REL-06 are there; the plist versions match REL-02; both binaries are universal
  (`lipo -archs` lists `arm64` and `x86_64`); `codesign --verify --deep --strict` passes; and the
  bundled daemon, started as the app starts it (REL-10) with a temporary `--show-dir` and a free
  `--ipc-port`, runs `--ticks 20` and exits 0; and `Contents/Resources/qlcplus/fixtures` holds
  `.qxf` files and `qlcplus/gobos` pictures (LIB-46); with `--notarised`, also the
  checks of REL-21. It unmounts in every case.

### Release job
- **REL-09** (amended by BRD-04, REL-20) `.github/workflows/release.yml` runs on `push: tags: ['v*']` on `macos-15` (Swift
  6.1, as the `app` CI job): REL-01 check, `scripts/fetch-qlcplus.sh`, `make-dmg.sh`,
  `check-dmg.sh`, then a GitHub release named `CMDMX <version>` for the tag with the DMG
  attached and the install steps of REL-15 in its notes. It also runs on `workflow_dispatch`
  (version `0.0.0`, build = run number) and then uploads the DMG as a workflow artifact instead of
  making a release, so a build can be tried without a tag. It needs only `contents: write`, the
  default `GITHUB_TOKEN` and the signing secrets of REL-20. The PR CI (`ci.yml`) does not change, to keep its runners light.

### Starting and stopping the daemon from the app
- **REL-10** When the app runs from a bundle that contains `Contents/MacOS/cmdmx-daemon`, it starts
  that daemon at launch as a child process with `--qlcplus-dir <bundle>/Contents/Resources/qlcplus/fixtures`
  and no other arguments (default shows folder, state file and IPC port), writes its pid to the pid
  file, and connects as IPC-08. Without a bundled daemon (`swift run`, `bundle-app.sh` debug) the app
  starts nothing and behaves as today, so a developer's `cargo run` daemon is used.
- **REL-11** The app starts no second daemon when one of its own is still running: if the pid file
  names a live process whose executable is this bundle's `cmdmx-daemon` (after an app crash or a
  force quit, REL-14), the app adopts it instead. If the IPC port is taken by any other program, the
  new daemon exits with code 2 before opening any output (as today), the app connects to whatever
  answers on the port, and it shows the warning "Another engine is running on port 7319".
- **REL-12** The daemon's stdout and stderr go to `~/Library/Logs/CMDMX/daemon.log`
  (appended; at app launch a log over 10 MB is renamed to `daemon.log.1`, replacing the old one).
  When the daemon the app started exits while the app runs, the app shows the "engine offline"
  banner (IPC-08) with the exit code, and starts it again after 2 s; the log keeps both runs.
- **REL-13** Quitting the app (⌘Q, or the menu) sends SIGTERM to the daemon it started or adopted,
  waits until it has exited (at most 5 s, then SIGKILL), removes the pid file, and then quits. The
  serial port (the Eurolite) is free afterwards, so Lightkey can open it. A daemon the app did not
  start (a developer's) is left alone. The quit confirmation (UI-36: in every mode) says which of the
  two happens (UI-26, amended by VS4-08).
- **REL-14** On SIGINT or SIGTERM the daemon writes pending show changes (SHW-11 autosave) before
  it exits, besides blanking the decks (CTL-53), so quitting the app never loses the last 5 s of
  programming. If the app itself crashes, the daemon keeps running and keeps output (show-proof);
  the next app launch adopts it (REL-11).

- **REL-24** (approved by owner 2026-11-01 (IDEA-35 batch A, P1-25)) An adopted engine (REL-11) that dies is restarted like a child (REL-12): the app
  watches its pid (`DispatchSource.makeProcessSource`, `.exit`), shows "Engine exited, restarting" (the exit
  code of a process that is not its child is unknown), and starts it after 2 s. A daemon that already died
  between the adopt check and the watch is handled the same way. Not while stopping (REL-13). Today this
  case stays offline until the app is restarted. Manual run: `kill -9` the app, reopen it (adopts),
  `kill -9` the engine; the banner shows, and the engine is back and connected within 5 s.
- **REL-25** (approved by owner 2026-11-01 (IDEA-35 batch A, P1-25)) After any restart of a daemon the app owns, the amber line and the Messages sheet
  (UI-39) say "Engine restarted: the show is back, nothing is running". A restart brings back the saved show
  and live state starts fresh (`showfile.md`, owner decision 3): the operator must know the stage changed.
- **REL-26** (amends REL-25) "The show is back" is said when it is true. Today it is set right after the process
  starts, before anything is loaded. While a restart is pending the note stays "Engine exited (code N), restarting"
  (REL-12, REL-24). Only at the first snapshot from the new engine does it become `Engine restarted: <show> is back,
  nothing is running`, with the show name that snapshot carries, so an engine that came back with another show or
  an empty one says so. An engine that dies before that never says it. Manual run: REL-28's.
- **REL-27** That line ends. It stays until the first command the operator gives from this app, as the message zone
  does (UI-19), and stays in the Messages sheet (UI-39). Today it stays in the status bar until the app quits. The line
  "Another engine is running on port 7319" stays as long as that is so.
- **REL-28** A failing engine does not hammer. The restart waits 2 s, as REL-12 says, then 4, 8, 16 and 30 s, and
  stays at 30 s; an engine that ran 60 s starts the count again. A failed `Process.run` counts the same. From the
  third failure in a row the note is one steady line, `Engine does not start (code N), trying every 30 s. Log:
  ~/Library/Logs/CMDMX/daemon.log`, which goes when an engine connects. It never gives up: a show-proof console keeps
  trying while it is open, and `stop()` ends the wait (REL-13). The Messages sheet gets a line per change of text, not
  per attempt; today it gets two lines every 2 s (run `tests/manual/runs/2026-11-02-A2-checks.md`). Manual
  run: a bundle whose `cmdmx-daemon` is `exit 1`: the waits, the steady line, no "back", the sheet; then
  a real daemon in its place: connected, the "back" line, gone at the next command.

- **REL-30** **Why the engine stopped** (J9; IDEA-35 batch J, P1-43 question 1; approved by owner 2026-11-15; our own
  choice, Titan has no separate engine). When an engine this app started or adopted ends without the app asking (REL-13), the
  app reads what was added to `~/Library/Logs/CMDMX/daemon.log` since that engine started (the app notes the log's size when it
  starts or adopts one) and puts one line in the Messages sheet (UI-39): the first line holding `panicked at`, else the last
  line that is not empty, cut at 200 characters: "Engine stopped (code 101): panicked at cmdmx-core/src/engine.rs:812: …". An
  adopted engine has no exit code, so its line reads "(code unknown)". The Messages sheet gets **Show engine log**, which shows
  `daemon.log` in Finder whether or not an engine died, and the Console menu (UI-86) has the same item. The restart and its note
  stay as REL-24, REL-25 and REL-28 say. Manual run: a bundle whose `cmdmx-daemon` is a script that prints a panic line and
  exits 101, as REL-28's run uses `exit 1`: the line, the button, Finder.

### First launch on a Mac
- **REL-15** (amended by REL-22) The release notes and `tests/hardware/release.md` give the install steps for an
  app that is not notarised: open the DMG, drag CMDMX to Applications, eject; then the
  first open is **right-click › Open › Open** (macOS 14). On macOS 15 or later, where right-click
  no longer offers Open: double-click once, close the warning, then **System Settings › Privacy &
  Security › Open Anyway**. After that the app opens normally until the next version is installed.
  The same notes name the prompts that may follow on first use: *Local Network* (allow, for Art-Net
  and sACN) and the firewall question for incoming connections (allow, for OSC and TouchOSC).
- **REL-16** (amended by REL-23) `tests/hardware/release.md` (gate 3, owner): on the church Mac, install the DMG of the
  first tag as REL-15; About shows the version; the app starts the engine without Terminal; the
  *Kerk* show (copied into `~/Documents/CMDMX/Shows`) opens and the Eurolite gives output;
  ⌘Q, then Lightkey opens the Eurolite and gives output; open CMDMX again and it gives
  output again. Installing a newer DMG over it keeps the shows and settings.

### Developer ID and notarisation (VS8-08)
- **REL-17** `make-dmg.sh` signs with the identity named in the environment variable
  `CMDMX_SIGN_IDENTITY` (e.g. `Developer ID Application: <name> (<team id>)`); when it is unset or
  empty it signs ad hoc as REL-05, so a local build needs no certificate. With an identity it signs
  `Contents/MacOS/cmdmx-daemon` first, then `CMDMX.app`, each with
  `codesign --force --timestamp --options runtime --sign "$CMDMX_SIGN_IDENTITY"` (no `--deep`), and
  after `hdiutil` it signs the DMG itself with `codesign --timestamp --sign` and the same identity.
  `codesign --verify --deep --strict` passes on the app and `codesign --verify` on the DMG.
- **REL-18** *(Amended, P2-20, approved by owner 2026-12-16: one entitlement, for LTC on a sound input, `timeline.md` TML-37; built with TLB-08.)* Both binaries run under the hardened runtime with no entitlements and outside the App
  Sandbox. Outside the sandbox macOS has no entitlement for the local network or for `/dev/cu.*`
  serial ports, and the hardened runtime restricts neither (it restricts JIT, unsigned libraries,
  debugging and DYLD variables, none of which CMDMX uses). The `Info.plist` (`bundle-app.sh`) gains
  `NSLocalNetworkUsageDescription` = "CMDMX sends DMX to Art-Net and sACN nodes on your network.",
  the text of the macOS 15 Local Network prompt. The daemon is a child of the app, so macOS asks
  once, for the app; `check-dmg.sh` fails when the key is missing. An entitlement is added only when a gate-3 run shows a hardened-runtime denial,
  with that denial recorded in DECISIONS.
  Amended (ZNB-06; the owner's choice, 2026-12-29): `cmdmx-media` alone is signed with
  `com.apple.security.cs.disable-library-validation`, so it can load the user's NDI runtime (ZON-14), which another team
  signed. The app, the daemon, `cmdmx-mcp` and CMDMXVIZ do not get it, and `check-dmg.sh` fails when one of them has it. The
  denial that asks for it: `tests/manual/runs/2026-12-10-ZNB-05.md`, Open points.
- **REL-19** With an identity and the notary variables `CMDMX_NOTARY_KEY` (path of the App Store
  Connect API key `.p8`), `CMDMX_NOTARY_KEY_ID` and `CMDMX_NOTARY_ISSUER` set, `make-dmg.sh`
  notarises twice, so both the DMG and the app carry a ticket and the first open works offline:
  1. the signed app, zipped with `ditto -c -k --keepParent`, goes to
     `xcrun notarytool submit --wait --key … --key-id … --issuer …`; then
     `xcrun stapler staple CMDMX.app`;
  2. the DMG is built from the stapled app and signed (REL-17), submitted the same way, and stapled
     with `xcrun stapler staple CMDMX-<version>.dmg`.
  A submission whose status is not `Accepted` prints `xcrun notarytool log <id>` and fails the
  script; nothing is retried. An identity without the notary variables builds a signed, not
  notarised DMG (for a local check of REL-18). Notarisation lives in `make-dmg.sh`, not in
  `release.yml`, because the app has to be stapled before the DMG is made (REL-07: one script).
- **REL-20** `release.yml` reads five repository secrets: `DEVELOPER_ID_P12` (the Developer ID
  Application certificate with its private key, `.p12`, base64), `DEVELOPER_ID_P12_PASSWORD`,
  `NOTARY_KEY_P8` (the API key file, base64), `NOTARY_KEY_ID` and `NOTARY_ISSUER_ID`. Before
  `make-dmg.sh` it creates a keychain in `$RUNNER_TEMP` with a random password, imports the `.p12`
  for `codesign` only (`security import … -T /usr/bin/codesign`,
  `security set-key-partition-list`), puts it in the search list, takes the identity name from
  `security find-identity -v -p codesigning` and writes the `.p8` to `$RUNNER_TEMP` (mode 600).
  A last step with `if: always()` deletes the keychain and the `.p8`. No secret is echoed, written
  into the repo, the DMG or a workflow artifact. (Amended by VS8-09.) With all five secrets the job
  builds notarised, on a tag and on `workflow_dispatch`, so the owner can try a notarised
  `CMDMX-0.0.0.dmg` before tagging. With any secret missing it builds ad hoc as REL-05, on a tag
  too, and says so (naming the missing secrets) as a warning and in the job summary; the release
  notes are then the not-notarised steps of REL-15. Once the secrets are set, a missing secret on a
  tag is a mistake again: VS8-10 restores the failure (a release is never unnotarised).
- **REL-21** `check-dmg.sh <dmg> <version> --notarised` fails unless, besides REL-08:
  `xcrun stapler validate` passes on the DMG and on the mounted `CMDMX.app`;
  `spctl --assess --type open --context context:primary-signature -v` on the DMG and
  `spctl --assess --type execute -v` on the app both say `accepted` with
  `source=Notarized Developer ID`; and `codesign -dv` on both binaries shows the `runtime` flag and an
  `Authority=Developer ID Application` line. The release job passes `--notarised` whenever it signed.
- **REL-22** (amends REL-15 and WEB-12; amended by VS8-09) From the first notarised release, and
  not before (the texts change in the PR that cuts that tag, VS8-10), the install steps in
  `subprojects/app/scripts/release-notes.md`, the landing page `subprojects/website/index.html`
  and the manual (`getting-started.md`) are: open the DMG, drag **CMDMX** onto **Applications**,
  eject the DMG, open CMDMX from Applications (macOS asks once to confirm an app downloaded from the
  internet: **Open**). The Local Network and incoming-connections prompts stay as REL-15. The
  right-click and *Open Anyway* steps leave those three places; the manual keeps them once, in the
  troubleshooting part of `reference.md`, for versions before the first notarised one, and the
  *not notarised* lines in `introduction.md` and `release-notes.md` (manual) are updated.
  `subprojects/website/test-build.sh` checks the page has the drag step and no *Open Anyway*.
- **REL-23** `tests/hardware/release.md` (gate 3, owner) gets a *Notarised install* part: on the
  church Mac, with the DMG of the first notarised tag downloaded in a browser (so it is
  quarantined) and Wi-Fi off before the first open, drag CMDMX to Applications and double-click:
  it opens after the one standard confirmation, no *Open Anyway*;
  `spctl -a -vv /Applications/CMDMX.app` says `source=Notarized Developer ID`; Wi-Fi on, the
  Local Network prompt shows the REL-18 text; Art-Net output reaches a node and the Eurolite gives
  output (serial under the hardened runtime); the rest of REL-16 as before.

- **REL-31** **Take over when the other engine goes** (IDEA-37, P1-47; approved by owner 2026-12-04 (P1-47, every recommendation accepted)). An app connected to
  an engine it did not start or adopt (REL-11, "Another engine is running on port 7319") that loses that connection starts
  its own engine at once, as at launch (REL-10, REL-11), with this app's show folder, and owns it from then on (REL-12, 13,
  24..28). Today it stays offline until it is restarted. The "Another engine" line goes; the Messages sheet (UI-39) gets
  "The other engine went away: started this app's engine", and at the first snapshot REL-26's line follows, naming the show
  this engine opened, which need not be the one the other engine had. When the port is taken again before the new engine
  opens it, REL-11 holds as at launch: the new engine exits with code 2 and the app connects to what answers. An app without a
  bundled daemon (`swift run`) stays offline, as today. Manual run: start a daemon by hand with `--show-dir /tmp/…`, open
  the bundle (it connects, the line shows), `kill -9` the hand-started daemon: within 5 s this app's engine runs and is
  connected, with the lines above; quitting the app then stops it (REL-13).

### CMDMXVIZ in the bundle (VZE-04; approved by owner 2026-12-11)
- **REL-32** **The helper app** (amends REL-04, REL-07). `CMDMX.app/Contents/Helpers/CMDMXVIZ.app` holds
  `Contents/MacOS/cmdmx-viz`, the release build of `subprojects/visualiser/`, universal (both targets, then `lipo`, as
  the daemon), and an `Info.plist` with `CFBundleName` and `CFBundleDisplayName` CMDMXVIZ, `CFBundleIdentifier`
  `nl.colourmotion.dmx.viz`, `CFBundleExecutable` `cmdmx-viz`, `CFBundlePackageType` APPL, the same
  `CFBundleShortVersionString` and `CFBundleVersion` as CMDMX (REL-02, REL-03), `LSMinimumSystemVersion` 14.0,
  `NSHighResolutionCapable`, and `NSLocalNetworkUsageDescription` = "CMDMXVIZ receives Art-Net and sACN from your
  network." (for running it on its own, VIS-22). `bundle-app.sh` builds and adds it when `VIZ=1`; `make-dmg.sh` sets it,
  as it sets `UNIVERSAL=1`. Without `VIZ=1` a local bundle has no helper (UI-100 says so), so a quick app build needs
  no Bevy build. Nothing under `subprojects/visualiser/` changes for this.
- **REL-33** **Signed from the inside out** (amends REL-05, REL-17, REL-18). The helper is signed before `CMDMX.app`:
  ad hoc with `codesign --force --sign - CMDMXVIZ.app`; with an identity with `--force --timestamp --options runtime`
  and no `--deep`, as REL-17. No entitlements: Bevy draws with Metal, which the hardened runtime does not restrict
  (REL-18: one is added only after a gate-3 denial). Notarising `CMDMX.app` covers the helper inside it (REL-19).
- **REL-34** **The DMG check** (amends REL-08, REL-21). The DMG keeps its two items (REL-06). `check-dmg.sh` fails
  unless `Contents/Helpers/CMDMXVIZ.app` is there with REL-32's bundle id and CMDMX's two versions, `cmdmx-viz` is
  universal, and the bundled `cmdmx-viz --headless --ipc-port <port>`, started beside the bundled daemon (REL-08's
  flags, without `--ticks`, both stopped afterwards), prints a `scene` line within 10 s. With `--notarised` also:
  `cmdmx-viz` has the `runtime` flag and an `Authority=Developer ID Application` line, and
  `spctl --assess --type execute -v` accepts `CMDMXVIZ.app` as `Notarized Developer ID`. `release.yml` changes only
  where the visualiser needs it (its cache, the longer build). Test: a `workflow_dispatch` run of `release.yml` on the
  PR's branch passes `check-dmg.sh` before the PR merges; `tests/hardware/release.md` gets one line for the church
  Mac: Window › CMDMXVIZ opens and shows *Kerk*.

## Tests
- REL-01: `subprojects/app/scripts/release-version.sh <tag>` (used by `release.yml`), and
  `subprojects/app/scripts/test-release-tag.sh` feeding it good and bad tags (runs in CI's engine
  job, no macOS needed).
- REL-02..08: `check-dmg.sh` on the DMG in the release job and on `workflow_dispatch`; it fails
  today (no `make-dmg.sh`).
- REL-14: a daemon test `rel_14_sigterm_flushes_pending_autosave` (change, signal before 5 s,
  the file holds the change).
- REL-17, 19..21: `check-dmg.sh --notarised` in the release job on a tag and on
  `workflow_dispatch` with secrets; a notarisation that is not `Accepted` fails the job (REL-19).
  REL-20's missing-secret path: a `workflow_dispatch` on a fork or with a secret removed shows the
  ad hoc warning in the summary (checked once, by hand).
- REL-18: `check-dmg.sh` (the plist key); the denial check is REL-23 (gate 3).
- REL-32..34: `check-dmg.sh` on a `workflow_dispatch` DMG of the PR's branch; UI-100..102's run.
- REL-22: `subprojects/website/test-build.sh` (WEB-12 lines) and the manual link check.
- REL-10..13, 15, 16, 23: no Swift tests (CLAUDE.md); `tests/hardware/release.md` (gate 3), and a
  local check on the owner's Mac with a `workflow_dispatch` DMG before the first tag.

## Out of scope (this spec)
The Mac App Store and the App Sandbox; a Developer ID Installer (`.pkg`); auto-update (Sparkle);
a DMG background or icon; an app icon (lifted by `brand.md` BRD-22, 27); a launchd agent that runs the daemon without the app;
showing the daemon's own version; bumping the Cargo versions; distributing to anyone besides the
owner (IDEA-20).

## Owner decisions (2026-10-27)
1. Universal build (arm64 and x86_64), so the church Mac's chip does not matter (REL-04).
2. Quit stops the engine (REL-13): the fallback needs the Eurolite free.
3. The first tag is `v0.1.0`, after this task is merged.

## Owner decisions (VS8-09, 2026-10-28)
The owner does not join the Apple Developer Program yet (cost). Approved: a tag without the secrets
builds an ad hoc release with a warning (REL-20); the install texts stay REL-15's until the first
notarised tag (REL-22, VS8-10). The notarisation code stays and switches on when the secrets are set.

## Owner decisions (VS8-08, 2026-10-28)
Approved with the recommended answers below. What the owner must provide before the build task
can notarise:
- **Apple Developer Program** membership (99 USD a year) on the owner's Apple ID.
- A **Developer ID Application** certificate (only the Account Holder can create it): made in
  Xcode › Settings › Accounts or on developer.apple.com, exported from Keychain Access as `.p12`
  with a password.
- An **App Store Connect API key** (Users and Access › Integrations › Team Keys, role *Developer*):
  the `.p8` file (downloadable once), its key id and the issuer id.
- The five repository secrets of REL-20, set by the owner in GitHub › Settings › Secrets and
  variables › Actions (Claude never sees the `.p12`, its password or the `.p8`).

The questions and the recommended answers the owner chose:
1. **Enrol as an individual or as the organisation Colourmotion?** The name in the certificate is
   what macOS shows as the developer. Recommended: as Colourmotion if it is a registered business
   (needs a free D-U-N-S number, a few days to weeks); otherwise as an individual (owner's name),
   which is quick; converting later needs a new certificate, and older releases keep the old name.
2. **Staple the app as well as the DMG (two notarisation rounds, REL-19)?** Recommended: yes, so
   the church Mac opens a new version without internet; it adds a few minutes per release.
3. **`workflow_dispatch` without secrets: ad hoc build with a warning (REL-20), or fail?**
   Recommended: ad hoc with a warning, so forks and tests without the secrets still build.
4. **First notarised version:** the next tag after the build task is merged (e.g. `v0.2.0`), and
   from then on the site is announced (DECISIONS 2026-10-27). Recommended: yes.

## Owner decisions (P1-26, 2026-11-02: every recommendation accepted)
1. **REL-27, when "Engine restarted … nothing is running" goes:** at the first command from this app, like the message
   zone: whoever acts has seen it. Not chosen: a timer, which can run out while nobody looks; a click to dismiss.
2. **REL-28, a failing engine:** keep trying at 30 s, never stop: an engine that fails on a full disk or a busy port can
   recover, and nothing else would bring it back. Not chosen: stopping after n tries with a Retry button.

## Owner decisions (P1-47, 2026-12-04: every recommendation accepted)
1. **REL-31, at once or ask:** at once. A dark stage is the worst outcome, and asking needs someone at the Mac. Not chosen:
   a question "Start this app's engine?", or waiting a few seconds for the other engine to come back (REL-11 already
   handles one that does).
2. **REL-31, which show:** the show this app's engine opens by itself (its show folder's last show, SHW), named by REL-26's
   line. The app does not know the other engine's show folder. Not chosen: asking the other engine for its show before it
   goes (it may crash without warning).
