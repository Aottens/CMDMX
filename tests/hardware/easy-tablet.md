# Easy on a tablet, on real iPads (RMT-22..28, 33) — gate 3

Only the owner ticks this: an old iPad (the iPad mini 1 on iOS 9.3.5) and a current one, on real Wi-Fi. No simulator or
inspector reaches iOS 9.3, so this run is the proof of the old one. What a desktop browser can show is done in
`tests/manual/easy-tablet.md`. Copy to `tests/hardware/runs/<date>-easy-tablet.md` and tick it there, once per iPad.

**Never the Demo show on the real rig.** At home: any show with an Easy view, Art-Net or nothing connected. When something
fails, write down what the page says: a red box at the bottom is a script error, and its text is what is needed.

iPad 1: ________ (model, iOS) · iPad 2: ________ (model, iOS) · Wi-Fi: ________

## Setup
- [ ] CMDMX open on a show with an Easy view that has every kind of tile: two looks in a Solo section, a cue list, a fader
      with a max, the Grand Master and Blackout.
- [ ] **Remote › Easy on a tablet**: a password of 8 or more characters, **Turn on**. The address and the QR code show. The
      dashboard holds port 7320 on the owner's Mac: choose another there, such as 7330.

## On each iPad                                                            old / current
- [ ] / [ ] The address in Safari (on the current one: the QR code with the camera): the login shows, the password opens the
      tiles. No red box. Upright and on its side nothing is cut off, and there is no sideways scrolling.
- [ ] / [ ] Each look on and off; the second look of the Solo section puts the first out; **Go** and **Back**; **Blackout** on and off.
- [ ] / [ ] The fader and the Grand Master: they follow the finger, stop at their max, do not jump when touched, and the page
      does not scroll along. Two bars at once with two fingers.
- [ ] / [ ] Scrolling over the tiles turns nothing on. A long press and a double tap give no menu, no selection and no zoom.
- [ ] / [ ] Share › Add to Home Screen: the icon with the four tiles, *CMDMX Easy*. It opens full screen without Safari's bars,
      asks the password once, and not again after closing and opening it.
- [ ] / [ ] Sleep the iPad for a minute and wake it: "Console offline" at most briefly, then the tiles with the state of now.
- [ ] / [ ] Wi-Fi off in Control Centre in the middle of a drag: the light stays where it was, "Console offline: the lights stay as
      they are" within 3 seconds. A tap now; Wi-Fi on: the tiles come back, and the tap did not happen.
- [ ] / [ ] Quit CMDMX and open it again: the tiles come back without a password.
- [ ] / [ ] Guided Access on *CMDMX Easy*: the Home button or gesture does not leave the page; three presses and the passcode do.
- [ ] / [ ] Auto-Lock on Never, charger in, 30 minutes: still on, still **Online**.

## Both at once
- [ ] A look tapped on one iPad turns green on the other and on the Mac; the Remote screen counts 2 tablets.
- [ ] A new password on the Remote screen: both ask for it, and the old one no longer works.

## Open points
- none
