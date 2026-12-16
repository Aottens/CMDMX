# Easy on a tablet checklist (RMT-33) — template

The Easy page (RMT-17..30) and the console's Remote screen (RMT-31) in a desktop browser, on the finished feature. The page has
no test target of its own: the daemon tests check the wire and what it is written in, this run checks how it
behaves. Copy to `tests/manual/runs/<date>-<build>.md` and tick it there. Claude drives every step; each step message shows
done/total ("Stap 3/14"). Output goes to Art-Net on 127.0.0.1 only: never run the Demo show on a real rig. A real iPad is
`tests/hardware/easy-tablet.md`.

Setup, with a temp shows folder so the owner's shows stay untouched:
- `rm -rf /tmp/cmdmx-tablet && mkdir -p /tmp/cmdmx-tablet/Shows`, and a Demo show in it whose Art-Net line has target
  127.0.0.1 before any output is read.
- Daemon: `subprojects/engine/target/release/cmdmx-daemon --show-dir /tmp/cmdmx-tablet/Shows --ipc-port <port> --no-sacn
  --no-serial`, with its own `HOME`.
- The view: a solo section with looks (one in fader mode 1 with fades of 3 s), a cue list with three cues, a fader with max
  80, and a section with the Grand Master (max 60) and Blackout.
- App: a release bundle with its own bundle id, started with `--ipc-port <port>`.
- The remote on a free port: the owner's dashboard holds 7320.
- Frames are read with an Art-Net listener on 127.0.0.1, filtered by universe.
- A browser at 1024 × 768 unless a step says otherwise. Touch: a browser that emulates a touch screen, or touch events sent by
  script; say in the run file which.

## On, off and the login (RMT-17, 18, 31)
- [ ] Stap 1: the Remote screen shows *Patch on a phone* and *Easy on a tablet* under one Port. A password of 7 characters is
      refused in the panel; one of 8 or more turns the page on: the address with `/easy`, its QR code (it reads as the address
      only), "0 tablets connected".
- [ ] Stap 2: `/easy` opens with a login. A wrong password is refused; the patch login's password is refused here and the Easy
      password on the patch page; the right one opens the tiles; the Remote screen counts 1 tablet. A reload asks nothing.
- [ ] Stap 3: **Turn off**: the page asks for a login and `/easy` is a 404; on again with the same port.

## The screen (RMT-22)
- [ ] Stap 4: at 1024 × 768, 768 × 1024 and 375 × 667: sections and tiles as on the console's Easy screen, at least 160 × 110,
      two to a row on the phone with the list over the full width, nothing cut off, no sideways scrolling.

## Every kind of tile (RMT-21, 22, 24)
- [ ] Stap 5: a look on: green, its channels on Art-Net; another look of the solo section: it comes on and the first goes out,
      amber while it fades. Pressed and dragged off the tile, or scrolled: nothing happens.
- [ ] Stap 6: Go at fader 0 runs Q1; Go: Q2; Back: Q1; the cue and "Next:" follow.
- [ ] Stap 7: the fader dragged: it moves by the distance, a press alone changes nothing, it stops at 80 %; the Grand Master
      stops at 60 %; at most 20 levels a second and the last one arrives. Blackout on (amber, output dark) and off.
- [ ] Stap 8: by touch: a tap, a scroll that starts on a tile, a drag on a bar that does not scroll the page, two fingers on two
      bars at once, a cancelled touch.

## Several at once (RMT-26), and the view edited live
- [ ] Stap 9: two pages and the app's Easy screen: a tap on any shows on all; a bar dragged on one moves on the others.
- [ ] Stap 10: the view edited in the app while the page is open: a new legend shows with the bar still under the finger; an added
      tile appears.

## Lock and another show (RMT-25)
- [ ] Stap 11: locked at the console: "Console locked" over the tiles, a tap does nothing; unlocked: it works. Another show
      without a view: "<show> has no Easy view."; back: the tiles.

## The connection (RMT-20, 23, 28)
- [ ] Stap 12: the engine stopped under the page: "Console offline: the lights stay as they are" within 3 s, a tap does nothing;
      started again: the tiles come back by themselves, no password asked, and the tap made while offline did not happen.
- [ ] Stap 13: the page frozen for 30 s with a tap waiting: after it thaws nothing on Art-Net changes, and the page is online again.
- [ ] Stap 14: an engine of another version answers: the page reloads itself once. A script error shows on the page.

## Open points
- none
