# Research: operating from a tablet (2026-12-16, P2-19)

Input for IDEA-06, the web remote (`specs/modules/remote.md` RMT-17..33). Three research agents read the vendors' manuals,
store listings and platform documentation on 2026-12-16. What a source does not say is marked *not documented*; a
finding that comes only from a search summary says *(summary)*, and one from an agent's general knowledge *(unsourced)*.
The volunteer screens on the consoles themselves are in `easy-mode.md` and are not repeated here.

## Summary
- **Only MagicQ has a volunteer's tablet:** per user, the app can be *Exec Only*, just the grid the LD prepared. That is
  our Easy page. grandMA3 reaches it with a user that has *Playback* rights and a screen layout of its own.
- **Two browser remotes exist:** grandMA3 streams a console screen; QLC+ serves its Virtual Console as a page. Titan,
  MagicQ, Eos and Onyx use apps. Lightkey has nothing of its own: TouchOSC over OSC or MIDI.
- **No vendor documents what a held button or a dragged fader does when the tablet drops.** Nor what the console lock
  does to the remote. Those choices are ours. QLC+'s page code has no way to release a flash whose release was lost.
- **Showing the connection** is done well by Titan only: a bar that is green, orange above 250 ms, red above 1 s.
- **Nobody documents encryption.** The advice everywhere is a closed, secured Wi-Fi.
- **An old iPad** is the hard limit: an iPad mini 1 stops at iOS 9.3.5, where a page needs old-style script and layout.

## Avolites Titan
Sources: [Setting up the remote](https://manual.avolites.com/docs/remote-control/setting-up-the-remote),
[Operating the remote](https://manual.avolites.com/docs/remote-control/operating-the-remote),
[Remote App FAQ v17](https://www.avolites.com/app/uploads/2024/10/v17-Titan-Remote-App-FAQ.pdf),
[App Store](https://apps.apple.com/ky/app/titan-remote/id688791174) (summary),
[WebAPI](https://api.avolites.com/19.2) (summary; pages not opened).
- **Connect:** an iOS or Android app finds the console or takes an IP address. No password step is described; whoever
  is on the Wi-Fi can control the console (summary).
- **Operate:** keypad, wheels, palettes, recording, and touch buttons for cues in the Playbacks window. Playback faders
  and executor buttons are not on it. No way to limit it is documented; its windows are fixed.
- **Layout:** several windows at once on a tablet, portrait only on a phone.
- **Loss:** the coloured title bar with the response time. After a short loss legends can be missing until the page is
  changed. A held button, sleep and the lock: *not documented*.
- **Several remotes:** each has its own programmer, which keeps its output until someone clears it.
- **Web API:** plain HTTP on 4430, off by default (summary); authentication *not documented*.
- **Good:** you see how good the connection is. **Bad for a volunteer:** the whole programmer, no login, no faders.

## ChamSys MagicQ
Sources: [Remote control](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/remote_control_console.html),
[System management](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/system_management.html),
[App Store](https://apps.apple.com/gb/app/magicq-remote-control/id896639862),
[Manual IP](https://info.chamsyslighting.com/article/547-connect-the-remote-app-to-a-console).
- **Connect:** an app (iOS 14 or later), switched on at the console; a QR code on the MQ50 and MQ70. The login is the MagicQ
  user's; with no user set it is open (summary).
- **Operate:** per user the app is off, full, or **Exec Only**: only the Execute Window. Faders with multitouch.
- **Loss:** the app keeps the screen awake. A held button or fader, reconnect and the lock's effect on the app: *not
  documented*. Several remotes: *not documented*; the manual advises one network interface at a time.
- **Good:** Exec Only is a volunteer's tablet. **Bad:** the network setup; open when no user is made.

## grandMA3
Sources: [Web Remote 2.5](https://help.malighting.com/grandMA3/2.5/HTML/network_webremote.html),
[Users](https://help.malighting.com/grandMA3/2.5/HTML/users_and_profiles_configuration.html),
[User rights](https://help.malighting.com/grandMA3/2.2/HTML/keyword_user.html) (summary).
- **Connect:** any modern browser at `<station>:8080`, or a QR code. A login with a console user; the default is *Remote*;
  Admin cannot log in. The password may stand in the URL, which exposes it.
- **Operate:** a picture of a console screen, with that user's rights and layout. Resolution can be capped.
- **Several:** at most 5 devices on onPC, 2 on a console; the station lists each device with its browser.
- **Loss, lock, HTTPS:** *not documented*.
- **Good:** no app; the role decides. **Bad:** a console screen on a tablet, so the LD must lay it out for touch.

## ETC Eos
Sources: [Eos Apps](https://www.etcconnect.com/Support/Apps/Eos-Apps.aspx),
[Wireless setup](https://support.etcconnect.com/ETC/Consoles/Console_Apps/How_to_Set_Up_Your_Wireless_Network_for_iRFR_or_aRFR_Classic_with_Eos_Family_Consoles),
[Interface protocols](https://www.etcconnect.com/webdocs/Controls/IonOnlineHelp/en-us/Content/31_Eos_Configuration_Utility/01_Network_Settings/Interface_Protocols.htm).
- **Connect:** iRFR and aRFR, with the console's name as password; the Classic apps have left the stores. Third-party
  apps use OSC (TCP 3032), authentication *not documented*. No web page found.
- **Operate:** most of programming and playback, no Magic Sheets (summary). No limit per user documented.
- **Advice:** an isolated network; keep the Wi-Fi out of the show's own path; multicast DMX data slows the remote.
- **Good:** honest network advice. **Bad for a volunteer:** a programmer's remote.

## Obsidian Onyx
Sources: [Onyx Remote](https://support.obsidiancontrol.com/Content/Onyx_Manual/Networking/Onyx_Remote.htm),
[OSC](https://support.obsidiancontrol.com/Content/Onyx_Manual/Networking/OSC.htm),
[App Store](https://apps.apple.com/us/app/onyx-remote/id338679276) (summary).
- An iPhone app, off by default, one passcode (the manual says to change the default); focus, cues and fixture tests.
  TouchOSC for main playbacks. No tablet layout, no browser access found. Loss and lock: *not documented*.
- **Good:** off until switched on. **Bad:** a phone app only.

## Lightkey
Sources: [External control](https://lightkeyapp.com/help/excon) (summary), [Specs](https://lightkeyapp.com/en/specs) (summary).
- No app or web page of its own. TouchOSC over OSC, or over MIDI with a helper on the Mac; the LD draws the layout and
  binds each control. Login, loss and several clients: *not documented*.
- **Good:** any layout. **Bad:** a second paid app to lay out and bind by hand; over UDP a lost network is silent.

## QLC+
Sources: [Web interface](https://qlcplus.org/docs/html_en_EN/webinterface.html), the page's script on GitHub (read for
behaviour), forum threads [57385](https://forum.qlcplus.org/viewtopic.php?p=57385) and
[75759](https://forum.qlcplus.org/viewtopic.php?p=75759) (summary).
- **Connect:** `-w` serves pages on 9999, `-wa` adds a login; with `-wa` and no admin made, nobody is asked anything.
  Levels: everything, Virtual Console with Simple Desk, or **Virtual Console only**. The manual says there is no HTTPS.
- **Operate:** the Virtual Console as laid out on the console, so a phone gets the same layout (unsourced).
- **Loss:** the page tries again every second. Press on touch, release on lift; no handler for a cancelled touch and no
  heartbeat, so a lost release can stay on. Users report iPads that disconnect.
- **Good:** levels per login, no app. **Bad:** nothing on the page says it is offline.

## The iPad as a platform
- **Last iOS per model** ([list](https://en.wikipedia.org/wiki/List_of_iPad_models)): iPad 2 and mini 1: 9.3.5 (9.3.6
  cellular); iPad 4: 10.3; Air 1, mini 2 and mini 3: 12.5; Air 2 and mini 4: 15.8; later ones run current versions.
- **Safari support** (caniuse): WebSocket 6; CSS custom properties partly 9.3, fully 10; CSS grid 10.3; async/await 11;
  Pointer Events 13; flexbox gap 14.5; Wake Lock 16.4. So at 9.3: ES5 script, flexbox, touch events.
- **Wake Lock needs HTTPS** ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/Screen_Wake_Lock_API)), so a page over
  plain HTTP cannot keep the screen on. Settings › Auto-Lock › Never can; the silent-video trick has mixed reports.
- **Guided Access** pins an iPad to one app behind a passcode ([Apple](https://support.apple.com/en-us/111795)).
- **Home screen:** the app on the home screen has storage of its own, so it logs in once more
  ([WebKit 181849](https://bugs.webkit.org/show_bug.cgi?id=181849), summary). Full screen over plain HTTP: from general
  knowledge yes (unsourced); the run checks it.
- **Sleep:** the page is suspended and its socket is usually dead on waking, without a clean close (summary). A new socket
  can hang while connecting ([WebKit 308073](https://bugs.webkit.org/show_bug.cgi?id=308073), summary), so a page needs a
  timeout of its own.
- iOS 18's Local Network question and a cancelled touch on a system gesture: *not confirmed*; the run checks both.

## What the web remote borrows, and what it leaves
| Idea | From | In `remote.md` |
| --- | --- | --- |
| A login that opens only the LD's grid | MagicQ *Exec Only*, QLC+ *Virtual Console only* | RMT-17..19 |
| A browser instead of an app, a QR code | grandMA3, QLC+ | RMT-17, 31 |
| The page shows whether the connection is alive | Titan's title bar | RMT-20, 23 |
| A limit on devices | grandMA3 | RMT-26 |
| Off until switched on, no default password | Onyx, MagicQ (as a warning: open without a user) | RMT-17 |
| Nothing that can hang on a lost release | QLC+ (as a warning) | RMT-24 |
| Closed network, said plainly | ETC, Avolites | RMT-29, 32 |

Left out, on purpose: a streamed console screen (grandMA3; heavy, made for a mouse or a desk); a programmer on the
tablet (Titan, Eos); a password in the URL (grandMA3); users and rights (IDEA-34); the silent-video trick.
