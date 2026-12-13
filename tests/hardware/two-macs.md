# Operating from a second Mac, part B (LNK-07..15, 17) — gate 3

Part A, on one Mac, is `tests/manual/two-macs.md`; this part needs a second real Mac, so only the owner can tick it.
**Never the Demo show on the real rig**: its fixtures on 9–150 light real lamps.

The owner's MacBook ("Mac 2") and the church Mac ("Mac 1"), both on the same network, the installed CMDMX of the same
release on both. **Art-Net only**: no Eurolite, no lamps. Mac 1 opens a copy of *Kerk* (never the Demo show).
Copy it to `tests/hardware/runs/<date>-two-macs.md` and tick it there. While Mac 2 is on the network,
Claude can count Mac 1's Art-Net frames on it (a listener on UDP 6454) and read Mac 1's values.

## Setup
- [ ] Both Macs on the same network (the church's own Wi-Fi or a cable, not a public Wi-Fi: LNK-18).
- [ ] Mac 1: CMDMX open on a copy of *Kerk*; its Output screen sends Art-Net to the network, no Eurolite line on.
- [ ] Mac 1: **Network** (beside Remote): a test password of 8 or more characters, port 7322, **Turn on**. It reads
      "On", Mac 1's name and its address (write the address down).
- [ ] Mac 2: the installed CMDMX started on its own engine: the status bar reads Engine online, `pgrep -l
      cmdmx-daemon` on Mac 2 shows one engine.

## Connect (LNK-13, 14)
- [ ] Mac 2: **File › Connect to a Mac…** lists Mac 1 by name (Bonjour), with no address typed.
- [ ] A wrong password: the sheet says "Wrong password"; Mac 2 still runs its own show and engine.
- [ ] The right password: the sheet closes, the status bar reads **On** with Mac 1's name. On Mac 2, `pgrep -l
      cmdmx-daemon` finds nothing: Connect stopped the bundled engine, so only Mac 1 sends DMX. Mac 1's Network
      screen lists Mac 2 by name and address, and the message history says "<Mac 2> connected".
- [ ] Wait 30 s: still no engine on Mac 2 (losing nothing starts nothing, REL-31).

## One console from two Macs (LNK-07, 08, 09)
- [ ] A fader on Mac 2 moves on Mac 1 within a moment, and one on Mac 1 moves on Mac 2.
- [ ] A selection made on Mac 2 shows on Mac 1, and the other way round.
- [ ] A group recorded on Mac 2 shows on Mac 1; a cue recorded on Mac 1 shows on Mac 2.
- [ ] Undo on Mac 1 takes back the last of those, whoever made it; it goes on Mac 2 too.
- [ ] What stays per Mac: another workspace, the day theme and the keypad switched on Mac 2 do not change Mac 1.
- [ ] A surface on Mac 1 (the Stream Deck or the BCF2000, if one is on the desk) works for the console; plugged into
      Mac 2 it does nothing.

## Lock and the assistant (LNK-15)
- [ ] Lock with a code from Mac 2: both Macs show the lock cover and refuse changes; the code unlocks it from Mac 1.
- [ ] The assistant's switch on Mac 2 shows on Mac 1 and the other way round.

## Files (LNK-10, 11, 12)
- [ ] Mac 2's Show screen reads "Shows on <Mac 1>" and lists Mac 1's shows.
- [ ] Import GDTF… on Mac 2 with a file from Mac 2's disk: the profile is in Mac 1's library.
- [ ] Media import on Mac 2 is disabled and says "Do this on <Mac 1>".

## The network goes (LNK-14, 17)
- [ ] A cue with a long fade (20 s or more) started from Mac 1. Turn Wi-Fi off on Mac 2 for 30 s: Mac 1's Output
      screen (its DMX view) goes on changing and the fade ends as it would; Mac 2's status bar reads "<Mac 1>
      offline: retrying".
- [ ] Wi-Fi back on: within a few seconds Mac 2 is on Mac 1 again and shows the console as it is now.
- [ ] Mac 1 has no engine change and no warning from the drop, only "<Mac 2> left" and "<Mac 2> connected".

## Leaving (LNK-14)
- [ ] Quit on Mac 2: it asks and says Mac 1 keeps running. Quit: Mac 1 runs on, its Art-Net goes on, its Network
      screen no longer lists Mac 2.
- [ ] Start CMDMX on Mac 2 again: it connects to Mac 1 by itself.
- [ ] **File › Use this Mac's engine** on Mac 2: Mac 2 starts its own engine (Engine online, one `cmdmx-daemon`).
      Mac 1 runs on.
- [ ] Mac 1: **Network › Turn off**. Mac 2's Connect sheet no longer lists it.

Afterwards: delete the test password's Keychain item *CMDMX link* on Mac 2 (Keychain Access), so a later connect
asks again.
