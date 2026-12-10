# Zones checklist (ZON-17..20) — template

ZON-20's hand check, by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-<build>.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total ("Stap 3/14"). Art-Net goes to 127.0.0.1 only and the Demo show is never opened on output.
ZNB-03 runs the steps without NDI; ZNB-05 adds the upright video, NDI, *Ambilight* and the latency (Stap 15–20).

Setup, with a temp shows folder so the real shows stay untouched:
- `rm -rf /tmp/cmdmx-zones && mkdir -p /tmp/cmdmx-zones/Shows /tmp/cmdmx-zones/Profiles`; a new empty show *Zones*
  with an RGB par profile (Dimmer, R, G, B) and pars 1–8 at 1, 5, … 29 on universe 1, placed in a 4 × 2 grid 1 m apart;
  the Art-Net node to 127.0.0.1, sACN and serial off. A short H.264 clip (red then blue, a few seconds) made with
  `ffmpeg` or AVFoundation in `/tmp/cmdmx-zones/clip.mov`.
- Daemon: `subprojects/engine/target/release/cmdmx-daemon --show-dir /tmp/cmdmx-zones/Shows --profiles-dir
  /tmp/cmdmx-zones/Profiles --ipc-port <port> --no-sacn --no-serial --media-helper <the bundle's cmdmx-media>`.
- App: a release bundle with its own bundle id (its UserDefaults hold the windows' places, apart from the owner's), no
  daemon inside, `--ipc-port <port> -consoleMode NO -workspace 1`. Art-Net universe 0 read on 127.0.0.1:6454.

## Zones on the Plan (ZON-17)
- [ ] Stap 1: the Plan's title row has **Composer**; in Edit also **Zone** and **Zone from selection**. **Zone** on and
      a drag over pars 1–4: a frame "Zone 1" appears around them, the toggle goes off. ⌘Z takes it away, ⇧⌘Z puts it
      back.
- [ ] Stap 2: pars 5–8 selected, **Zone from selection**: "Zone 2" around them with a quarter metre to spare.
- [ ] Stap 3: Zone 1's corner dragged: it resizes about the opposite corner; its frame dragged: it moves and snaps to the
      grid (⌘: not); the turn handle dragged with ⇧: it turns in 15° steps. Each drag is one undo step; members follow
      (a par moved out leaves at once).
- [ ] Stap 4: a tap on "Zone 1"'s name selects the zone fixture (the Fixtures window and the command line say so);
      `@ 100 Enter` and the zone lights its pars on Art-Net; its frame on the Plan fills faintly with its picture.

## The Composer (ZON-18, ZON-19)
- [ ] Stap 5: **Composer** (and ⌥⌘Z) opens the Composer: the zones down the left with their live pictures, Zone 1
      chosen, its layer cards across (bottom left), the chosen layer's controls and content list below, the browser of
      media and generators on the right.
- [ ] Stap 6: **New zone › Colour wave**: a zone over the placed rig with one Linear layer at 10 BPM; its preview moves
      while Art-Net stays dark (Intensity 0 in the programmer). The same for *Ripple from the centre* and *Text* (the
      zone's name scrolls in the preview).
- [ ] Stap 7: two layers blended: a Solid added on top of the wave, its blend set to Multiply then Add: the composite
      preview and the pars on Art-Net change as the blend says. The top card's eye hides it (the composite shows the
      wave alone) and shows it again; its opacity slider at 50 % halves its part.
- [ ] Stap 8: the opacity, tint and scale changes are in the programmer (the zone shows the programmer's mark); Clear
      takes them away and the cards show the values from before.
- [ ] Stap 9: a generator dragged from the browser onto a card adds it to that layer's content list and picks it;
      dragged between two cards it makes a new layer there.
- [ ] Stap 10: **New zone › Video** with an empty library asks for a file; `clip.mov` chosen: it is imported (the
      browser shows its thumbnail) and the zone plays it in its preview.

## Playing zones (ZON-08..10)
- [ ] Stap 11: a cue list: cue 1 the colour-wave zone at 100 %, cue 2 the same layer's content set to the video, fade
      3 s. Go, Go: on Art-Net the pars fade from the wave into the video over 3 s, both drawn during the fade.
- [ ] Stap 12: par 2 given a programmer value of red: it stays red while the zone plays on the others; Clear and it
      takes the zone's picture again.
- [ ] Stap 13: with the video playing, `kill -9` of `cmdmx-media`: the pars hold the last frame, one warning, and the
      video comes back within a few seconds.

## Where it was and the CPU (ZON-18)
- [ ] Stap 14: the Composer moved and resized, the app quit and started again: the Composer opens at the same place
      and size, on the zone it showed. `scripts/app-cpu.sh --composer` within UI-70 (idle 5 %, demo 15 %).

## Video upright and NDI (ZNB-05: ZON-14, 19, 20)
- [ ] Stap 15: a portrait clip (a landscape H.264 file with a 90° rotation in its metadata) imported: its thumbnail
      and the zone's preview stand upright, taller than wide.
- [ ] Stap 16: without the NDI runtime: the browser's NDI section says "Install the NDI runtime to use NDI sources"
      with a link to ndi.video and "NDI® is a registered trademark of Vizrt NDI AB"; the About window carries the same
      line and link. Video and generators work as before.
- [ ] Stap 17 (NDI Tools installed): NDI Tools' *Test Patterns* sending on this Mac; the browser lists its source
      within 2 s, and refreshes while the Composer is open.
- [ ] Stap 18: **New zone › Ambilight**: one NDI layer over the rig on the first source, `Colour` output, Intensity 0;
      `@ 100 Enter` and the pars follow the test pattern on Art-Net.
- [ ] Stap 19: the sender stopped: within about a second the layer goes transparent (the pars show what the cues
      give), the zone says "NDI source silent: …" once and the helper is not restarted; the sender back: the picture
      returns.
- [ ] Stap 20: latency (ZON-14: at most 100 ms at 30 fps): a sender at 30 fps that flips its whole picture between
      black and white, each flip time-stamped; Claude time-stamps the first Art-Net packet that shows the flip on a
      member par. At least 20 flips: median and maximum noted, the maximum at most 100 ms.

## After
- [ ] `swift build` clean; the daemon log has no panic; the run's processes stopped, the test bundle, its UserDefaults
      and the temp folder removed.
