# Align checklist (PRG-111..116) — template

Align on the Selection softkeys, checked by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-ALN-02.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only.
- `rm -rf /tmp/cmdmx-align`
- Daemon: `cd subprojects/engine && cargo run --release -p cmdmx-daemon -- --no-sacn --no-serial --show-dir
  /tmp/cmdmx-align/Shows --profiles-dir /tmp/cmdmx-align/Profiles` (the Demo show; set its Art-Net node to 127.0.0.1).
- App: `cd subprojects/app && swift build && scripts/bundle-app.sh`, then open the bundle.
- Art-Net listener on universe 0. Demo washes 101–104 (9 channels from 9, 18, 27, 36: Dimmer, Pan, Pan fine, Tilt,
  Zoom, R, G, B, White).

## The panel and a fixture source (PRG-111, 116)
- [ ] Stap 1: `101 @ 100 Enter`, Pan 0.3 and Tilt 0.6 on the wheels, red from the colour picker. Clear the selection,
      `102 Thro 104 Enter`. The Selection softkeys show **Align**; pressing it opens the panel: seven group chips all
      on, *Programmer*, *Repeat*, *Keep palettes*, and "Touch the fixture or group to align from".
- [ ] Stap 2: tap 101's fixture button: the selection stays 102–104 and the panel reads "Align 3 fixtures from 101".
      **Align**: Art-Net 102–104 show 101's Dimmer, Pan, Tilt and red; the panel closes.

## Mask, Cancel and Undo (PRG-112, 115, 116)
- [ ] Stap 3: **Undo**: 102–104 back to where they were, in one step. **Align** again: only the **P** chip on, tap
      101, **Align**: 102–104 take Pan and Tilt only; Dimmer and colour stay as they were.
- [ ] Stap 4: **Align**: the panel opens with only **P** on (remembered). Tap 101, then **Cancel**: nothing changes.
      **Align**, then Esc (the app in front), and **Align**, then the keypad's **Exit**: the panel closes each time,
      nothing changes.

## A group source, Repeat and Spread, from the plan (PRG-113, 116)
- [ ] Stap 5: a group of 101 and 102 with different Pan values; select 103 and 104 plus two RGBW pars as targets;
      **Align**, all chips on, tap the group button, **Align**: 103 and 104 take 101's and 102's Pan in turn
      (Repeat); the pars are named in one warning.
- [ ] Stap 6: **Undo**; **Spread** on, the group again: the same targets now take the sources as runs of neighbours
      (103 and 104 both 101's Pan). **Undo**; the Fixtures window on **Plan** (place 101–104 first if needed),
      *Repeat*, 102's symbol tapped as the source: "Align 4 fixtures from 102", and 103 and 104 take 102's Pan.

## Refusal (PRG-115)
- [ ] Stap 7: a fixture with nothing in the programmer as the source, *Programmer* on: the Align is refused with
      "Align: <n> holds nothing in …" and nothing changes on Art-Net.

## After
- [ ] `swift build` clean, no new warnings; `scripts/app-cpu.sh` within UI-70 when `EngineClient` changed.
