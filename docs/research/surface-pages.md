# Research: a control surface on a page of its own (2026-12-23, P1-48)

Input for IDEA-95 (`specs/modules/control-surfaces.md` CTL-79..87). Two research agents read the vendors' public manuals,
support pages and forums on 2026-12-23. What the pages read do not say is marked *not documented*; a finding that comes only
from a search summary says *(summary)*. Judgements are ours and say so.

## Summary
- **Titan (wings), MagicQ, Eos and Onyx let a block of faders stand on another page than the main one.** In all four the
  block's page keys then turn that block. On grandMA3 we found no page per wing.
- **The model they share:** each block either follows the main page or has a page of its own.
- **Onyx has no "lock a controller to a page" that we could find.** What it does have since 4.8 is a *Wing ID* per device,
  and devices with different IDs keep banks of their own. That is probably what the owner remembers; we cannot confirm it.
- **A MIDI controller as such a block is documented nowhere we read.** Titan and Onyx bind MIDI to the console's own
  handles or to a cue list; Eos and Onyx do give each OSC client a bank of its own.
- **What a page-locked playback does on such a block** is documented nowhere.

## Avolites Titan
Sources: [Fader wings](https://manual.avolites.com/docs/18.0/about-the-consoles/fader-wings/),
[Mobile Wing](https://www.avolites.com/product/titan-mobile-wing/),
[Cue playback](https://manual.avolites.com/docs/cues/cue-playback/),
[Playback options](https://manual.avolites.com/docs/cues/playback-options/),
[Playback controls](https://manual.avolites.com/docs/running-the-show/playback-controls/),
[Triggering](https://manual.avolites.com/docs/running-the-show/midi-dmx-or-audio-triggering/),
[User settings](https://manual.avolites.com/docs/system-settings/user-settings/),
[Multi-user](https://manual.avolites.com/docs/titan-basics/multi-user-operation/).
- **What:** the Mobile Wing has paging of its own (the maker's page), each fader row of the Tiger Touch Wing pages alone,
  and the Virtual Faders window has its own page roller. On a D9-330 the wing shares its handles with the left faders.
- **Shown:** page legends on the roller; a workspace window shows the wing's legends.
- **Faders on a page change:** the user setting *Playback Paging*. *Never Hold*: motors go to the new page, a fader without
  a motor has to match the level first. *Always Hold*: a raised fader keeps its old playback until it is at zero.
- **Locks:** a handle can be on every page, or on the pages where its place is empty. On a wing: *not documented*.
- **MIDI:** a learned fader acts as one of the console's playback faders; a page of its own is *not documented*.
- **Stored:** Playback Paging with the user; the wing's page *not documented*.
- **Good:** separate pages in hardware. **Bad:** the manual hardly explains them.

## Obsidian Onyx
Sources: [Wing IDs](https://support.obsidiancontrol.com/Content/Onyx_Manual/Hardware_Assignment_Settings/Wing_ID_s.htm),
[Local DMX menu](https://support.obsidiancontrol.com/Content/Onyx_Manual/Hardware_Assignment_Settings/Local_DMX_Menu.htm),
[Banks](https://support.obsidiancontrol.com/Content/Onyx_Manual/Playback/Main_Playback_Pages_(Banks).htm),
[Cue macros](https://support.obsidiancontrol.com/Content/Onyx_Manual/Playback/Cues_and_Cuelists/Modifying_Cues/Cue_Macros/Cue_Macros.htm),
[Release notes](https://support.obsidiancontrol.com/Content/Support/Downloads.htm), forum threads
[8246](https://forum.obsidiancontrol.com/t/8246), [8850](https://forum.obsidiancontrol.com/t/8850),
[8877](https://forum.obsidiancontrol.com/t/8877), [8990](https://forum.obsidiancontrol.com/t/8990).
- **What:** a Wing ID per device, and for the playback bar on the screen. The same ID means shared banks (the default for
  some pairs), another ID means its own. Up to 15 OSC devices, each with its own ID and bank (forum, staff).
- **Shown:** the ID at the bottom of the display (release notes).
- **Motors** follow the bank (release notes). Pick-up and where the choice is stored: *not documented*.
- **MIDI:** through macros on cue lists; the BCF2000 example (forum, staff) names cue lists, not places in a bank.
- **Good:** simple, and visible. **Bad:** devices that share by default surprise people.

## ChamSys MagicQ
Sources, all from the [1.9.9 manual](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/playback.html): playback, quick
start, settings, motorisation, troubleshooting.
- **What:** each wing row is *tied* to a set of page keys: the main ones (the default) or its own.
- **Where:** a "Tie" field per row in the setup. The wing's display shows the page number for a moment on a change.
- **Page keys:** turn the rows tied to them. Rows and wings can all stand on different pages.
- **Faders:** one that does not match stays in pick-up until it does; motors move.
- **Stored:** *not documented* for ties. A stack on page 1 can show on pages where its place is empty.
- **Good:** one clear question, "whose page keys do I follow". **Bad:** together with page holdover, many states.

## ETC Eos
Sources: [Fader pages](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/13_Cue_Playback/Changing_Fader_Pages.htm),
[v3.1](https://www.etcconnect.com/products/consoles/eos-consoles/explore-eos-v3-1.aspx),
[Paging of wings](https://support.etcconnect.com/ETC/Consoles/Eos_Family/Eos_Ti/Paging_of_Fader_Wings_and_Internal_Faders_on_Eos_Ti),
[Show control guide](https://media.musson.com/mti/docs/e/o/eosfamily_showcontrol_userguide_revc.pdf) (2017).
- **What:** *Wing Paging Groups* in the device setup; a group pages together, the others stay. By default the console's own
  faders are one group and the wings another (summary).
- **OSC:** a client asks for a fader bank with its own page; names and levels come back per bank.
- **Motors** go to the position they had on that page. Where groups are stored: *not documented*.
- **Good:** one rule for all hardware, and a remote that has its own page. **Bad:** buried in the device setup.

## grandMA3
Sources: [Executor](https://help.malighting.com/grandMA3/2.3/HTML/executor.html),
[Fix](https://help.malighting.com/grandMA3/2.3/HTML/keyword_fix.html),
[Window settings](https://help.malighting.com/grandMA3/2.0/HTML/wvm_settings.html),
[OSC](https://help.malighting.com/grandMA3/2.2/HTML/osc_touchosc.html), forum threads
[6172](https://forum.malighting.com/forum/thread/6172-executor-button-wings/) and
[5447](https://forum.malighting.com/forum/thread/5447-feature-request/), a community library's
[readme](https://raw.githubusercontent.com/sstaub/gma3/main/README.md).
- **What:** a *Wing ID* picks which columns a wing covers, not its page. A page per wing: *not documented*; a forum user
  asked for it in 2021. A window has a page setting; whether it can stand still is *not documented*.
- **Instead:** *Fix* keeps an executor in sight on every page, and a remote can name page and executor in its address,
  which our `fader 4.1` does too.
- **Bad:** a second row of faders on page 4 takes plugins or hand-made addresses.

## Lightkey
Sources: [Release notes](https://lightkeyapp.com/en/releasenotes), [Specs](https://lightkeyapp.com/en/specs).
- Bindings per controller, with feedback to motor faders, and an action that selects a Live page. A controller on a page of
  its own: *not documented*. The user guide was not read.

## QLC+
Sources: [Frame](https://raw.githubusercontent.com/mcallegari/qlcplus/QLC+_4.14.3/resources/docs/html_en_EN/vcframe.html),
[Slider](https://raw.githubusercontent.com/mcallegari/qlcplus/QLC+_4.14.3/resources/docs/html_en_EN/vcslider.html),
[Tutorial](https://raw.githubusercontent.com/mcallegari/qlcplus/QLC+_4.14.3/resources/docs/html_en_EN/tutorial-multipage.html).
- Each frame of the Virtual Console has pages and page keys of its own, so two frames can stand on two pages (our reading).
  Screen and controller share a frame's page, so the controller cannot differ from the frame it plays.
- A slider can wait until the outside fader reaches its value. **Bad:** everything is laid out and bound by hand.

## What the spec borrows, and what it leaves
| Idea | From | In the spec |
| --- | --- | --- |
| A surface follows the main page or has its own | MagicQ's tie, Eos's groups, Onyx's Wing ID | CTL-79 |
| Its page keys turn only that surface | Titan wings, MagicQ, Eos, Onyx | CTL-81 |
| Match the level before a fader without a motor acts | Titan, MagicQ | CTL-13, kept in CTL-83 |
| A page per OSC client | Eos, Onyx | CTL-85 |
| The names of the other row on the screen | Titan's wing window | UI-113 |
| Following is the default for every surface | Onyx (as a warning: sharing that surprises) | CTL-79, CTL-87 |

Left out, on purpose: numbered groups of surfaces (Eos, Onyx) for the few surfaces a Mac has; a fader that keeps its old
playback after a page change (Titan's *Always Hold*); a page per window on the screen (grandMA3).
