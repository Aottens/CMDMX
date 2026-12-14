# Research: a volunteer screen in other consoles (2026-12-14, P2-18)

Input for IDEA-83, Easy mode (`specs/modules/easy.md`). Four research agents (run before `research.md` RSC-04 set
the limit at three) read the vendors' online manuals,
workbooks and release notes on 2026-12-14. Where a page could not be read (404, 403, a PDF that did not extract) the
finding comes from a search summary and says so; what no source says is marked *not documented*. The question for
every product: what the feature is, how the LD builds it, what a volunteer sees and does, how you get in and out, and
what is good or bad for a volunteer.

## Summary
- **Nobody has exactly this.** Titan's *Venue Mode* and MagicQ's full-screen *Execute Window* come closest: an LD
  prepares a restricted screen, the console can start in it, and a password leads out. Lightkey locks its Design view
  so only Live remains. QLC+ has a kiosk start. Onyx has no lockout at all, and its users ask for one.
- **Layouts are free canvases everywhere** (QLC+, Eos Magic Sheets, Lightkey Live, MagicQ on a grid it sizes). They
  are flexible and they put layout work on the LD. Nobody documents a fixed "sections of equal tiles" model.
- **Exclusive looks** exist as QLC+'s *Solo Frame*: one button on at a time in a frame. Titan and CMDMX do it per
  playback (playback groups), which an LD sets in another place.
- **Limits on levels** exist as QLC+'s slider low/high limits. No product gives a volunteer colour within limits.
- **Leaving** is a password in Titan, MagicQ, Lightkey (also Touch ID) and grandMA3 (a login); a key press without a
  code in Eos (Shift + Displays) and QLC+ (a close button). Titan has a master code; MagicQ has none ("call your
  dealer").
- **Playback goes on** in every lock: Titan says so explicitly, and Eos shows a "still live" indicator.
- **The best volunteer screen is none**: Lightkey cues fired from ProPresenter slides by MIDI.

## Avolites Titan
Sources: [User settings](https://manual.avolites.com/docs/system-settings/user-settings),
[Running the show](https://manual.avolites.com/docs/running-the-show),
[Remote control](https://manual.avolites.com/docs/remote-control).
- **Feature:** no simple mode; the closest is **Lock with Venue Mode**. The LD saves a workspace and picks it as the
  *Venue Mode Workspace* in User Settings › Lock. *Lock on Startup* can start the console in Venue Mode (needs a
  Programmer Password); a Startup Show is set on the Disk menu.
- **Volunteer:** hardware controls off; only playback-type windows (playbacks, active playbacks, virtual faders,
  playback groups, DMX, visualiser); fixture selection off but **quick palettes still work**; menu changes off.
  Toggle or hold, exclusive groups and limits in Venue Mode: *not documented*.
- **In and out:** Avo + Lock and a password; a separate **Venue Mode password** unlocks the full lock into Venue Mode;
  a saved Programmer Password unlocks everything; the Avo master code always unlocks. The lock is operational and
  does not protect the show file. A lock-screen image can be set.
- **Titan Remote:** a phone/tablet app with its own programmer and a fixed layout; no restricted mode documented.
- **Good:** boots into the restricted screen; two passwords; output and running playbacks never stop.
  **Bad:** a workspace of console windows, not a screen made for a layperson; the volunteer loses the hardware.

## Obsidian Onyx
Sources: [Lock surface thread](https://forum.obsidiancontrol.com/t/lock-surface/5111),
[Views](https://support.obsidiancontrol.com/Content/Onyx_Manual/Views_and_Workspaces/Views.htm),
[Playback](https://support.obsidiancontrol.com/Content/Onyx_Manual/Playback/Manual_Playback.htm).
- **Feature:** no simplified mode, user rights or lock; staff on the forum say there is no record lockout and point
  to *Onyx Manager*, a custom touch panel for "DJs or bar managers" that can start at launch (details *not
  documented*).
- **LD:** views of windows on layouts, scaled to any screen; a workspace must be unlocked to edit (*Unlock and Edit*,
  *Lock Workspace*), which guards the layout only, with no password.
- **Good:** touch-first, scales across screens. **Bad:** nothing stops a volunteer reaching programming.

## ChamSys MagicQ
Sources (the full pages redirected; from search summaries of the official pages):
[Execute window](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/execute.html),
[Execute (secure)](https://secure.chamsys.co.uk/help/documentation/magicq/execute.html),
[Remote control](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/remote_control_console.html).
- **Feature:** *Simple* mode is a simplified programming UI, not a lockdown. The volunteer screen is the **Execute
  Window run full screen**: Setup's *Run in Execute Window* starts MagicQ in it.
- **LD:** View › Design sets a grid size and places items **linked** from other windows (groups, palettes, FX,
  macros, cue stacks, playbacks); a cue can be recorded into an empty cell; a cell is a button or a fader;
  ASSIGN SPECIAL adds playback info, rate and release. Phones about 5 × 5, iPads 10 × 10 or 12 × 12.
- **Volunteer:** buttons and faders on the grid; toggle or hold, exclusive groups and limits *not documented*.
- **In and out:** *Set Password*; closing the window asks for it or shuts down; a *Key Lock* cell locks the buttons
  until the password. No master password (a forgotten one means the dealer). Loopholes: *view max* skips the
  password; on a Mac or PC the full-screen buttons need a PC Wing (per the summary).
- **Good:** nothing else to touch; links follow the show. **Bad:** hand layout; loopholes; no recovery.

## grandMA3
Sources: [Users and profiles](https://help.malighting.com/grandMA3/2.5/HTML/users_and_profiles_configuration.html),
[2.5 release notes](https://help.malighting.com/grandMA3/2.5/HTML/rn_otherenhancements-2-5.html),
[Login keyword](https://help.malighting.com/grandMA3/2.2/HTML/keyword_user.html).
- **Feature:** rights per user, Admin › Setup › Program › Presets › **Playback** (runs the show, stores nothing) ›
  View (no programmer). A user's screen configuration loads at login: the restricted view.
- **LD:** creates a user with a password, profile, rights level and screen configuration.
- **In and out:** log in as another user; whether a Playback user can step up without an Admin password is *not
  documented*.
- **Good:** "runs, stores nothing" by construction; the layout belongs to the role. **Bad:** heavy for a small venue.

## ETC Eos, ColorSource and architectural stations
Sources: [Eos L2 workbook v3.3](https://www.etcconnect.com/uploadedFiles/Main_Site/Documents/Public/Video_Tutorial/Eos_Family_L2_Enhanced_v3.3.pdf),
[Busking workbook](https://etcconnect.com/uploadedFiles/Main_Site/Documents/Public/Video_Tutorial/Eos%20Family%20Busking_v3.0_Wkbk.pdf),
[Object library](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/19_Magic_Sheets/Magic_Sheet_Editor/Magic_Sheet_Object_Library.htm) (search summary),
[Partitions](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/07_Setup/01_System/Partitions.htm),
[ColorSource workbook](https://www.etcconnect.com/uploadedFiles/Main_Site/Documents/Public/Video_Tutorial/CS-CSAV%20Workbook%20v3.1A.pdf),
[Mosaic touchscreen](https://www.etcconnect.com/products/architectural-systems/mosaic/accessories/5in-touchscreen-station/features.aspx) (search summary),
[EchoTouch passcode](https://support.etcconnect.com/ETC/Architectural/Echo/EchoTouch/Creating_a_Login_Passcode_for_EchoTouch).
- **Magic Sheets:** a free canvas of objects; a button can fire a cue (on its own timing), a macro, a preset or a
  console key; labels can come from cue labels. *Lock* stops pan, zoom and editing; *Limited Expand* (full screen)
  hides the rest and can switch off the keyboard and lock the fader page; **three flashing dots** show the console is
  live. Leaving is Shift + Displays, no code. No per-object lock.
- **Partitions** limit channels per user; playback faders are global (an older forum post).
- **ColorSource:** looks recorded onto faders, 10 pages; *Simple Mode* makes four faders four playback memories. No
  layout editor; what its Lock blocks is *not documented*.
- **Mosaic, Paradigm, EchoTouch:** architectural touch stations with only the buttons the designer chose, sold to
  houses of worship; EchoTouch has a login passcode.
- **Good:** touch canvas, one tap can do several things, the live indicator. **Bad:** the lock guards the sheet, not
  the console; no code to leave.

## Lightkey
Sources: [Release notes](https://lightkeyapp.com/de/releasenotes), [Tech specs](https://lightkeyapp.com/en/specs),
[Help](https://lightkeyapp.com/it/help), [External control](https://lightkeyapp.com/help/excon) (search summary),
[ProPresenter tutorial](https://renewedvision.com/tutorials/propresenter-lightkey-controlling-lighting-software-with-propresenter-7).
The User Guide PDF's *Lock Lightkey* chapter could not be read.
- **Feature:** the Live view holds cue lists, cue buttons and presets on a free surface with frames and labels. Since
  5.5 a **lock** can hide the Design view, the HUDs and the Preset Palette, so only Live is left; a cue may be marked
  *Requires unlocked app*. Locked with a password, Touch ID or an Apple Watch.
- **Volunteer:** Live only; toggle or hold, exclusive groups and limits *not documented*.
- **Remote:** no official iOS app; TouchOSC, or an iPad as second screen.
- **Church use:** ProPresenter fires a Lightkey cue by MIDI from a slide, so the volunteer touches no lighting at all.
- **Good:** hides programming; Touch ID is quick. **Bad:** a lock setting on the normal Live view, not a screen made
  for volunteers; thinly documented.

## QLC+ Virtual Console, LightJams
Sources: [Virtual Console](https://sources.debian.org/data/main/q/qlcplus/4.14.1-1/resources/docs/html_en_EN/virtualconsole.html),
[Button](https://sources.debian.org/data/main/q/qlcplus/4.14.1-1/resources/docs/html_en_EN/vcbutton.html),
[Solo Frame](https://sources.debian.org/data/main/q/qlcplus/4.14.1-1/resources/docs/html_en_EN/vcsoloframe.html),
[Slider](https://sources.debian.org/data/main/q/qlcplus/4.14.1-1/resources/docs/html_en_EN/vcslider.html),
[Kiosk mode](https://sources.debian.org/data/main/q/qlcplus/4.14.1-1/resources/docs/html_en_EN/kioskmode.html),
[LightjamsPAD](https://www.lightjams.com/pad.html).
- **QLC+:** a free canvas of widgets (button, slider, cue list, frame, solo frame, …). A button toggles, flashes,
  toggles blackout or stops all. A **Solo Frame** lets one of its buttons be on at a time. A slider can be a
  submaster for its frame, with **low and high limits**. **Kiosk mode** (`-k -p -f`) shows only the console,
  operating, full screen; the only way out is a close button (`-c`), no code.
- **LightJams:** a perform panel with a grid of sequences, Go/Back, master and speed; no lock found.
- **Good:** exclusive looks and a capped master without any logic for the volunteer. **Bad:** no code to leave; a
  free canvas is work for the LD.

## What Easy borrows, and what it leaves
| Idea | From | In `easy.md` |
| --- | --- | --- |
| Start straight in the volunteer screen | Titan *Lock on Startup*, MagicQ *Run in Execute Window*, QLC+ kiosk | EZY-10, EZY-11 |
| Only playback, programming unreachable | Titan Venue Mode, Lightkey lock, grandMA3 *Playback* right | EZY-09, EZY-12 |
| Tiles link to show objects, so they follow edits | MagicQ Execute items, Eos cue labels | EZY-01, EZY-03 |
| One look on at a time in a section | QLC+ Solo Frame | EZY-06 (`solo`) |
| A capped level for the volunteer | QLC+ slider limits | EZY-08 (`max`) |
| A code to leave, with a master code | Titan passwords and master code; not MagicQ's "call the dealer" | EZY-13 |
| No way around the code | MagicQ's *view max* loophole, Eos's Shift + Displays | EZY-12 |
| Output and running playbacks never stop | Titan lock, Eos live dots | EZY-09, EZY-12 |
| Editing gated from running | Onyx *Unlock and Edit*, Eos lock | EZY-14 |
| Per screen, not per console | grandMA3 per-user screen configuration | Definitions, EZY-15 |
| Behaviour in the engine, so a phone can show it later | MagicQ remote grids | EZY-04, EZY-16 |

Left out, on purpose: a free canvas (QLC+, Eos, Lightkey; work for the LD, breaks on another screen); quick palettes
in Easy (Titan; colour is the programmer's); users and rights (grandMA3; heavy); a per-cue "requires unlocked" flag
(Lightkey; Easy shows only what the LD put there); macro buttons that do several things (Eos; later); MIDI triggers
from presentation software (Lightkey; CMDMX's MIDI layer, CTL, already fires playbacks, so it needs no Easy work).
