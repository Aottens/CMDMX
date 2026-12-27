# ColourmotionDMX — Decision Log until 2026-12-27

History, closed on 2026-12-27, newest at top; it is not changed any more, and CI fails a PR that does. Later decisions are
files in `records/decisions/`; `scripts/records.py decisions [<word>]` lists both. Long-form records live in `specs/ADRs/`.

---

## 2026-12-26 — More 0.x releases before 1.0, each with a theme; effects first (owner)

**Decision:** 1.0 is not near: much more ships before it (owner: "we gaan nog veel voor v1 uitbrengen"). The next milestone
release, 0.15.0, has effects as its theme: FIX-192 (merged), FXL-01..05 and DIP-01..03; small fixes that are done ride along,
FIX-140 among them. Proposed after it, order and contents still open: 0.16.0 playing live (IDEA-97, IDEA-98, SPG-01..03),
0.17.0 tempo and music (IDEA-16, the timeline), 0.18.0 rooms and lamps (HAZ-01..03). A tag still comes only on the owner's
word (2026-11-14).

**Alternatives considered:** a short list that leads straight to 1.0, with tempo from Ableton and the timeline after it.

**Reasoning:** the console already runs services, so 1.0 has no date to meet. A theme gives each release something to try in
use, and what the owner finds there decides the next one.

**Reversal trigger:** an outside event that needs a 1.0 by a date.

---

## 2026-12-26 — Effects that dip, and one large Effect window (FX-95..112, SHW-54, IDEA-99, IDEA-100)

**Decision (owner):** a dimmer effect on a playback can take light away from what other playbacks give. It is a step of its own in
the merge: after highest wins, before the masters. A lamp held by hand is not dipped: it stays at the level it was set to, and jumps
there at once. The Effect window takes the whole right half, with the running effects as a row on top. Both come before 1.0.
**Alternatives:** the lamp in hand dips along, which never jumps but cannot be kept still; four windows as now, with a small drawing and
scrolling; the dip or both after 1.0; for the dip itself, one that takes over by priority or last action as on Hog and Onyx.
**Reasoning:** on a look at full an effect that adds does not show, and a relative one shows only half its wave and lights dark lamps.
What the operator sets by hand wins everywhere else too.
**Reversal trigger:** operators who find the stage dark and do not see why, or who want a lamp in hand to keep dipping.

---

## 2026-12-24 — The owner answers choices instead of approving specs (CHO-01..12, IDEA-96)

**Decision (owner):** gate 1 is no longer reading and approving a spec. The owner gets at most three choices on a Dutch card he can
answer on his phone, an agent that did not write the spec reads its text, and after the build he sees the situation he chose about.
**Alternatives:** a summary above every spec, which still asks him to approve a text; no gate at all; the risk gate letting
spec changes merge by themselves, left open in `choices.md`.
**Reasoning:** the specs hold about 194 000 words, more than one person can check by reading. What only
he knows is what an operator should see; whether a text contradicts another is better found by a reader that looks for it.
**Reversal trigger:** a defect in a show that the spec described and the card did not mention, or cards he answers without reading.

---

## 2026-12-24 — Locate opens a closed shutter; a playback group fades a Mode 1 look out (PRG-38, PBK-25, FIX-175, FIX-176)

**Decision (owner, after the LD run on 0.14.0):** Locate sends a shutter that rests in a dark range to its first open range. A look put
out by its playback group goes as if its fader had gone to 0: in fader mode 1 its intensity fades over its fade-out time, in modes 0 and 2 at once.
**Alternatives:** change the shutter's default at import (LIB-18), which also lights a look with only a Dimmer, kept for later; Titan's way
for groups, where by default each playback fades by its own release time whatever its fader mode.
**Reasoning:** Locate that leaves a lamp dark does not locate it. The manual already said "as if its fader had gone to 0", and a hard cut
between two looks of a service is not what an operator with fade times set expects.
**Reversal trigger:** a lamp that Locate starts strobing or moving, or operators who want a group change to be a cut in mode 1.

---

## 2026-12-23 — Haze becomes a level; fader mode 2 stays as it is (PBK-17, PBK-25, IDEA-94)

**Decision (owner):** a hazer that stays on with its fader at 0 is mended at the hazer: its output becomes a level as a dimmer is
(`fixture-library.md` LIB-52..56). What a Mode 2 look goes back to does not change, nor what a playback group leaves behind.
**Alternatives:** let a second Mode 2 look go back to the value from before the first, and let a group kill put a Mode 2 look's values back.
**Reasoning:** values that stay are what Titan does and what one wants of position and colour; the other way would make lamps jump when a group
changes looks. As a level, haze is off in every case, and blackout and the masters reach it.
**Reversal trigger:** operators find colour or position in the wrong place after two Mode 2 looks.

---

## 2026-12-23 — A control surface can stay on a page of its own (IDEA-95, P1-48)

**Decision (owner):** a surface follows the screen or is held on a page (CTL-79). A held surface's page keys turn only itself
(CTL-81), the screen shows the names of the held page above the strips (UI-113), and the choice is kept per Mac (CTL-87).
**Alternatives:** a page no key can change, or keys that turn the screen; only a mark on the page button; keeping it in the show.
**Reasoning:** Titan's wings, MagicQ, Eos and Onyx page a block of faders by its own keys; a BCF2000 has no names at its
faders; mappings are per Mac already (CTL-23).
**Reversal trigger:** an operator who loses the held page by a slip on a page key, or shows that each need another page.

---

## 2026-12-22 — A waiting link that falls due on a muted track lapses (TML-10, CUE-20, FIX-157)

**Decision (owner):** when the moment of a list's waiting link passes while its track on the timeline is muted, the link
is gone: also after a seek back, and also when a hand or another timeline takes the list later. One that is not due yet
stays. After an unmute the track goes where playing would have left it, as before (TML-14).
**Alternative:** run it later, when the list is taken over.
**Reasoning:** a muted track does nothing; a link kept for later started a cue in the middle of the next song.
**Reversal trigger:** an operator who mutes a track for a moment and misses the cue that was due.

---

## 2026-12-22 — The harness runs on Opus 5.6 and Sonnet 5.6; its prompts stay as they are

**Decision:** The review's orchestrator runs on `claude-opus-5-6` (ARV-03), and `review.yml` pins `claude-code-action`
to the commit that ships Claude Code 2.1.354: the first version whose aliases `opus` and `sonnet`, which the review's agents
use, mean 5.6. `CLAUDE.md` keeps naming the alias (`model: sonnet`), so build subagents follow the installed Claude Code.
No prompt text is added and no effort is set: both guides
([Opus 5.6](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-opus-5-6),
[Sonnet 5.6](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-sonnet-5-6)) say to
keep the prompts that work, add text only for a behaviour one sees, and start at `medium`, the default.
**Checked, nothing to change:** a review whose structured output fails its schema already reads as not reviewed; its schema
has only standard keywords; nothing asks for reasoning written out in a reply; nothing turns thinking off.
**Watch for, with the guides' text ready:** a Sonnet subagent that changes more than its brief or leaves something out of
its report (the diff review catches both); Opus stopping for small side effects, or reading more than the task needs;
slow test runs.
**Alternatives considered:** only the new `--model`, which leaves the review's agents on 5.5; the last release of the
action (v1.0.298, Claude Code 2.1.345), which does not know 5.6; all the guides' texts at once, which they advise against.
**Reversal trigger:** reviews read as *not reviewed*, miss what 5.5 found, or take too much of the plan: go back to
`claude-opus-5-5` and v1.0.275. When the action's next release has 2.1.354 or later, pin that release.

---

## 2026-12-21 — CMDMX takes the brand repo's masters as they are (VS8-02, BRD-20..22, 27)

**Decision:** VS8-02 builds on the owner's picks in the brand process instead of a fresh round of concepts: BRD-20 is
met by the gel book (2026-12-18) and the card (2026-12-19). `subprojects/website/brand/` holds unchanged copies of the
brand repo's masters (`Aottens/colourmotion`, `masters/`) under the names the site already uses, plus the PNGs rendered
from them (`make-images.sh`, macOS, committed); BRD-21's lone wordmark and stacked lockup are dropped, as the brand
system has neither. The app icon is the brand repo's `cmdmx.icns`; CMDMXVIZ's bundle gets `cmdmxviz.icns` (BRD-27, new).
The owner said "Ja, start VS8-02" (2026-12-21).
**Alternatives:** draw the BRD-21 set again in this repo; build the `.icns` here from the SVG; leave CMDMXVIZ without an icon.
**Reasoning:** the brand lives in its own repo (DECISIONS 2026-12-19) and every master is built there from numbers; a
second copy drawn here would drift. Each app has a mark of its own (DECISIONS 2026-12-18), so the bundled CMDMXVIZ shows
its own in the Dock.
**Reversal trigger:** the brand repo changes a master: run `make-images.sh` again and commit the copies.

---

## 2026-12-21 — Composer on the rail, Find in Patch on the maker, Dimmer first on I (FIX-143, 146, 149, owner)

**Decision:** The rail's greyed "Pixelmapper" becomes a Composer item that opens its window (UI-07); Find in Patch matches
the whole `manufacturer/model` (UI-73); on the I page the Dimmer is the first wheel (PRG-17). Owner in chat: "1. ja, klinkt
goed! 2. ja 3. ja". **Alternatives:** remove the item; keep model-only find; keep the profile's channel order.
**Reasoning:** the first service and the LD run met each as a defect. **Reversal trigger:** none foreseen.

## 2026-12-20 — CMDMX is GPL-3.0-or-later, with an additional permission for NDI and Blackmagic (IDEA-21, owner)

**Decision:** The software is licensed GPL-3.0-or-later (`LICENSE`) with an additional permission under GPL-3.0 section 7
(`LICENSE-EXCEPTION.md`): CMDMX may be linked or combined with the NDI SDK/runtime (Vizrt NDI AB) and the Blackmagic
Desktop Video/DeckLink SDK (Blackmagic Design), and their later versions, and the result conveyed, as long as the GPL is
followed for CMDMX's own code. The hardware keeps its own licences (CERN-OHL-S, CC BY-SA; HWB-09). The wording is not legal
advice; the owner may have it checked. The sister app CMVERSE gets the same licence and the same exception text.

**Alternatives considered:** MIT; a source-available licence; closed source (IDEA-21's three options).

**Reasoning:** It stays open source, and nobody can sell a closed fork. Colourmotion, as copyright holder, may still sell
paid builds (IDEA-21; its model stays open). It fits Ableton Link's GPL option and the hardware's CERN-OHL-S. NDI is closed,
and without the permission, loading `libndi` from a GPL program is unclear (ZNB-05); the same holds for DeckLink.
**What follows:** outside contributions need a contributor agreement (a CLA with copyright assignment, or DCO plus a licence
grant to Colourmotion) before code from others is accepted, if paid builds are to stay possible. Open owner question.

**Reversal trigger:** a lawyer finds the exception does not hold; or paid builds are dropped (the contributor agreement can go).

## 2026-12-19 — The brand is designed in its own repo (IDEA-88, owner)

**Decision:** From phase 7 the brand's design work (the website, social images, slides, the desk badge) happens in
`Aottens/colourmotion`, in a Claude project of its own; the brief moved there (`docs/brief.md`), with a copy of the
research. CMDMX keeps taking the assets into its apps and website (VS8-02, BRD-20..25) and the history of IDEA-88.

**Alternatives considered:** going on here, where every brand change passes the console's review gate and tracking.

**Reasoning:** the umbrella site and promo material serve three apps and none of them is the console's code; in this
repo two review rounds went to a sentence about the rivet.

**Reversal trigger:** none foreseen.

---

## 2026-12-19 — The brand's system and its home (IDEA-88, owner)

**Decision:** Phase 5 ends without a human designer's pass, and the brand lives in the public repo
`Aottens/colourmotion`: masters, the scripts that build them, Schibsted Grotesk (OFL) and the brand book. Its first
draft sets sizes, lockups, colour steps, type, icons, motion and voice (`specs/brand-brief.md` section 13). Two rules
of section 12 move with it: the rivet shows from 32 px, not 24, and the maker row of three from 48 px, not 64.

**Alternatives considered:** a designer's pass on the marks before the system (the owner chose to go on); the masters
in `subprojects/website/brand/` in this repo, which would tie CMVERSE's brand to the console's repo.

**Reasoning:** the marks are geometry on an even grid and the wordmarks are set from an open font, so they rebuild
from numbers; a repo of their own serves all three apps alike. At 24 px the rivet is 1.5 px across, too small to read as
a hole; between 32 and 48 px the row of three is too small, so the one-card maker mark covers it, as the critic found.

**Reversal trigger:** the marks fail in use at a real size (an About window, the Dock, a favicon), or a designer's
review is wanted after all.

---

## 2026-12-19 — The brand's mark is the card (IDEA-88, owner)

**Decision:** Of three sketched variants of the gel-book mark (https://claude.ai/artifact/3i7spx8wtVJsQtB3qzUpXA) the
owner chose **K, the card**: a 16 × 24 swatch on a 32 grid with the rivet hole top left and one cut per app (fader
slot 4 × 14, lens hole Ø 12, screen window 12 × 6). Two changes from the critic round ride along: the maker mark is the
three cards side by side instead of a stack, and CMVERSE takes L128 Bright Pink instead of L110 Middle Rose
(`specs/brand-brief.md` section 12). Phase 5 refines it.

**Alternatives considered:** S, the strip (10–12 × 24), the most literal swatch, whose hole and window merge at 16 px;
Q, the tile (24 × 24), the strongest at 16 px, which as an app icon becomes a coloured square with a white shape and
loses the swatch. For the maker mark: the stack of section 11, which read as a generic "layers" glyph.

**Reasoning:** K is the only variant that still reads as a gel swatch and keeps three distinct shapes at 16 px in one
colour (2 × 7, Ø 6 and 6 × 3 pixels), once every edge sits on even grid units; the independent critic ranked it first.
L110 rendered as brick-orange, close to Avolites' red and ProPresenter's orange; L128 stays a pink.

**Reversal trigger:** refinement cannot make the three cuts the products' own (they keep reading as camera, screen and
toggle), or a one-card maker mark does not hold at 16 px.

**Refined the same day (owner, phase 5 round 1):** the critic's pick of the refined cuts: two faders for CMDMX, the
lens lowered for CMDMXVIZ, now-and-next windows for CMVERSE, and the blank card with a large rivet as the small maker
mark (`specs/brand-brief.md` 12.1).

---

## 2026-12-18 — The brand's direction is the gel book (IDEA-88, owner)

**Decision:** Of three territories (board: https://claude.ai/artifact/H4jwqTwPKCUfjiaUxgiRgb) the owner chose **B, the gel
book**: each app is one LEE gel swatch with a cut of its own (a fader slot for CMDMX, a lens hole for CMDMXVIZ, a screen
window for CMVERSE), the maker mark stacks the three, and overlaps multiply as stacked filters do. Type: Schibsted Grotesk
with Fragment Mono for numbers; colour from LEE gels (L115, L132, L110) on light-table white with ink. Phase 4 draws the
marks in this direction (`specs/brand-brief.md` section 11).

**Alternatives considered:** A, the instrument (fader, encoder and GO key of the desk); D, the key grid (letters of lit
keys). A fourth, the plan from above in Kelvin whites, was cut by the critic round: it fell back into the field's dark
look.

**Reasoning:** The gel book stands furthest from the field on the positioning map (`docs/research/brand-ecosystem.md`):
colour from a real, numbered source that every lighting person knows, on a light ground where nine of eleven peers are
black. The critic's two objections (a family that differed only in colour; a fan that read as rays) were fixed before
the pick by giving each swatch its own cut and stacking instead of fanning.

**Reversal trigger:** in phase 4 the cuts do not stay distinct at 16 px in one colour, or three gels together keep
reading as a rainbow (BAN-20, BAN-43).

## 2026-12-18 — One brand for the ecosystem, without the old logo (IDEA-88, owner)

**Decision:** The owner accepted four recommendations. (1) Brand architecture is an endorsed family: CMDMX, CMDMXVIZ and
CMVERSE each get a mark of their own, built on one shared grid, typeface and colour system, with Colourmotion as the maker
("… by Colourmotion") and a maker mark of its own. (2) Claude does research, strategy, hand-constructed SVG marks and the
system; at the refinement of the chosen mark the owner decides whether a human logo or type designer does a pass. (3) The
brand lives in a public repo of its own (proposed `Aottens/colourmotion`: masters, brand book, the umbrella website); the
product repos take their assets from it; its name is confirmed before it is made. (4) VS8-02 no longer waits for the old
Colourmotion logo (amends `brand.md` owner decision 4).

**Alternatives considered:** keep waiting for the old logo; one monolithic brand where the apps are only names under
Colourmotion; separate brands per app with nothing shared; a logo bought or generated without a process.

**Reasoning:** The old logo has not turned up in two months and the website still carries a placeholder. With three apps
that run alone and together (DECISIONS 2026-12-16), each needs a face of its own and the family must still be seen as one.
A research-led process with the owner picking at each step follows how the desk's form was found.

**Reversal trigger:** the old logo turns up and the owner wants the family built on it; or a designer is hired for the
whole brand.

## 2026-12-17 — A jump on a timeline stays within 10 ms (TML-34, FIX-124, owner)

**Decision:** The limit of TML-34 stays: a jump costs at most 10 ms more than a tick, also in the largest timeline. FIX-124 makes
the engine meet it, before the Timeline window (TLB-03) is built.

**Alternatives considered:** put the limit at what a tick leaves, as the largest timeline now takes 11.7 to 15.1 ms and no frame
is late.

**Reasoning:** Dragging the playhead makes many jumps after each other, and older Macs are slower than the one it was measured on.

**Reversal trigger:** FIX-124 cannot get there without a second way of computing the state at a position.

## 2026-12-16 — An ecosystem of apps that each run alone (IDEA-87, owner)

**Decision:** The owner wants an ecosystem: CMDMX, CMDMXVIZ and later a presentation app (IDEA-87). Each is a complete app that
runs without the others, so a user adopts the whole system or only a part of it. The presentation app is a track of its own that
starts after the first service on CMDMX.

**Alternatives considered:** presentation as a part of CMDMX; a suite whose apps need each other or a shared server; keeping
ProPresenter and only linking to it.

**Reasoning:** CMDMXVIZ already works this way. A church can start with one app and keep what it has for the rest, and an app
that stops takes no other down. Nothing in CMDMX has to change for it now.

**Reversal trigger:** the apps turn out to be used only together, so that running apart costs more than it gives.

## 2026-12-16 — The README stays one screen (owner)

**Decision:** `README.md` is a landing page of at most 100 lines. A new feature goes in the manual and no longer gets a bullet
in the README (`CLAUDE.md`, step 5).

**Alternatives considered:** keep adding each feature to its group under *What works today*; a separate `FEATURES.md`.

**Reasoning:** That rule had grown the README to 569 lines, which the owner found far too long; the manual and the specs already
hold the detail, and a third list would need the same upkeep.

**Reversal trigger:** visitors cannot tell from the README and the manual what CMDMX does.

## 2026-12-16 — Timecode and the timeline move from phase 3 to phase 2 (IDEA-05, owner)

**Decision:** The owner wants timecode "redelijk snel": LTC, and a timeline CMDMX plays by itself. IDEA-05 moves from phase
3 to phase 2 and is specced now (P2-20, `timeline.md`; structure in ADR-016); the owner accepted every recommendation the same day ("Akkoord, alle"). Phase 3 keeps multi-user support
(IDEA-34). The release the first service runs on does not wait for it (REL-26 is unchanged).

**Alternatives considered:** leave it in phase 3, after the first service; LTC alone, with times on the cues of a list.

**Reasoning:** the building blocks it plays (cue lists, looks, palettes, effects) are done, so it needs no other phase 3
work. Following Ableton's beat (IDEA-16) stays apart: it gives a tempo, not a place in the song.

**Reversal trigger:** the first service needs the time: then its builds wait, the spec stays.

## 2026-12-16 — The Easy page's token is derived, not stored, and its wire says what to show (RMT-18, 21; WRB-01, 02)

**Decision:** The Easy token is a SHA-256 over a fixed text and the stored password hash, the same for every tablet.
`state.json` so keeps exactly `{on, salt, hash}` (RMT-17), the token holds over a restart, and a new password, with its
new salt, ends it. On the wire a tile's `level` and `max` are 0–1, `cue` and `next` are ready text, `outputs` is one dot
per kind with the worst state, and a changed dot sends `easy_page` again with the same `rev`.

**Alternatives considered:** a random token per tablet with its hash in `state.json`: a write at every login, a list
that only grows, and a shape RMT-17 does not name.

**Reasoning:** one new password shuts every tablet out, as decided (RMT-18). Who can read `state.json` could make the
token, but that is a user of this Mac, who reaches the engine on loopback anyway.

**Reversal trigger:** one tablet must be shut out alone, or rights per user (IDEA-34).

## 2026-12-16 — More goes into 0.13.0 before it is cut, the web remote first (owner)

**Decision:** 0.13.0 is not cut yet: the owner wants more in it, and picked the web remote on an iPad as the next spec
(IDEA-06, P2-19, `remote.md` RMT-17..33). Decided with that spec ("Akkoord, alles"): the first service
(VS4-03) runs on 0.13.0 in place of 0.12.0 (REL-26), and the tablet shows the Easy view only, behind a password of its own.

**Alternatives considered:** cut 0.13.0 now and ship the web remote in a later release; the first service on 0.12.0, as
REL-26 said; a page with all playbacks and faders on the tablet.

**Reasoning:** Easy mode was finished on 2026-12-14, after 0.12.0 was cut, and the owner wants it usable at the first
service; a volunteer may stand away from the Mac. The Easy view already says what a volunteer may do, and the engine
already does what a tap means, so the page needs no logic of its own.

**Reversal trigger:** a service planned before the web remote is done: then 0.13.0 is cut without it.

## 2026-12-16 — The Plan's views and zones in them: what ZDB-03 chose where the criteria were silent (ZON-26, 27)

**Decision:** The app maps places and zones to a view's two coordinates and back; the engine keeps every zone rule.
- A `Tilted` zone is drawn in all three views from corners the engine sends. It can be moved there; its size is set on
  *Top*, as a drag on a slanted outline has no one answer.
- A volume's corners in Front and Side change the height, and the width or depth too while the box stands square.
- A zone or fixture placed in Front or Side gets 0 for the coordinate that view does not show.
- `zone.set` to `Volume` without a box makes one: the zone's rect, as high or deep as the placed fixtures. Changing
  between flat planes keeps the rect's numbers.
- **Height** skips fixtures that are not placed. Each view opens fitted, and the view is not remembered.
- Angles stay clockwise on an upright plane too (FX-83): a `Linear` at 270° runs up a `Front` zone, at 90° down. ZON-28
  said the opposite; the owner had its text amended.

**Alternatives considered:** one view with a free camera (CMDMXVIZ does that); refusing a volume until a box is typed;
hiding a tilted zone outside *Top*; remembering the view per workspace.

**Reasoning:** the three flat views are the planes of ZON-21, so a zone is drawn where it stands; a made box gives
something to drag at once.

**Reversal trigger:** the owner finds a view mirrored, or wants the Plan to open in the view it was left in.

## 2026-12-15 — CMDMXVIZ draws QLC+'s SVG gobos with `resvg` (VIS-98)

**Decision:** `cmdmx-scene` depends on `resvg` 0.51 without its default features (no text, no system fonts), to turn the
QLC+ set's SVG pictures into the 256 × 256 grey pictures the beam uses.

**Alternatives considered:** turning the 584 pictures into PNGs when CMDMX.app is built (a second copy to keep in step,
and `--qlcplus-dir` would need the same step); an SVG reader of our own.

**Reasoning:** pure Rust, Apache-2.0 or MIT, about six seconds on a clean build and 3 to 5 ms a picture, read once off
the drawing thread. The program grows from 130.4 to 132.1 MB with all of V3k in it. A broken file is an error value.

**Reversal trigger:** it falls behind on security fixes, or the pictures ship as PNGs.

## 2026-12-15 — Gobos in CMDMXVIZ: QLC+'s pictures ship, a stand-in where there is none (VIS-97..102, LIB-46)

**Decision:** CMDMXVIZ draws a fixture's gobo in the haze and on what it hits. The picture comes from the GDTF file, else
the one the QLC+ library names, else one of twelve patterns of our own, which the inspector calls a stand-in. The 584
pictures the QLC+ fixtures name ship with them (5.3 MB, Apache-2.0). A gobo is always sharp, one at a time (owner,
2026-12-15).

**Alternatives considered:** a plain beam when there is no picture; stand-ins only; focus from the DMX channel; two
gobos at once; shadow maps for beams cut by trusses in the same step (the bench rig fell from 106 to 4 frames a second).

**Reasoning:** a trial on the owner's M4 ran at 180 frames a second against 236 without gobos. A stand-in shows that a
gobo is in. CMDMX does not know at what distance a focus value is sharp, and an untouched channel would blur every gobo.

**Reversal trigger:** profiles get real focus distances, or the run shows the frame rates of VIS-102 do not hold.

## 2026-12-15 — CMDMXVIZ takes CMDMX's colours as linear light; every fixture gives the same light (VIS-92, VIS-93)

**Decision:** lens, beam and pool use a sent colour as it is, times the intensity, with no sRGB curve over it, and warm
white is a linear constant (owner, 2026-12-15, from pictures of both). It amends VIS-92, which asked for a conversion.
Every fixture at full gives one amount of light, spread over its beam's width squared.

**Alternatives considered:** converting in all three places, as first approved (warm washes deep orange, blue darker,
and neither as CMDMX's Plan shows them); a real output per fixture (CMDMX's profiles hold none).

**Reasoning:** CMDMX's colours are linear (ADR-005) and its Plan draws them so; the lens and pool applied the curve a
second time. One convention keeps the Plan and the 3D view the same colour.

**Reversal trigger:** CMDMX's profiles get a real output (GDTF's `LuminousFlux`), or the wire's `rgb` becomes a screen
colour.

## 2026-12-14 — CMDMXVIZ never writes the MVR it runs on; an MVR group's move is not composed (VIS-44, VIS-45)

**Decision:** `cmdmx-viz --mvr <file>` reads its stage from the MVR and never saves it: a change made in the window
lasts until the file changes or the window closes. `--stage` is refused with `--mvr`. Other programs' objects inside a
`Group` (or under another object) stand at their own matrix, not composed with the parent's, as the core's fixture
reader already does (PAT-53); only an object's first `Geometry3D` is drawn, and an object drawn only through a
`Symbol` is counted as skipped.

**Alternatives considered:** saving the stage into the MVR (it would drop the file's fixtures, which CMDMXVIZ's stage
file never holds); a second stage file beside the MVR (a file nobody asked for); composing group matrices in the
visualiser only (fixtures and objects in one group would then part ways).

**Reasoning:** VIS-45 is silent on saving; the MVR belongs to the program that wrote it. Group and symbol handling is
the same ceiling as the core's, so the two can be lifted together.

**Reversal trigger:** a real plot whose groups are moved, or whose objects are all symbols (Vectorworks can write
both): then compose the parents' matrices and read `Symdef`s, in core and visualiser together.

## 2026-12-14 — CMDMXVIZ's views use FXAA, not 4× MSAA, and *Full* marches 4 steps (FIX-87, VIS-71, VIS-84)

**Decision:** every view camera (and the snapshot's) uses FXAA with MSAA off, and *Full* marches a near or large beam
in a fixed 4 jittered steps (`MARCH_STEPS` in `cmdmx-scene/src/scatter.rs`), not 4 to 8. Far and small beams and
*Fast* stay one step (VIS-83).

**Alternatives considered:** Gauss–Legendre nodes spread by the fade (better accuracy than 8 jittered steps at 3–4
nodes, but the same GPU cost and VIS-80 says the steps are jittered); beams at half resolution (an extra pass and an
upsample); other views than the current one at *Fast* (a criterion change).

**Reasoning:** the Metal HUD showed four views at *Full* spending 44 ms of GPU time a frame with *Kerk* all lit:
~15 ms was 4× MSAA, paid once per view (a full-size multisampled target and depth copy each), and ~10 ms the march.
FXAA and 4 steps bring it to 23 ms (four views 32–58 fps) and one view to 13 ms (58–61), with no visible change in the
reference scenes (`tests/manual/runs/2026-12-14-FIX-87.md`). Anti-aliasing is in no criterion; the beams never used it.

**Reversal trigger:** jagged edges on trusses or bodies the owner notices, or grain in a beam at 4 steps.

## 2026-12-14 — A static fixture with cells draws its cells in a line; grids and rings come from GDTF (FIX-89, VIS-72, owner)

**Decision:** VIS-72 is amended, PLN-19 stays: from CMDMX a fixture with cells and no Pan and Tilt is a `bar`, so
CMDMXVIZ draws its cells in a line. A matrix's grid or a fixed ring wash's rings come from its GDTF file's `Beam`
geometries (VIS-74). The grid and rings by kind stay in the code for kinds a later PLN-19 may give.

**Alternatives considered:** amend PLN-19 so a dimmer or wash keeps its kind when it has cells.

**Reasoning:** the kind drives more than the visualiser (the patch, the inspector); a GDTF file says exactly how the
cells sit, where a guess by kind would often be wrong.

**Reversal trigger:** common fixtures without a GDTF file that look wrong as a line.

## 2026-12-14 — CMDMXVIZ's *Full* marches 4 to 8 steps, and its look is judged by eye (VZB-33, VZB-32, VIS-84, VIS-85)

**Decision:** *Full* marches a near or large beam in 4 to 8 jittered steps (`MARCH_MIN`, `MARCH_MAX` in
`cmdmx-scene/src/scatter.rs`), not 8 to 24, and the shader works out each beam's fixed values once per pixel. A new
stage still starts at *Full*. VIS-85's comparison was made by the owner's eye against real beams in haze: the owner
has no Capture, and Capture's site shows few beams in haze.

**Alternatives considered:** keeping 16 or 24 steps and drawing the beams at half resolution (VIS-84's third lever);
*Fast* as the default.

**Reasoning:** with six large white beams on a Retina window (2880 × 1650 px) *Full* sat on the 60/30 fps edge at 16
steps and mostly at 30 at 24; at 8 it holds 60 in every reference scene, and 9 steps looked the same as 16
(`tests/manual/runs/2026-12-14-VZB-32.md`). Half resolution needs an extra pass and an upsample; not needed now.

**Reversal trigger:** banding or grain in a beam at 8 steps, or a later look (gobos, uneven haze) that needs more.

---

## 2026-12-14 — In Easy the menu items are greyed and there is a Leave Easy item: EZY-12 stands (FIX-84, owner)

**Decision:** the owner keeps EZY-12 as written: in Easy every menu item is disabled except About, Quit and Leave Easy,
and the menu has a Leave Easy item. Hiding the menu bar (the entry below) is not enough on its own. Built in FIX-84:
in Easy the menu bar auto-hides as in console mode (the Dock stays hidden), so it drops down on the pointer;
`EasyMenus` greys every item, SwiftUI's own menus included, re-walking when a menu opens, gains or changes an item;
**Leave Easy…** sits in the app menu under About. This replaces the entry below's `.hideMenuBar`.

**Alternatives considered:** amending EZY-12 to count "no menu to reach" as meeting it.

**Reasoning:** the owner's choice ("Grijze menu-items"): the criterion says what a volunteer may reach, whatever the
menu bar's visibility.

**Reversal trigger:** greying proves impossible for SwiftUI's own items (Window, View) without breaking UI-70.

## 2026-12-14 — In Easy the menu bar is hidden, not greyed (EZY-12, EZB-03)

**Decision:** while in Easy the app's full-screen options hide the Dock and the menu bar entirely (`.hideDock`,
`.hideMenuBar`, `.disableHideApplication`), and the key monitor swallows every key, menu key equivalents included,
except ⌘Q (refused with "Leave Easy to quit.") and the code prompt's digits, Delete, Return and Esc. EZY-12's "every
menu item disabled except About, Quit and Leave Easy" is met by there being no menu to reach; Leave Easy is the bar's
button. The Regular tree is not built while in Easy, so leaving rebuilds it: workspace and screen come back as they
were, a window's scroll position does not.

**Alternatives considered:** greying every SwiftUI menu item one by one (each menu would observe Easy, against UI-70,
and SwiftUI's own items such as Window and View cannot be reached); swapping `NSApp.mainMenu` (SwiftUI rebuilds it).

**Reasoning:** a volunteer's screen with nothing to open is the point; hiding is one switch and cannot miss an item.

**Reversal trigger:** an owner wants About or a menu visible in Easy.

## 2026-12-14 — An Easy look tile counts as on while fired with its fader up (EZY-06, EZB-02)

**Decision:** for `easy.tap` a look's playback is active when it has fired and its fader is above 0; a tap then sets
the fader to 0, otherwise to full. The Easy view, its code included, lives in `cmdmx_core::easy` and in the show
(schema 32, SHW-50); the wire carries `has_code`, never the code. `easy.leave` reaches the tick as an event with a
reply, so its answer goes to the asking client only. Easy's Go keeps the Go guard (CUE-68), so a double tap is one Go.

**Alternatives considered:** active = fired (a look fading out at fader 0 would need two taps to come back); active
= fader above 0 (a look its group killed with the fader up would read as on).

**Reasoning:** a volunteer's tap on a look that is going dark, or that another look's group took out, should bring
it on.

**Reversal trigger:** the EZB-05 run shows a tap that does the opposite of what a volunteer expects.

---

## 2026-12-14 — CMDMXVIZ tone maps with TonyMcMapface, and the cones take no fog (VZB-34, VIS-82, VIS-76)

**Decision:** the visualiser renders in HDR with bloom and tone maps with TonyMcMapface (`camera.rs`, `TONEMAP`). The
haze's distance fog no longer applies to the beam cones (`fog_enabled: false`); it still applies to the room.

**Alternatives considered:** AgX, compared in the build's look (`tests/manual/runs/2026-12-14-VZB-34.md`); keeping the
fog on the cones as VZB-31's branch had it.

**Reasoning:** with AgX a deep blue and a red pool turned pastel (lavender, pink); TonyMcMapface kept them deep and
white at full still white. The fog was mixed into each additive shell, so a coloured cone summed to grey at haze 50
and white at 100: the cone is itself the haze.

**Reversal trigger:** VIS-85's run against Capture shows AgX holds colour better in the beam shader (VZB-33).

---

## 2026-12-14 — Field research before a spec (RSC-01..09, IDEA-84, owner)

**Decision:** the spec session judges whether field research is needed; when it is, parallel agents report on Titan,
grandMA3, ChamSys, Eos, Onyx, Lightkey and QLC+ before criteria are written, and every `specs:` PR names its research
file or says why none was needed, checked in CI.

**Alternatives considered:** a fixed checklist instead of the session's judgement; research without a CI check.

**Reasoning:** stay competitive and not reinvent what others solved; inspiration, not copying.

**Reversal trigger:** the research costs more than it changes in the specs.

---

## 2026-12-13 — Release notes are written for any user, not the church (WEB-37, owner)

**Decision:** WEB-37 gets a line: release notes are written for any user and any venue, with no church, *Kerk* or
owner's rig as the point or the example. User-facing text was made generic in #518 (DOC-01) and #517; this keeps the
notes in step. Past notes on GitHub stay as they are.

**Alternatives considered:** only a memory note for the session that cuts releases; rewriting past notes.

**Reasoning:** the owner (2026-12-13): CMDMX is an app for everyone; the church is the first venue and test
playground, not the audience.

**Reversal trigger:** none foreseen.

## 2026-12-13 — MVR in the app: File menu, a plan that follows skip and offset (VZE-11, owner)

**Decision:** Import MVR… and Export MVR… live in the File menu only (UI-103). The plan sheet asks the plan again on
every skip or offset change, so PAT-53's dry run takes the import's `offset` and `skip` (UI-104). Numbers are the
plan's; renumbering happens afterwards on the Patch screen.

**Alternatives considered:** buttons on the Patch screen as well; showing only the first plan, with the app greying
skipped rows; an editable *Number* column with a new `numbers` key in PAT-53.

**Reasoning:** the sheet shows exactly what Import will do and the app computes nothing (as UI-89); the core already
plans with offset and skip.

**Reversal trigger:** an MVR whose numbers clash so often that renumbering afterwards becomes the usual step.

## 2026-12-13 — The MVR export runs on a thread of its own, refused for assistant and network clients (SHW-49)

**Decision:** `show.export_mvr` is written on a worker thread of its own, as `show.report` (SHW-25), not on the show
saver thread that SHW-49 names; the point of the criterion, off the tick, temp file then rename, holds. It is refused
for an assistant client and, with "Do this on <Mac 1>", for a network client (LNK-12), since its path names a file on
the asker's own disk.

**Alternatives considered:** a new job kind on the saver thread (its jobs and answers are about the open show file, so
it would bend `Job` and `Autosave::finished` for one export); allowing the assistant as for `show.report` (the report
goes to a fixed folder, the export to any path).

**Reasoning:** the smallest change that keeps the tick free and the write atomic.

**Reversal trigger:** an export that must wait for a pending autosave to land first.

## 2026-12-13 — CMDMXVIZ: a soft pool stays as Bevy can draw it (FIX-66, owner)

**Decision:** Where Bevy 0.20's spot falloff cannot make a soft pool half as bright at its beam angle (softness above
about 1.54), the pool's inner angle is 0: about 0.65 to 0.78 at the beam angle. VIS-54 and VIS-56 are amended; the
cone still follows VIS-54 exactly.

**Alternatives considered:** a smaller outer angle so the half lands on the beam angle (the pool goes dark by the field
angle and looks harder); two spot lights per pool (twice the lights, VIS-13); a pool drawn by a shader of its own.

**Reasoning:** the softest pool Bevy draws looks right in the run (VZB-22); the others cost frames or hardness.

**Reversal trigger:** a pool drawn by our own shader comes along anyway (haze or gobos, V5).

## 2026-12-13 — A remote app stops retrying on a refused password and opens Connect (LNK-14, FIX-76)

**Decision:** When a remote app's reconnect is refused with "Wrong password", it stops retrying and opens the Connect
sheet with the address filled, the refusal shown and the password empty. A dropped connection still retries every 2 s.
**Alternatives:** keep retrying with the Keychain's password (Mac 1 locks the app out after five tries by itself);
retry less often (still locks out, only later).
**Approved:** by the owner 2026-12-13 ("Ja, zo"); LNK-14 is amended to match.
**Why:** a changed password can only be fixed by the person at Mac 2; retrying a stale one only earns a lockout.
**Reversal trigger:** a refusal that is not about the password but reads as "Wrong password".

## 2026-12-13 — The link listener: what LNK-01 + LNK-02 chose where the criteria were silent (LNK-01..07, 11, 12)

**Decision:** (1) Loopback (127/8, ::1) counts as local for LNK-03 beside the private, link-local and unique-local
ranges: it is Mac 1 itself, opens nothing to the internet, and lets the tests and part A of the run reach the
listener. (2) The listener binds IPv4 only, as the phone's; an IPv6 socket waits until a network needs it. (3) The
refusals of LNK-05 and LNK-12 are an `error` to the asking network client only, decided from the raw message, so the
loopback app never sees "Set this on …". (4) A logged-in network client is served by the app's own client loop
(`ipc::Context::serve`), so LNK-07 holds by construction. (5) GDTF sent as `data` is converted from the bytes
directly; no temporary file, because the library keeps the bytes itself (LIB-44). (6) "<name> connected" goes out
after the `link` delta that lists it. (7) The advert uses the system's computer name (a NULL name to
`DNSServiceRegister`), the same name `link.name` reports.
**Alternatives:** loopback refused (no test could log in); a dual-stack socket (a port taken on IPv4 alone would not
be seen the same way); refusals as warnings to every client; a temp file for `data`.
**Approved:** (1) and (2) by the owner 2026-12-13 ("Ja, is goed denk ik?"); LNK-01 and LNK-03 are amended to
match (FIX-70, FIX-71); IPv6 on the listener is later work.
**Why:** the smallest change that meets the criteria and reuses RMT's and the app's code.
**Reversal trigger:** a network where Mac 2 reaches Mac 1 only over IPv6; a reason to keep loopback out.

## 2026-12-13 — 0.13.0 lets a second Mac operate the console; the output stays on Mac 1 (owner)

**Decision:** The release after the service candidate 0.12.0 is 0.13.0, with the app on a second Mac operating the
running session of the first over the network, live both ways (IDEA-77, `link.md`). DMX output and the engine stay on
Mac 1; taking them over is later (IDEA-69). 1.0.0 still follows a service that went well (REL-26). How it is done is
`link.md`'s owner decisions (P2-17, approved 2026-12-13, "akkoord, alles"): its own listener and password, one
shared programmer, selection and undo, Bonjour with a typed fallback, no TLS for now, the logins set on Mac 1 only.
CMDMXVIZ's house light (VZB-23/24, #495), built after 0.12.0 was cut, ships in 0.13.0 too (owner, 2026-12-13).

**Alternatives considered:** 1.0.0 straight after the service with no feature release between; per-user programmers at
once (IDEA-34, phase 3); output takeover in the same release (IDEA-69).

**Reasoning:** the owner's words: "Eerst bedienen en meekijken. Dus wat je op Mac 2 bedient zie je ook op Mac 1
veranderen." The daemon already sends every change to every client, so one shared console over a LAN listener is the
smallest step that gives that.

**Reversal trigger:** two operators get in each other's way in the shared programmer, which pulls IDEA-34 forward.

## 2026-12-13 — CMDMXVIZ ships with CMDMX 0.12.0, as a preview (owner)

**Decision:** CMDMXVIZ has no version of its own: it goes out inside `CMDMX.app` with CMDMX's version (REL-32), and
0.12.0, the service candidate (REL-26), is the first release that carries it, marked as a preview. Before that tag the
house light (IDEA-74, VIZ-09) is built and the site gets a CMDMXVIZ block (VZE-12); 0.12.0's tag notes name it.

**Alternatives considered:** a tag `v0.1.0` for CMDMXVIZ (would start CMDMX's release job, REL-01, and build a CMDMX
0.1.0); a tag scheme and download of its own (`viz-v*`, for use beside other consoles), a release spec of its own.

**Reasoning:** one DMG, one version, one manual; CMDMXVIZ only starts from Window › CMDMXVIZ and never touches DMX
output, so shipping it does not put the service at risk. MVR (V4's VZB-16, VZB-18) is not needed for a preview.

**Reversal trigger:** someone wants CMDMXVIZ on its own with another console, which asks for its own download.

## 2026-12-13 — CMDMXVIZ: a place is the point a lamp hangs from (FIX-61)

**Decision:** A fixture's place is the point its body hangs from, for every body: a kind body hangs below its place
and its lens lies the body's height below along the rest beam, as GDTF bodies (whose origin is their hanging point)
already did. The unplaced row (VIS-06) keeps standing on the floor on its lenses. The window's font is Atkinson
Hyperlegible Bold, the font `cmdmx-control` already bundles (FIX-60). **Import model…**'s dialog is Finder's (FIX-62).

**Alternatives considered:** keep the place as the lens and have VIS-39 hang a lamp its height under the bar (the
stored place would then depend on the body drawn); a system font fallback (`system_font_discovery`, depends on the
Mac); an in-process `NSOpenPanel` (needs a non-modal panel: a modal one re-enters winit, which panics).

**Reasoning:** VIS-18 and VIS-39 say a lamp hangs, PLN-33's tilt 180 stands it on the floor, and GDTF and MVR put a
fixture's origin at its hanging point; one meaning for kind and GDTF bodies. osascript cannot take the keyboard, and
`activate` in its script does nothing, so Finder shows the dialog and is hidden afterwards to hand the keyboard back.

**Reversal trigger:** shows placed in the Plan at z 0 look wrong in 3D often enough that a default height is wanted;
the Finder dialog's permission question or hidden Finder windows bother the operator.

## 2026-12-11 — CMDMXVIZ inside the app: what VZE-04 chose (UI-100..102, REL-32..34)

**Decision:** The owner approved VZE-04's criteria with every recommendation: the helper is universal as the rest, the
menu item has no shortcut, and a local bundle carries the helper only with `VIZ=1`. Where the criteria were silent:
the item sits at the end of the Window menu, where SwiftUI's `CommandGroup(after: .windowList)` puts it, below Plan,
Composer and Media; it opens the helper with `NSWorkspace.openApplication`, so macOS owns the process (not a child of
the app) and a crash of CMDMX leaves it open; "running from this bundle" is a running app with the helper's bundle id
whose bundle URL is this app's helper; the quit waits by `kill(pid, 0)`, not `isTerminated`, which the main run loop
updates and the wait blocks.

**Alternatives considered:** a `Process` child (it would die or be orphaned with the app, and a second click needs our
own bookkeeping); `NSRunningApplication.isTerminated` for the wait; the helper in every local bundle.

**Reasoning:** macOS already gives a nested app its own Dock name, menu bar and activation; the run showed the
standard quit ends it within 0.5 s.

**Reversal trigger:** the church Mac's run (`tests/hardware/release.md`) shows the helper refused under the hardened
runtime, or a second CMDMX on one Mac needs its own CMDMXVIZ.

## 2026-12-11 — CMDMXVIZ V1: Bevy stays, and what VZB-03 chose where the criteria were silent (VIS-03, 11, 12, 13)

**Decision:** VIS-13 is met (59–61 fps at the MacBook Air's 60 Hz with *Kerk*'s 55 fixtures and the Demo rig all lit,
windowed and full screen), so Bevy 0.20.1 stays and Godot is not needed. `cmdmx-viz --headless` keeps V1's printing for
the `vis_03_…` tests. A wheel's line scroll zooms and a trackpad's pixel scroll pans; drag follows the pointer's move in
the window, not raw device motion. The front view looks at the deck's centre. Pools are spot lights without shadows at
10 Mlm at full (Bevy counts a spot light's lumens as if it shone all ways); a body with cells draws its cells' beams,
not its own.

**Alternatives considered:** Godot (the brief's fallback); a window-only binary with tests against a scene dump; the
pan-orbit camera of Bevy (it needs picking, left out of V1); emissive floor decals in place of spot lights.

**Reasoning:** the frame rate held at the display's cap with half a core; the headless mode keeps VIS-03 testable in CI
without a display; pointer moves work for every input device and for driven runs.

**Reversal trigger:** V2's moving beams or volumetric fog drop below 60 fps on the MacBook Air; a mouse whose wheel
reports pixels (then zoom on pinch and ⌘-scroll).

## 2026-12-11 — CMDMXVIZ: the visualiser is a program of its own, Rust + Bevy, its stage in an MVR (VIZ-01)

**Decision:** The 3D visualiser is CMDMXVIZ (`cmdmx-viz`), styled as CMDMX: a separate process in its own Cargo workspace `subprojects/visualiser/` in this repository, a client of the daemon inside CMDMX and an Art-Net/sACN/MVR listener on its own; Bevy renders (pinned); the stage lives in an MVR next to the show, the engine stays without 3D; its own window; orientation and a fixture uuid come to CMDMX early; a track of its own beside phase 1. Owner, 2026-12-11, every recommendation of `specs/visualiser-brief.md` accepted.

**Alternatives considered:** a repository of its own; Godot, Swift/Metal, Unreal, a web view; the stage inside the show file; a view embedded in the app's window.

**Reasoning:** shares the engine's crates and harness, runs on the Linux desk (IDEA-30), crashes never touch output, the stage opens in other visualisers.

**Reversal trigger:** V1 cannot reach 60 fps with the church rig on the MacBook Air (then Godot), or the visualiser outgrows this repository.

## 2026-12-10 — The Media window: what MLB-02 chose where the criteria were silent (MED-09, FIX-32, FIX-34)

**Decision:** The app learns the media folder from `show.list`'s new `media_dir`, so Reveal in Finder needs no path of its own. The Media window has a **Collect media…** button (it sends `show.collect`) because no other place in the app offered MED-07. The zone's status text stays "NDI source silent: …" (ZON-14); the app shows it as "No NDI source is sending: …". The Composer's sliders hold the sent value until the engine echoes it, at most 1 s.

**Alternatives considered:** a fixed `~/Documents/CMDMX/Media` in the app (wrong under `--show-dir`); Collect only over IPC; changing the engine's status text; a slider that ignores echoes while focused.

**Reasoning:** one source of truth for the folder; the status text is a spec line other clients read; 1 s covers the 100 ms echo throttle with room for a busy tick.

**Reversal trigger:** a second client needs the folder without `show.list`; an echo that legitimately differs (HTP from a playback) keeps the knob off the sent value for longer than a second.

## 2026-12-10 — Zone volumes: what ZDB-02 chose where the criteria were silent (ZON-23, 24, 25)

**Decision:** A volume point is the box's own frame: (dx, dy) turned by −`rot` as ZON-03 turns them, u = ½ + dx'/w
(left to right), v = ½ + dy'/d (front to back), w = ½ + dz/h (bottom to top); the depth range plays no part in a volume.
A slice reads (u, v, w) as a canvas point and a third axis: `Top` (u, v) through w, `Front` (u, w) through v, `Side`
(v, w) through u, as ZON-21's planes stand. A layer's offset, scale, rotation and mask act in the slice; a 3D content
samples the transformed slice point with the third axis as it is. A flat zone's canvas is its slice at mid-depth, so a
3D content works on any zone. The 3D contents are one content kind, `Generator3 {source: Plane3 | Sphere | Noise3,
map {pan, tilt, centre [u, v, w], zoom, repeat}, colours, crossfade}`, beside `Generator`; `Plane3` at tilt 0 and
pan a is `Linear` at angle a, tilt 90 rises; `Noise3` eases between two 3D fields per cycle. `Plane: Volume` needs a
`box`; a box alone is kept on a flat zone. The catalogue lists them as `shapes.volume`. No new schema: SHW-45 (schema
28) already names `box` and `slice`, and no release carries schema 28 or 29, so an older release refuses such a show.
**Alternatives:** three content kinds `Plane3`, `Sphere`, `Noise3`; adding them to `MapSource` (pixel effects would
take them on a flat canvas); schema 30.
**Why:** one kind mirrors `Generator` and keeps one validation; the slice rule makes every 2D tool work in a volume.
**Reversal trigger:** the run on *Kerk* (ZDB-03) shows a volume or slice turned against what the owner expects.

## 2026-12-10 — The media library: what MLB-01 chose where the criteria were silent (MED-01..08)

**Decision:** Stills over 4096 px, HEIC and TIFF go through macOS `sips` on import, so the media folder only holds PNG and JPEG the daemon decodes itself. A still the show held inside it (schema 28 and before, or `image.import`) stays in the show's `images` until the daemon has written it as a PNG, so a failed write loses nothing. A source is live while the NDI finder lists it and it is not silent. Users (MED-04) are worked out again only after an edit, counted by `Engine::edits()`. `image.*` and `media.import {path}` keep working until the app moves to the library (MLB-02). `show.collect` is not an undo step and is not refused while locked: it changes nothing in the show.

**Alternatives considered:** decoding HEIC in the media helper; keeping big stills as decoded PNGs; working out users every tick.

**Reasoning:** `sips` ships with macOS and needs no new dependency; a PNG of a photo is several times its JPEG.

**Reversal trigger:** CMDMX runs where `sips` is not; a user edit that changes users without an undo step.

## 2026-12-10 — Zone planes: what ZDB-01 chose where the criteria were silent (ZON-21, 22, 25)

**Decision:** Each plane has a frame (e_u, e_v, n) through the rect's centre: Top (x, y, +z), Front (x, z, +y towards
the back), Side seen from stage left (y front to back, z, −x). `Tilted {pan, tilt}` turns Top's frame by `tilt` about x
(a positive tilt lifts the back edge) and then by `pan` about z clockwise seen from above, as `rot`; pan and tilt lie in
−360..=360. So `Tilted {0, 0}` is Top and `Tilted {pan, 0}` is Top with `rot` = pan; `Tilted {0, 90}` gives Front's
(u, v) but measures depth towards the audience (along its own normal, as ZON-22 says). With d = place − centre:
a = d·e_u, b = d·e_v, distance = d·n, then (a, b) is turned by −`rot` as ZON-03 does. A depth bound left out does not
limit; near ≤ far. A cell takes its fixture's z. The snapshot always carries `plane` and `depth` (`{}` for none); the
show writes them, and a rect's z, only when they differ from Top, none and 0, so older shows keep their bytes. The app
now sends a zone's z back when it drags the rect, so a height set through the assistant is not lost before ZDB-03.
Schema 28 (ZDB-01 merges before MLB-01, which takes 29).
**Alternatives:** a right-handed Front frame (depth towards the audience, as Tilted 90): the spec says towards the back.
**Why:** one frame per plane gives one projection for all four, and Top keeps ZON-03's arithmetic exactly.
**Reversal trigger:** the run on *Kerk* (ZDB-03) shows a plane mirrored against what the owner expects.
## 2026-12-10 — A zone's Dimmer opens the Dimmer its cells hang on (ZON-10, FIX-35)
**Decision:** under `Dimmer` or `Both` a fixture that takes part as its cells has its own Dimmer opened to full by the
highest intensity × alpha of its cells; the cells' virtual Dimmers keep the brightness × `top`, so `top` acts once.
`Colour` still leaves every dimmer as below, and a programmer value for the fixture's Dimmer wins.
**Alternatives considered:** the fixture's Dimmer to the brightest cell × `top` (brightness and `top` twice); making the
fixture a member (loses the cells' own points).
**Reasoning:** the mover's light passes both dimmers; with its own left at 0 no zone could light it (owner, *Kerk*).
**Reversal trigger:** a fixture whose fixture Dimmer should stay with the playbacks under a Dimmer zone.

## 2026-12-10 — A media library and zones in 3D (P2-15, P2-16, IDEA-64, IDEA-65, every recommendation accepted)
After trying the Composer the owner asked for one library of stills, video and sources, and for zones in 3D (movers on
the stage floor, the rest in the truss). Approved: stills become files in the media folder as videos are, sources are
kept by name, tags not folders, *Collect media* for another Mac (`media.md` MED-01..10); a zone's canvas on a plane
(Top, Front, Side, Tilted) with a depth range, volumes in a second build, the Plan in Top, Front and Side views
(`zones.md` ZON-21..28). Builds MLB-01..02 and ZDB-01..03, with FIX-31, 32, 34 in MLB-02 and FIX-33 in ZDB-03.

## 2026-12-10 — NDI in zones: what ZNB-05 chose where the criteria were silent (ZON-14, 19)

**Decision:** The helper `dlopen`s `libndi.dylib` from `$NDI_RUNTIME_DIR_V6`, `$NDI_RUNTIME_DIR_V5`, `/usr/local/lib` or
`/Library/NDI SDK for Apple/lib/macOS`, then in NDI Tools' own apps (on the Mac NDI Tools installs no shared runtime,
found in the home run) and calls the C API through `dlsym` with the structs laid out by hand, so no NDI
header or library is in the repository or the DMG (decision 7). It receives at NDI's lowest bandwidth in RGBA, audio
dropped, nearest-sampled into 256 px; the last picture is republished while the receiver is connected, because a
sender with a still picture sends it once (NDI Test Patterns does). With no connection for 1 s the stream is ring
status 2 with a 1 × 1 transparent frame every 0.5 s: the layer turns transparent, the zone says "NDI source silent" and warns once each time it goes
silent, and the daemon's hang check still sees a live helper; a stream that cannot be received (no runtime) is status 1
and is never restarted. Sources come from a separate `cmdmx-media --ndi-find` that the daemon runs only while a client
asked `ndi.sources` in the last 10 s (the Composer's browser asks every 2 s while on screen), so no NDI discovery runs
on a show that does not look. *Ambilight* takes a named source or the first found; with none it is refused, and the
Composer waits up to 5 s for a first source before it asks. A video's frames are turned upright by its
`preferredTransform` in the helper.

**Alternatives considered:** linking the NDI SDK (ships NDI's library, decision 7); finding sources inside the stream
helper over its stdin/stdout (a second channel on a process whose stdout is not read); restarting the helper for a
silent source (a sender switched off would cause a restart loop).

**Reasoning:** the smallest change that keeps the helper's one protocol, keeps NDI out of the release and makes a
silent sender a visible, harmless state rather than a failure.

**Reversal trigger:** the latency (home run: median 29 ms, at most 70 ms) goes over 100 ms, NDI's lowest bandwidth is too
coarse for the rig, or a later NDI Tools moves its libraries. A notarised build (REL-17: hardened runtime, no
entitlements) cannot load another team's library: the owner decides on `disable-library-validation` for `cmdmx-media`.

## 2026-12-10 — The Composer: what ZNB-03 chose where the criteria were silent (ZON-15, 17..19)

**Decision:** `zone.preview` is per client and per zone (the Plan and the Composer watch several at once); a message
carries the composite, each layer's picture and the zone fixture's decoded values, as base64 of raw 64 × 64 RGBA (no
PNG: the app makes a CGImage without decoding), only when something changed, at most 10 a second per zone. A layer's
picture is the layer alone at full opacity, so a hidden layer still shows what it holds. The video thumbnail comes from
the helper's probe at import and is saved with the media entry. Templates are a key of `zone.create` and
`zone.from_selection`; `zone.create` without a rect covers every placed fixture. The Composer's shortcut is **⌥⌘Z**,
not ⇧⌘Z (ZON-18 as written), which is redo (UNDO-18). A layer's eye sets its opacity to 0 % or 100 % in the programmer;
the app keeps no hidden state of its own.

**Alternatives considered:** one zone per client (the Plan's fills and the Composer's list need several); PNG previews
(smaller, but an encode in the daemon and a decode in the app ten times a second per picture); an eye that remembers
the opacity it hid (state the engine would not know).

**Reasoning:** the cheapest way that keeps the picture the daemon's (ARCHITECTURE) and the app within UI-70.

**Reversal trigger:** `scripts/app-cpu.sh --composer` over budget with several zones, or the owner wants ⇧⌘Z.

## 2026-12-10 — A zone has no white setting: the lamp's white emitter is its own (owner, amends ZON-10)

**Decision:** `white` (Kelvin) leaves ZON-10 and the zone. A member's colour goes through the fixture's own colour
handling (its profile, ENG-21), so a lamp with a white emitter makes the picture's white with it, at the emitter's
colour temperature. The owner: "Eigenschap van de lamp klinkt goed, hoe het resultaat het mooist wordt!"

**Alternatives considered:** a Kelvin per zone that sets what the white emitter takes (ZON-10 as approved, citing
PBK-15, which is playback mode 0 and says nothing about emitters).

**Reasoning:** the white's colour is a fact of the lamp; one zone over different lamps should not have to know it.

**Reversal trigger:** the home run (ZNB-05) shows whites that look wrong on a lamp whose profile is right.

---

## 2026-12-10 — The zone as a fixture: what ZNB-02 chose where the criteria were silent (ZON-08, 09)

**Decision:** Each zone owns a fixture in the engine (`Zone::fixture`) with its handle, the engine-made profile
`cmdmx:zone` (model *Zone*, one mode per layer count 0–8), number 0 (`Fixture n` never reaches it, `Zone n` does) and
no DMX. It is not saved in the patch: the zone saves the fixture id and loading makes it again before groups, palettes
and playbacks; `Engine::fixtures()` leaves it out. The attributes are levels: `Ln Content` = entry / 255, Offset
2·l − 1, Scale 0.1·100^l, Rotation 360·l, Speed 8·l − 4, Brightness 2·l − 1; `Ln Tint` is a colour. `Ln Opacity`
nobody proposes is 100 % (ZON-04's default; HTP would make it 0), and Opacity is the merge's winner without masters or
the Grand Master, which act through Intensity. Attribute names are layer positions: moving a layer leaves the values at
their place, as DyLOS's slots. A layer keeps `contents` (1–64) plus blend, contrast and mask; the other ZON-04 values
live only as attributes, and `zone.set` / `zone.layer_set` put them in the programmer. An index past the list draws
nothing. The content crossfade follows a cue list's fade; a palette-timed programmer fade of `Ln Content` snaps.
`white` leaves ZON-10 (owner, see the entry above). A layer saved with one `content` (#425's shape) loads as a list
of one; its old layer values and the zone's `intensity` are not carried over (a zone comes up at Intensity 0).

**Alternatives considered:** each layer a cell of the zone fixture (`Colour` as the tint, but other names than
ZON-08's); saving the fixture in the patch (it would need a patch path without an address).

**Reasoning:** a real fixture gives programmer, cues, palettes, tracking, release, masters and unpatching for free.

**Reversal trigger:** the Composer's hand check (ZNB-03) finds the encodings or position-bound values awkward.

---

## 2026-12-10 — Video in zones: what ZNB-04 chose where the criteria were silent (ZON-07, 12, 13)

**Decision:** A video's clock counts seconds, Δt · the layer's speed per tick; the zone's BPM moves generators, not
videos. `Loop` is t mod d (Euclidean, so a negative speed runs backwards), `Once` holds between 0 and the last frame
(d − 1/fps), `Bounce` runs forward and back with period 2d, `Hold` shows the first frame. A frame is sampled bilinearly
between pixel centres, clamped at the edges, row 0 at the back, colours /255 as FX-86's images; a point the transform
puts outside the picture is transparent. The daemon talks to `cmdmx-media` over its stdin (JSON lines: `open`,
`close`) and one memory-mapped ring file per stream (three slots, a sequence number per slot, the wanted position in
the header, written by the daemon every tick); `cmdmx-media --probe` gives a file's size, duration, fps and codec.
The helper republishes its picture at least every 0.5 s, so "no new frame for 2 s" is a hang in every mode; a stream
whose file cannot be opened says so in the header and does not count. The restart count goes back to 0 once a helper
has run 30 s. The media folder is `~/Documents/CMDMX/Media`, `<show-dir>/Media` with `--show-dir`, as Trash and
control; `--media-helper <path>` names the helper (default: beside the daemon). Imports and relinks copy on a worker
thread; the same bytes under the same name reuse the file, other bytes get `name-2.ext`. `media.remove` leaves the file
on disk (another show may use it). The 64 × 64 video thumbnail of ZON-15 waits for the Composer (ZNB-03).

**Alternatives considered:** frames over a pipe (simpler, but ZON-13 names shared memory and a pipe copies every frame
twice); the helper running its own clock (a restart or a cue jump would drift from the show); a heartbeat field
instead of republishing (a helper stuck in a decoder would still beat).

**Reasoning:** the core stays deterministic and only ever samples the newest frame; every timing decision is the
daemon's, which already owns time; the ring layout is small enough to write in Swift and in the Python fake the
daemon's tests run against.

**Reversal trigger:** the home run (ZNB-05) shows Bounce or a jump stalls the helper, or the latency is over 100 ms.

## 2026-12-10 — Zones do not wait for the service candidate (amends P2-14's decision 9)

**Decision:** ZNB-01 and the later zone builds merge when they are ready; the service candidate is cut from main,
schema 27 included, whenever the owner says the word.

**Alternatives considered:** tag the candidate on the last main commit before ZNB-01 (decision 9 as approved).

**Reasoning:** the owner: more finished before Christmas is only gain, never a blocker. The app on the owner's Mac
opens older shows, and *Kerk* is saved on whatever build it is programmed with.

**Reversal trigger:** a zones change breaks programming *Kerk* before the candidate is cut.

## 2026-12-10 — Zones in the engine: what ZNB-01 chose where the criteria were silent (ZON-01..07, 10, 11)

**Decision:** Until ZNB-02 makes a zone a fixture (ZON-08), a zone's Intensity and its layers' values are plain zone
state, set by `zone.set` / `zone.layer_set`, saved in the show and undone as one step each; ZNB-02 moves them into the
programmer and cues. A new zone starts at Intensity 0, so nothing lights until it is raised (as ZON-19's templates).
Layers are 0-based on the wire, bottom first. A layer's clock counts cycles, Δt · BPM / 60 · speed per tick. The
transform samples the content at R(−rotation)·((u, v) − ½ − offset) / scale + ½; a layer's colour is
clamp((c · tint − ½) · contrast + ½ + brightness). A Shape mask fades linearly over the outer `softness` of the shape
(2·max(|u−½|, |v−½|) for a rectangle, 2·hypot for an ellipse); an Image mask and Below take the brightest component.
A parked fixture leaves the members; the canvas stays. A Solid palette reference reads the palette's global Colour,
else its own colour. `white` (ZON-10) is stored and checked but acts from ZNB-02, which owns the zone's attributes.
Deleting a zone only removes it: zones hold no programmer, cue or palette values before ZNB-02.

**Alternatives considered:** the zone fixture first (ZNB-02 would then be the larger build and the merge untested
without it); 1-based layers (`L1` is the attribute name in ZON-08, the wire keeps indexes).

**Reasoning:** ZNB-01 can be tested whole on its own, and ZNB-02 replaces one source of the values, not the maths.

**Reversal trigger:** the Composer's hand check (ZNB-03) finds the colour shaping or the soft edge feels wrong.

## 2026-12-10 — Zones: a composed picture on the rig, played as a fixture (P2-14, ADR-015, IDEA-63)
The owner wants a DyLOS, extensive and easier to use, with NDI from the start, built now. Approved, every
recommendation: zones on the plan with up to eight layers, a zone is a fixture recorded in cues, mapped between the
playbacks and the programmer; video and NDI in a Swift helper; the NDI runtime is the user's install; video files in a
media folder; pixel effects stay (`zones.md` ZON-01..20). The service candidate is tagged before ZNB-01 merges.

## 2026-12-09 — The Plan in a window of its own (P2-13, IDEA-62)
The owner found the Plan too small to use while programming *Kerk*, even with Expand. Approved, every recommendation:
a Pop out Plan window (⇧⌘P) on any screen, kept beside the Fixtures window's Plan, with its own zoom, keys going to the
command line, reopening where it was per Mac, one window only (`plan.md` PLN-28..32). Build PLB-06, with FIX-27.

## 2026-12-09 — The assistant: what the build chose where the criteria were silent (MCP-01..03)

**Decision:** `cmdmx-mcp` speaks MCP's stdio transport with a small hand-rolled JSON-RPC loop (sync, tungstenite and
serde_json only), not the official Rust SDK `rmcp`. `show_state` reads a fresh snapshot per call over a short second
connection (which says hello too, so `connected` counts it for that moment) instead of applying deltas; `command`
listens 250 ms after sending and reports the warnings, errors and delta types in that window (IPC has no request ids).
`commands` keeps the backticked commands of `ipc.md` and the specs it names that the daemon also parses (`Some("…")`
in `ipc.rs`), with the first argument example found and the criterion id. The guard's refusals are ordinary warnings to
every client (IPC-06), so the operator sees them in the message strip; `assistant.allow` while locked is refused by the
lock like any change; an assistant's line in the engine log follows only a command the engine ran without a refusal.
The app has no Settings window, so *Settings › Assistant* is a rail screen **Assistant** beside Remote; the mark while
connected and not allowed is a small line where the banner goes.

**Alternatives considered:** `rmcp` (brings tokio and an async runtime for three tools); keeping a snapshot current from
deltas in the server (every delta type's shape to mirror); request ids in IPC (a contract change for every client); a
warning to the assistant only.

**Why:** the smallest server that cannot drift from the contract and holds no lighting logic; refusals shared as the
lock's are, so nothing the assistant tries is hidden from the operator.

**Reversal trigger:** an answer attributed to the wrong command in use (then request ids, IPC-41 allows a new key), or
an MCP client that needs a protocol feature the loop lacks.

## 2026-12-09 — An assistant programs the show over MCP; the service candidate moves (P2-12, every recommendation accepted)

**Decision:** `cmdmx-mcp`, a small binary in the app bundle and a client of the daemon, lets Claude in Claude Desktop or
Claude Code read the show and send IPC commands through one tool; the daemon refuses an assistant's changes unless the
operator allows them in the app (off at every start) and never lets it touch the show file, output, RDM, remote or lock
(`assistant.md` AST-01..09). The first service runs on 0.12.0, cut from main after this build, not on 0.11.0
(`release.md` REL-26).

**Alternatives considered:** a local model first (IDEA-28, needs its spike); a tool per IPC command; the MCP server
inside the daemon; programming *Kerk* by hand on 0.11.0.

**Why:** the owner wants the Christmas show programmed by asking, before the service; MCP reuses the IPC contract with
no engine logic outside the engine, and 0.11.0 is not installed yet, so moving the candidate costs nothing.

**Reversal trigger:** the assistant changes the show without the operator, or the new candidate cannot be installed
on the church Mac in time for Christmas.

## 2026-12-09 — Blending layers and wheels: what the build chose where the criteria were silent (BLN-01..03)

**Decision:** a blend acts only while the entry's effective mode is Absolute and it is no path or Hue shift; switching
an entry to *Rel* keeps its `blend` but ignores it (only `effect.set blend` is refused). *x* is the entry's own output
on a zero base with `top` = size (after `size_to`), so a map's Dimmer output gives size · brightness; a member the entry
does not act on now (cycles done, no place) keeps the value below. `blend` is always saved, as `stack` is. A map's Top
wheel shows for the Dimmer and the Both output. The map editor gains Stack and Blend after Output, since FX-92 shows the
chips for every absolute non-path entry and a map had no Stack row. A wheel name the entry does not show is refused.

**Alternatives considered:** resetting `blend` to Over when the mode turns relative; Top for the Dimmer output only;
leaving the map editor without Stack.

**Why:** the fewest moving parts that match FX-91..93 and let the run's ripple layer over a wash.

**Reversal trigger:** operators expect a relative switch to clear the blend, or a map's Stack row is not wanted.

## 2026-12-09 — Layers blend on the value below; wheels follow the entry (P2-11, every recommendation accepted)

**Decision:** an absolute effect entry has a `blend`, Over (as before), Add, Max or Multiply, acting on the value below
it in the stack or on the base; relative entries and paths keep adding; the engine builds the effect wheels from the
current entry, leaving out what it does not use (`effects.md` FX-91..94, SHW-42).

**Alternatives considered:** a separate stack mode for colour only; opacity per layer as Titan's pixel mapper;
`ColourMix` in *Rel* as a mixing colour layer.

**Why:** the four blends of any picture tool cover colour layers that both show, dimmer masks and pixel effects over a
wash with one key, and wheels that change nothing confused the PIX-03 run.

**Reversal trigger:** operators need opacity or other blends (screen, difference), or a fixed wheel layout across kinds.

## 2026-12-09 — Pixel effects: what the build chose where the criteria were silent (PIX-01, PIX-02)

**Decision:** the canvas is half-open: a band coordinate is shrunk by 0.9999 around the middle, so the last member of a
row lies in the last band and two colours over a row do not meet themselves at both ends. Radial is twice the distance
from the centre over the zoom, Sweep the angle over a full turn, Noise smoothstep value noise on a fixed lattice. A
canvas is remade when a place fingerprint (members, places, cell pitch) changes, checked each tick; parked fixtures
count in the bounding box. Only cells of a map are in play: a map member's cells each get a point, other effects stay
on whole fixtures; a cell's effect step reads the same entry. Map entries ignore positions and order keys (one picture,
one clock), and only the looks ask for two placed targets. The Dimmer output takes top minus size times one minus the
brightest component and ignores the base; between cues, colour lists of different length do not
blend: the new list shows at once. Text scrolls towards the start of the band, its background is the second colour; an image fills
the canvas (no letterbox), nearest pixel, bytes over 255 with no gamma. A gone or missing image shows black and warns
once per entry. Image ids are never reused; a remove that an effect still uses is refused and names the first user. A
source swap keeps text and image. The thumbnail is a 64 x 64 PNG in base64; the snapshot sends the image list again only
when an id, name or size changed. Decoding is `png` (MIT/Apache-2.0) and `zune-jpeg` (MIT/Apache-2.0/Zlib), in the
daemon only; a JPEG is refused over 8192 px a side. An import decodes on the engine thread.
**Why:** the smallest rules that give the pictures the criteria draw; a show never needs the source file again.
**Reversal trigger:** a 4 MB import makes a frame late on the desk (move decoding off the engine thread), or operators
want an image letterboxed or smoothed.

## 2026-12-09 — Pixel effects are a shape kind on the plan (P2-10, ADR-014, every recommendation accepted)

**Decision:** a pixel effect is the shape kind `Map`: a picture (bands, noise, text or an imported image) sampled at
each member's place on the plan, scaled into the members' bounding box; cells lie in a line through their fixture at a
pitch per fixture; the output is colour, dimmer from brightness, or both (`effects.md` FX-82..90, `plan.md` PLN-27,
SHW-41).

**Alternatives considered:** a pixel mapper apart from effects with its own layouts and layers (Titan); a canvas laid by
hand over the plan (grandMA3); cell positions from GDTF geometry.

**Why:** one place per fixture stays the one truth for the plan, pixel effects and 3D, and as a shape kind a pixel look
gets speed, masters, cycles, layers, cues and palettes for free; a video stream can later be one more source.

**Reversal trigger:** operators need one picture over several selections, a canvas that does not follow the members, or
mapping onto attributes other than colour and dimmer.

## 2026-12-09 — Pixel effects in the app: what the build chose (PIX-03)

**Decision:** FX-90 gains `map.points` (owner, 2026-12-09): each member's canvas point `[u, v]` in member order, `null`
without a place, so the editor's canvas draws the engine's points and Swift computes no geometry. The canvas is the
unit square with the front at the bottom, as the plan; a drag sends `centre` while it moves. Zoom shows percent and
sends the factor (0.1–10). The Patch table's *Pitch* reads as the other place columns do; it is set in the Selected
panel's *Pitch* field, shown when a placed fixture with cells is selected. Name, Fixture and Mode give up width so
Pitch fits without a sideways scroll. Image picking shows the show's thumbnails, *Import…* opens a file panel and sends
`image.import {path}`, Remove is on a thumbnail's context menu; renaming has no control yet. The FX wheels on a map
are IDEA-60.
**Why:** no lighting logic in Swift (ARCHITECTURE); the place columns are read-only in the table since PLN-17; the
run found Pitch off screen at the default window width.

## 2026-12-08 — Spreads in the app: what the build chose (SPR-02)

**Decision:** the **→** fields show and take percent (25 means `size_to` 0.25), as the Size slider shows percent. The
spread strip's dot for a position is 7 pt times that position's size factor, at least 2 pt; the factor comes from the
engine's positions (k/N over the largest), drawn only, never sent. With more than eight wheels the wheels may narrow to
88 pt, so the ten effect wheels fit at the 1280 pt minimum window. The run showed FX-79's offset with two Dimmer layers:
a colour-mix layer hides the one under it, so FX-81's cyan and magenta example is IDEA-59.
**Why:** the editor's other numbers are percent; a dot per fixture to drag is out of scope (P2-09); the run is honest
about what the output shows.

## 2026-12-08 — Spreads: what the build chose where the criteria were silent (SPR-01)

**Decision:** `size_to` and `speed_to` are fractions (0–2, 0.25–4) like `width`, saved and sent only when not 1.0, so
an older show saves the bytes it saved before. The member clocks of FX-77 are kept per position, not per fixture:
members at one position always share rate and start, so they are the same clock, and it survives members leaving or
joining; they appear the first time an entry runs with `speed_to` ≠ 100 % (started from the entry's clock) and stay
until the entry goes, so a later return to 100 % does not jump. The member factors are evaluated from the position and
count kept with the entry (no allocation, no table); `beats` from the spread or the steps is worked out from the kept
count and the step total, not per member. FX-79's "same beats" compares the beats a cycle lasts, so *Spread* over 8
meets a plain 8. The layer found under an added entry is the top programmer entry below it holding its first member
and first attribute, else the run of the latest activated playback holding them. The effect wheels' *Size →* and
*Speed →* move 1 % a step. A show's malformed `size_to`, `speed_to` or `beats` loads that entry at the default with
a line; other malformed values still leave the entry out (FX-28).

**Alternatives considered:** a clock per fixture; member clocks that disappear at 100 %; a cached factor per member;
comparing the stored `beats` value for FX-79.

**Reasoning:** the smallest state that meets FX-76..80 and keeps every older scenario's bytes (`fx_80_golden.txt`).

**Reversal trigger:** SPR-02's run shows an operator expecting members to fall back in step when `speed_to` returns to
100 %, or a layer to join a playback's clock in another way.

## 2026-12-08 — Spreads run over the selection positions (P2-09, every recommendation accepted)

**Decision:** an effect entry's size and speed may run from 100 % at the first position to a factor at the last, over
the same positions as the phase (wings, groups, blocks, flip); a member with its own speed keeps its own clock; `beats`
can follow the spread or the steps (Titan's *Match to Spread* and *Key Frame*); Titan's Offset is `phase`, and a layer
added in the programmer starts on the clock of the entry under it (`effects.md` FX-76..81, SHW-40).

**Alternatives considered:** From/To values with curves of their own; a range on every parameter (fade, width, top);
grandMA3's Phaser Editor with a dot per fixture.

**Why:** reusing FX-07's positions gives fans, mirrors and groups for free with two keys, and covers what operators
reach for without a new editor.

**Reversal trigger:** operators need ranges on other parameters or shapes the positions cannot give.

## 2026-12-08 — Step effects in the app: what the build chose where FX-75 was silent (STP-03)

**Decision:** a sideways drag of a step moves it by whole cells (FX-75), and ◂ ▸ on the selected step do the same for
a mouse or keyboard, with *Insert* and × next to them; a vertical swipe or *Remove* in a step's menu removes it. With no step tapped, the strip and *Update step* both act on the last step.
*Fade* is sent once, when its slider is let go, because `effect.steps set` is an undo step of its own and does not
coalesce as `effect.set` does. The step keys have no learn action yet. The *Step effect* tile shows in both the Looks
and the Shapes mode of the Looks window.

**Alternatives considered:** drag and drop between cells (the system drag needs a payload and fights the strip's
scroll); a live Fade slider with coalescing added to the engine (an engine change in an app build).

**Reasoning:** a drag that counts cells needs no drop target, and the chips are the accessible path; the last step is the one just recorded;
one undo step per Fade change keeps Undo useful.

## 2026-12-08 — Step effects: what the build chose where the criteria were silent (STP-01, STP-02)

**Decision:** a step's attribute is stored as a programmer value is (`Stored`: a value, or a palette reference with
its fallback), so a deleted palette plays the value the step was recorded with (FX-74). Relative size centres on the
mean of the steps that hold the attribute, not of every step (a colour-only step does not weigh a position twice).
An entry applied from an effect palette copies its steps; FX-23's pointer keeps reading only the parameters. A new
recorded entry starts at size 100 %, absolute, the default BPM; recorded steps take FX-70's defaults (time 1, fade
100 %, Linear). `effect.steps` indices are 0-based; `group` names the attribute group to take (none: all), as
`effect.stop` does. A recording entry passes the value below it through, so it hides an effect beneath it.

**Alternatives considered:** a step reference resolved to values when its palette is deleted; the mean over all steps
with held values filled in; steps that follow the effect palette as its parameters do.

**Reasoning:** the smallest reading of FX-69..74 that reuses PAL-11's references and FX-23 as they are; following a
palette's steps can come if STP-03's run asks for it.

**Reversal trigger:** STP-03's run shows an operator expecting an applied effect palette's steps to follow later edits.

## 2026-12-08 — Step effects are a shape kind (P2-08, ADR-013, every recommendation accepted)

**Decision:** a step effect is the shape kind `Steps`, whose entry holds 2–32 steps; a step holds one value or one
palette reference per attribute (a palette resolves per fixture); each step has a time weight, a fade share and one of
four curves; size is absolute from the base by default, relative around the steps' centre for scalar attributes;
steps are recorded from the programmer as Titan's *Add Frame*, silent until *Finish* (`effects.md` FX-69..75, SHW-39).

**Alternatives considered:** a separate library of named step effects; a value per fixture in each step; a free curve
editor; ColourMix grown to every attribute.

**Why:** as a shape kind a step effect gets spread, speed, masters, cycles, layers, cues and effect palettes for free,
and one value or palette per step keeps it usable on any selection.

**Reversal trigger:** operators need a value per fixture without palettes, or curves the four do not give.

## 2026-12-08 — FX layers in the app: what the build chose where FX-68 was silent (LAY-04)

**Decision:** *Add layer* also covers the raw shapes of the Looks window's Shapes switch, not only the looks; it is
view state in the app (`UIState`), so no deck key or learn action toggles it yet. A swipe either way removes the row's
entry, and the row's context menu has *Remove* for a mouse. A plain tap sends no `stack`, so it is byte for byte what
it sent before.

**Alternatives considered:** the switch on looks only; a learnable action for the switch and for Remove.

**Reasoning:** the raw shapes are taps in the same window, and FX-68 names no surface for either; a learnable action
can follow when a deck or surface needs it.

## 2026-12-08 — FX layers: what the build chose where the criteria were silent (LAY-01..03)

**Decision:** a palette applied with Add (FX-64) makes each of its entries Add; Include keeps each entry's stack; an
Add count only counts entries that act this tick; a programmer entry with no live state takes no part; the down pass
of FX-63 looks only at absolute runs for the topmost Replace. FX-66's Ltp behaviour stands aside on Ltp attributes only.

**Alternatives considered:** keep a palette's own stacks under Add; let FX-66 also step aside on Htp attributes.

**Reasoning:** smallest reading of FX-62..66 that keeps every older scenario byte-identical (FX-67's golden hashes).
On Htp the shape already merges as an intensity (FX-63), so standing aside there would drop a dimmer shape.

**Reversal trigger:** LAY-04's run shows an operator expecting a palette's own Replace entries to survive an Add.

## 2026-12-08 — FX layers: each effect replaces or adds (P2-07, ADR-012, every recommendation accepted)

**Decision:** an effect entry replaces what is below it (the default, as before) or adds on top of it. Per member and
attribute the entries are ordered as ENG-15 orders sources; from the top, adding entries are taken down to the first
replacing one, and the value is built bottom up (relative adds its offset, absolute gives its value). Dimmer shapes of
several playbacks each act on their own playback's level and merge as intensities. An *Add layer* switch in the Looks
window adds a look as a layer; layers pair by shape on a Go; a cue's own entries sit above tracked ones. Titan's Shape
behaviour per playback, Overlay by default or LTP (`effects.md` FX-62..68, ENG-15 amended, SHW-38).

**Alternatives considered:** everything adds (Titan's "shapes combine"); layers only inside one owner; fixed layer
slots as grandMA3; ⌥-tap to add a layer; a show-wide Shape behaviour default.

**Why:** existing shows and a plain tap on a look stay as they are, while a tilt bounce on a running circle, a hue shift
on a rainbow and two playbacks' dimmer chases become possible with one rule.

**Reversal trigger:** operators want other ways to combine than adding, or stack layers by accident.

## 2026-12-08 — A size master sends the factor Flash gives (FXM-04, owner)

**Decision:** a size master's live part carries `size`, its factor now (the fader, full while Flash is held, times the
scale), as a BPM master's carries its effective `multiplier`; the strip shows that number (`effects.md` FX-60).

**Alternatives considered:** the app shows 100 % while `flash` is set: no engine change, but the Flash rule would live
in Swift too and miss Swop.

**Why:** the strip kept showing the fader's 0 % while Flash held the shapes at full (FXM-03 run); the engine already
knows the factor, the app only shows it.

**Reversal trigger:** none expected.

## 2026-12-08 — A playback's dimmer shape merges as an intensity (CYC-04, owner)

**Decision:** an absolute effect of a playback on an `Htp` attribute takes the place of that playback's own level only,
scaled by its *m*, and merges with the other sources as any intensity does: the highest priority, then the highest
value (`effects.md` FX-25, `engine-merge.md` ENG-16). At *m* = 0 the playback adds nothing; a programmer level or a
higher-priority playback on the same fixture hides a lower playback's dimmer chase.

**Alternatives considered:** the highest of the shape and the others whatever their priority (closer to the old
behaviour, where the shape replaced every source's level).

**Why:** an active list at fader 0 with a dimmer chase held every other playback's fixtures at 0 (CYC-03 run); a shape
on the fader is an intensity, so it follows the intensity rules (ENG-01..04).

**Reversal trigger:** an operator who needs a playback's dimmer chase to run through a programmer level.

## 2026-12-07 — FX masters and cycles (P2-06, every recommendation accepted)

**Decision:** size masters 1–4 as a new master kind; each effect entry gets a size source next to its speed source,
and a playback may choose both sources for all its cues (Titan's Effects tab); a new size master starts full and its
level is saved; speed on the fader is off, up to the recorded speed or up to twice it. An entry may stop after a number
of cycles: the members start in turn by their spread, so one wave runs through the rig, and a finished one-shot leaves
its base; Restart and a cue fire run it again. A chase may release after one round, Go restarts an ended *Stop on final
step* chase, and effects on chase steps keep working per step over the step's crossfade (`effects.md` FX-54..61,
`cuelists.md` CUE-80/81, SHW-36/37).

**Alternatives considered:** sources only per playback (as Titan) or only per entry (as speed today); a size master's
level as live as a Rate master's; all members stopping at the same moment; holding the last value after a one-shot.

**Why:** a busked effect needs a master as much as a recorded one; opening a show must never shrink the shapes; a wave
cut mid-way through most fixtures does not look like one wave; ending at the base is what stopping an effect does now.

**Reversal trigger:** an operator who needs a one-shot to stay at its last value, or members to stop together.

## 2026-12-07 — Move In Dark reads the tick's own output (MID-01)

**Decision:** the dark check of CUE-76 reads the output of the tick in which it runs, after the merge and before the
Grand Master and DBO, at fixture level (a cell's own dimmer is not looked at). A fixture is looked at only when the list
holds an I attribute for it. `mid_moving` counts a fixture from the decision to the end of its move, the delay included.

**Alternatives considered:** the previous tick's output (a zero-time cue would decide one tick late); counting only
from the start of the fade.

**Why:** a cue that blacks a spot out at once should start its delay in that tick; the MID mark should show as soon as
a move is coming.

**Reversal trigger:** a rig with cell dimmers (pixel bars) where Move In Dark should act.

## 2026-12-07 — Move In Dark holds through dark cues; Align reads its sources first (review of #382, owner)

**Decision:** amends the entry below. A Move In Dark move holds while the fixture stays dark: a cue between the one it
went dark in and the one that lights it leaves the moved attributes where they are, tracked or hard, also while the
move still runs and across a loop's end (`cuelists.md` CUE-76, CUE-77). The MID mark shows on the playback while
fixtures move in the dark (`mid_moving`), not on a cue (CUE-78). Align reads every source value before writing any
target, and leaves a target alone only when it is the source fixture it maps to (`programmer.md` PRG-111, PRG-113).

**Alternatives considered:** move with `Early` only attributes no cue in between changes; a per-cue `mid_moved` flag
from the engine; skipping every target that is in the source group.

**Why:** the review found that a dark cue in between faded the fixture back, so it lit while still moving; a per-cue
tag needed lighting logic in the app; and overlapping sources gave two readings.

**Reversal trigger:** a show that needs a dark cue in between to place the fixture somewhere else on purpose.

## 2026-12-07 — Align, more effect forms and Move In Dark (P2-05, every recommendation accepted)

**Decision:** Align copies from a fixture or group the operator touches, as Titan's *Align Fixtures*: only what the
source holds in the programmer by default, palette references kept (`programmer.md` PRG-111..116). The shape library
gains five waves, four paths, Fire and Water and twelve looks; Saw stays RampUp and Fly in/out is left out
(`effects.md` FX-49..53). Move In Dark is Titan's subset: Off / Early / Late per list, off by default, 1 s delay and
2 s fade, *No move in dark* per cue; the move is the target cue's values started early (`cuelists.md` CUE-75..79).
Schema 18 for the forms, 19 for Move In Dark (SHW-34/35). Builds: Align, then the forms, then Move In Dark.

**Alternatives considered:** grandMA3's Align as a spread (Fan does that); Move In Dark on by default for new lists;
MA3's per-cue preference and Titan's Cue Number / Cue Offset; Eos's referenced marks.

**Why:** Titan is the behavioural reference; off by default changes no show without asking; the subset covers a
church service's movers without a mark model.

**Reversal trigger:** a show where a fixture visibly moves in the dark too late or too early with Early and Late.

## 2026-12-06 — The plan's number is always drawn; the title row never shrinks (PLB-05's hand check, owner)

**Decision:** amends the entry below and the review of #380, decision 1. A symbol's number is always drawn inside it,
its font following the symbol (8 to 20 pt, never wider than it); a bar's number sits on a small plate. The plan's
title row keeps its switch and buttons at full size, and the Grid menu shows only while Edit is on (`plan.md` PLN-16,
PLN-23).

**Alternatives considered:** hide the number below 28 pt (the spec before the run); the number beside the symbol.

**Why:** in the hand check numbers vanished at Fit and the title row cut off its labels in a quarter window.

**Reversal trigger:** a dense rig where numbers inside the symbols become unreadable clutter.

## 2026-12-06 — The rig plan's look: a shape per kind, to scale, and Expand (P2-04, every recommendation accepted)

**Decision:** amends 2026-12-06 (the rig plan), decision 7. Symbols are drawn to a nominal size on the plan (0.4 m, 22 to 72
pt on screen), in a shape per kind the engine derives from the profile (mover, bar, wash, dimmer, other); the colour stays
on the rim at 0 %; marks sit inside the symbol; Fit includes them; **Expand** lets the Fixtures window take the whole window
grid with the attribute bar kept (`plan.md` PLN-19..26).

**Alternatives considered:** symbols of fixed size (the first spec); a Plan tab on the Views screen; a kind set by hand.

**Why:** after PLB-03 the owner found the plan too small and not good-looking; a symbol that grows with the zoom and a quarter
window that can expand fix both, and a derived kind needs no work per fixture.

**Reversal trigger:** a common fixture is drawn as the wrong kind, or the sizes feel wrong in the hand check.

---

## 2026-12-06 — The rig plan without arrow-key nudge; a drag keeps its shape (review of #374, owner)

**Decision:** amends the entry below. The arrow keys do not nudge in the plan, and `patch.nudge` goes. A drag snaps only the
symbol held; the others move by the same amount. An out-of-range place, given or computed, is refused whole with a warning.
`circle` turns around the mean of the placed fixtures (`plan.md`, FIX-12..16).

**Alternatives considered:** nudge on ⇧ with the arrows; snap every dragged fixture; clamp an out-of-range result.

**Why:** ⌥ with an arrow is Fix ±1, All and Highlight (UI-86) and ↑ ↓ are the command history (UI-27); a drag with ⌘ and the
Patch table's X and Y place finely enough. Snapping each fixture breaks a circle; clamping changes a shape without saying so.

**Reversal trigger:** placing by drag and typing proves too slow in the PLB-03 run.

---

## 2026-12-06 — The rig plan: one plan on each fixture's real place (P2-03, every recommendation accepted)

**Decision:** IDEA-25 is the next phase-2 feature. Each patched fixture gets an optional place in metres (x, y, z, rot),
schema 17. The Fixtures window's switch becomes Fixtures | Groups | Plan: a top view, front at the bottom, symbols not to
scale in live colour; a box selects in the direction of the drag; Edit has grid snap, Line, Grid, Circle, Align,
Distribute and arrow-key nudge (`plan.md` PLN-01..18). A background image comes later.

**Alternatives considered:** Titan's free layouts, several per show and apart from where fixtures hang (grandMA3 and Onyx
do the same); a screen of its own on the rail; a box that always selects left to right.

**Why:** a real place is what the 3D visualiser (IDEA-41) and pixel effects (IDEA-33 part 7, IDEA-58) need, so one model
serves all three; free layouts with playbacks and macros belong with user pages (IDEA-26). On the Fixtures window the plan
is at hand while programming.

**Reversal trigger:** operators need a second arrangement of the same fixtures that is not where they hang, before user
pages come.

---

## 2026-12-05 — The first service runs on 0.11.0, not 0.10.0 (owner; amends 2026-11-16)

**Decision:** the service candidate, the release the first Sunday service runs on (VS4-03) and the one VS4-07 puts on
the church Mac, is **0.11.0**, cut from `main` now. Patches before 1.0.0 are `0.11.y`. Everything else in the 2026-11-16
entry stands: 1.0.0 after a service that went well, with its gap review's fixes and P1-38 measured.

**Alternatives considered:** keep 0.10.0 and patch it; install 0.10.0 and program *Kerk* on it.

**Why:** 0.10.0 was never installed anywhere, so nobody is on it. It saves schema 15, and `main` has saved schema 16
since XTR-01, so a *Kerk* programmed on a current build would not open in 0.10.0 (the reversal trigger of 2026-12-04).
Everything since, such as batch J, calm notices, taking over a lost engine and a BCF2000 behind MIDI, is only on `main`.

**Reversal trigger:** 0.11.0 shows a defect at home or on VS4-07 that 0.10.0 did not have and that no `0.11.y` can fix
before the service.

---

## 2026-12-04 — Calm notices, taking over a lost engine, a BCF2000 behind MIDI (P1-47, every recommendation accepted)

**Decision:** IDEA-24, IDEA-37 and IDEA-48 are phase 1. "Autosave … works again" is a notice, and the message zone shows a
notice in the text colour, a warning amber, an error red (SHW-13, UI-99). An app on another engine starts its own bundled
engine at once when that engine goes, with this app's last show (REL-31). The Mackie power-on query brings a surface's full
feedback, and gives a device with nothing else the Mackie Control profile (CTL-77, CTL-78). Slots 9 and up on a BCF2000 are
reached by Learn, no new code. No schema change. Build tasks MSG-01, TKO-01, MCU-01.
**Alternatives:** asking before taking over, or waiting for the other engine; `*H4MIDI*` in the profile's patterns; Bank
walking windows on every Mackie surface; green for a notice (owner decisions P1-47).
**Why:** a dark stage is worse than an unasked takeover; the query is unique to Mackie Control, so it never picks a wrong
profile; good news should not look like a warning.
**Reversal trigger:** a takeover starts the wrong show in a service, or a non-Mackie device sends the Mackie query.

## 2026-12-03 — Unfold a cue list or chase onto the faders (P1-46, every recommendation accepted)

**Decision:** IDEA-46 is phase 1. Unfold is live engine state, one list for every client and surface (CUE-70, CTL-76); entering
changes nothing on stage; every slot shows cues, Locked ones included (CUE-71); a raised fader plays its cue's state, tracked
values included, as a memory beside the list, and both strip buttons flash it (CUE-72); leaving pulls the unfolded faders down
(CUE-73); Insert on a strip puts a cue before that one, halfway (CUE-74). No schema change. Build tasks UNF-01, UNF-02.
**Alternatives:** Unfold as app view state; the cue's own values only, or Go to cue on the list; locked slots kept; refusing to
leave with a fader up (owner decisions P1-46).
**Why:** the fader shows the cue as the show shows it, so Record Step edits what is seen, and opening Unfold mid-service is safe.
**Reversal trigger:** an operator needs a locked handle while unfolded, or wants the faders to drive the list itself.

## 2026-12-02 — How the RDM tab picks a type and stays current (XTR-07, within UI-97, PAT-51)
**Decision:** **Patch selected** sends the type and mode picked in the Patch screen's Add strip as `patch.rdm`'s `profile` and
`mode` when one is picked (its title then names them), else no profile, so the engine matches by labels; **Patch all** never
sends a profile. After a Patch the app asks `rdm.discover` again so *Patched as* follows; after an Undo it stays as it was until
the next Discover (the manual says so). Identify's state is the engine's `identify`, never the app's.
**Alternatives:** a profile picker per row (a second picker beside the Add strip's); the daemon sending the list again on every
patch change (an IPC-69 change, for the owner).
**Why:** PAT-51 leaves the pick to the operator and the Add strip already is the type picker; one more Discover costs a few
seconds of RDM traffic and no engine change.
**Reversal trigger:** the owner's run (`tests/hardware/rdm.md`) finds the stale column after an Undo confusing, or a real node
slow enough that the extra Discover gets in the way.

## 2026-12-02 — How RDM over Art-Net listens and matches (XTR-06, within OUT-44, OUT-45, PAT-51)

**Decision:** One RDM worker thread, started on the first RDM command, does all RDM I/O; the tick only hands requests over and
drains answers. It listens on UDP 6454, where real nodes answer, and takes an ephemeral port with one log line when another
program holds 6454; `--rdm-node-port` (default 6454) is the port it sends to, so a simulated node on 127.0.0.1 can stand in.
`--no-artnet` refuses RDM too: no Art-Net at all leaves the Mac. A device that does not answer DEVICE_INFO within 2 s is not
asked its labels (one timeout, not three). An ACKed change goes to every client, not only the asker. PAT-51's labels match
case-insensitively after LIB-18's trimming (spaces and NULs), so "ACME" finds "Acme"; two matches still refuse.
**Alternatives:** a socket per node (several listeners on 6454); RDM allowed under `--no-artnet` (an RDM request can still
reach a real node); exact-case labels (devices often send upper case).
**Reversal trigger:** the owner's run on a bought node (XTR-07, `tests/hardware/rdm.md`) shows a node that answers elsewhere
than 6454 or the sending port, or a label that matches the wrong type.

## 2026-12-01 — Freeze, Curves, Flip, Lamp macros and RDM (P1-45, every recommendation accepted)

**Decision:** IDEA-50..54 are phase 1. Freeze holds an attribute's output past GM and DBO and snaps back on Unfreeze (PAT-48);
six curves we can define (PAT-49); Flip writes the programmer (PRG-110); a macro holds for the seconds in its slot's name plus
one, else 5 s, and the app asks before Lamp off and Reset (LIB-43, PAT-50, UI-96); RDM is built last against a simulated node,
its gate 3 run waits for a bought node (OUT-44, 45, PAT-51, UI-97); schema 16 is accepted (SHW-32). Build tasks XTR-01..07.
Review of #355 (owner, 2026-12-01): Flip moves pan towards the middle (up below 0.5, down from 0.5), so a second Flip goes back,
as Titan's single swap to the opposite yoke position; on a range over 360° from a pan more than 180° from the middle no
two-step rule can go back. Schema 16 also carries LIB-43's slot keys `macro` and `hold` (SHW-32, XTR-04).

**Reversal trigger:** a service needs a show saved on 16 opened in 0.10.0, or a curve the six do not give.

## 2026-12-01 — A tracked value names its cue; a screen visit keeps the windows (P1-44, every recommendation accepted)

**Decision:** IDEA-45 and IDEA-56 are phase 1. A tracked value's label names only the cue that stored it ("Dienst · Q1");
Fixture info and `why` give both cues (ENG-26, IPC-68, UI-93). Under a screen the workspaces stay built and hidden, as a hidden
workspace is, so a visit keeps every window's view state; no view state moves into `UIState` (UI-94). Build tasks SMV-01, SMV-02.

## 2026-11-23 — The desk's top is the 1.5 mm black/white engraving plate (owner, HWB-11; amends HW-50, 2026-11-15)

**Decision:** The top plate is one 1.5 mm black/white engraving plate from Laserlokaal, with white engraved legends and
MX switches clipped straight into it. The 3 mm matte black cast acrylic is dropped.

**Alternatives considered:** 3 mm matte black cast acrylic (the 2026-11-15 record said 2 mm; the strip that came is
3 mm). Its legends engrave grey and shallow and read poorly, and an MX switch cannot clip into 3 mm, so every key would
need a window and a second plate under it.

**Why:** the two strips side by side (2026-11-23). On the engraving plate the legends are crisp white on black, down to
the 2 mm "Go 2.0" and the 0.2 mm line, and the 1.5 mm plate takes MX switches directly. Laserlokaal cut this first
strip with the acrylic's layout (key windows instead of MX holes) and is sending a recut. The owner chose on the look
without waiting for it.

**Reversal trigger:** the recut strip clips an MX switch in none of its 13.8 / 13.9 / 14.0 holes, or HWB-11's run finds
the plate too soft on both backings and closer ribs or a bottom skin cannot fix it.

---

## 2026-11-18 — In Blind, every edit of what is on stage asks first (PRG-108, IPC-67)

**Decision:** in Blind, any edit that changes a live cue or an on-stage palette asks first: its values, and also its times,
legend or a delete, as the daemon already does (`Engine::guarded`). The app asks for whatever the daemon refuses (UI-92).
**Alternatives:** narrow the daemon to the nine value commands PRG-108 listed, so a time or legend change goes on stage
without a question. **Why:** a changed fade time or a deleted live cue changes the stage too; the question is as useful there,
and the code already does it. Owner, 2026-11-18, after the review of #347. **Reversal trigger:** the question gets in the way
of routine fixes during a service.

## 2026-11-17 — Blind and Edit in phase 1, every recommendation accepted (P1-31)

**Decision:** Blind keeps a frozen copy of the programmer on stage while playbacks stay live (PRG-105); Highlight is refused
in Blind (PRG-106); in Blind a stored change to a cue or palette on stage asks first (PRG-108, UI-92); leaving Blind with a
full programmer asks *Go live*, *Clear, then go live* or *Stay blind* (UI-90); Edit sets the programmer aside, loads one
palette and gives the programmer back, does not turn Blind on, and saves as Merge (PAL-36, PAL-37). This reverses palettes
owner decision 4 (no Edit in phase 1). Build tasks BLD-01..05.

**Alternatives considered:** Blind holding the whole stage; Highlight allowed in Blind; Titan's silent stored change and
direct go-live; Edit always blind; Save as Quick Merge or Replace; Blind on one playback (no visualiser to send it to).

**Why:** Blind exists so a fix during a service never shows by surprise; the asks guard the two moments it otherwise would.
Titan's behaviour is kept wherever its manual says what it is.

**Reversal trigger:** the asks get in the way in real use, or a visualiser arrives and makes Blind on one playback useful.

---

## 2026-11-17 — LEE's answer counts as permission: the full LEE table ships (VS2-50)

**Decision:** LEE Filters support answered on 2026-11-17 that CMDMX is "most welcome to use the information which is
publicly available"; the owner takes that as the written permission asked for on 2026-10-28. The full LEE colour range
(number, name, tungsten x, y from leefilters.com) ships in `subprojects/engine/gels/lee.json`, with a `NOTICE` that
credits LEE Filters and names the email, and the script that fetched it beside it.

**Alternatives considered:** asking LEE once more for a plain "yes" to shipping the data in the software, as the answer
names a website and "product name and descriptions" (a reply was drafted); a user-supplied gel file instead.

**Why:** the owner judged the answer clear enough; the data are public, attributed, and limited to number, name and
x, y.

**Reversal trigger:** LEE or Panavision objects: then the table goes back to `[]` and a user-supplied gel file follows.

---

## 2026-11-16 — The top plate's test backing: ribs every 16.5 mm for 0.10 mm under 20 N, faders on 2.7 mm rails (HWB-11, HW-50)

**Decision:** The 1.5 mm engraving plate may give at most 0.10 mm under a 20 N push between its supports. For the weakest
reading of the plate (ABS core, E 2.0 GPa) that means open cells of at most 16.5 mm, half the 33 mm fader pitch. The
test strip gets two printed backings that differ only in a 2 mm closed skin, so the owner's run compares exactly that.
Faders hang under 2.7 mm rails with their screw heads sunk in the rail's top face, under the plate. That leaves 4.0 mm of
the PSM's lever above the plate, against 5.7 mm on the printed panel. Record:
`subprojects/hardware/cad/acryl-proef/onderframe/README.md`.

**Alternatives considered:** a 33 mm lattice like the printed AMS panel (0.39 mm under 20 N on 1.5 mm plate); one
backing only; thicker rails with more material under the screw heads (less lever above the plate).

**Why:** a bought desk's 1.5 mm aluminium gives about 0.01 mm over 33 mm, and the plastic plate is 35 times less stiff,
so only close support can make it feel solid. Two variants in one print run answer whether the open lattice is enough
before HWB-07 commits to one.

**Reversal trigger:** the run (`tests/hardware/top-plate.md`) shows the knob not seating on 4.0 mm of lever, or the
plate feeling soft on the lattice although the numbers say 0.10 mm.

---

## 2026-11-16 — Gate 2 is the owner's only for what the risk gate does not call green (ARB-03; amends 2026-11-13)

**Decision:** A PR the risk gate calls green merges by itself once the required checks pass, when the repository
variable `AUTOMERGE` is `on`. Amber goes back to the build session for at most two fix rounds; red, and every PR while
`AUTOMERGE` is not `on`, stays with the owner (gate 2 as before). The merge is enabled with the owner's token
(`AUTOMERGE_TOKEN`), so the merge starts the workflows on `main`. The owner turns `AUTOMERGE` on and sets the repo's
auto-merge and ruleset; the harness never does. Every finding a PR leaves is a `FIX` row before it merges, whatever its
lane (the fix block in `CLAUDE.md`).

**Alternatives considered:** the owner keeps merging every PR; auto-merge with the default `GITHUB_TOKEN` (its merge
starts no workflow on `main`, so CI and the website would not run after it).

**Why:** fifteen PRs went through the gate in shadow (`tests/manual/runs/2026-11-16-ARB-03.md`): every PR that needed a
fix afterwards was red, and neither green needed one.

**Reversal trigger:** as on 2026-11-13: an auto-merged PR has to be reverted, or a fix follows within a week on more
than one of the first five greens: `AUTOMERGE` goes off.

## 2026-11-16 — The flap's foot rod is bonded into the arms, not held by grub screws (HWB-10)

**Decision:** The 8 mm foot rod is bonded into both strut arms with Loctite 648, and the arms become plain flat parts
(DXF and STEP in `subprojects/hardware/cad/klep/`). The M4 grub screw in each arm's foot end is dropped.

**Alternatives considered:** the M4 grub screw onto a flat on the rod; an M3 one; screws in the rod's ends with
washers, which reach below the groove's floor; shaft collars, which are too big for the groove.

**Reasoning:** An M4 tap hole in the 5 mm arm leaves 0.85 mm of wall either side, so it would split. A bonded rod
makes the strut one rigid frame, which keeps the two arms in step, and the arm becomes a part any laser, waterjet or
CNC shop can cut from the DXF.

**Reversal trigger:** the strut must come apart without heat, or the bond lets go in the gate-3 pushes.

## 2026-11-16 — The first service runs on 0.10.0; 1.0.0 follows a service that went well (owner; amends 2026-11-14)

**Decision:** the release the first Sunday service runs on (VS4-03) is **0.10.0**, the service candidate. **1.0.0**
is cut after that service has gone well on CMDMX, with the fixes of the gap review that follows it and P1-38 (the
engine's load on about 260 fixtures in a release build) measured. Notarisation (VS8-08) and Blind and Edit (P1-31)
are not conditions for 1.0.0. Patches before it are `0.10.y`. Everything else in the 2026-11-14 entry stands: a
release only when there is something to install, on the owner's word, the gap review after a milestone release.

**Alternatives considered:** 1.0.0 as the release the service runs on (2026-11-14); 1.0.0 only when notarised and with
Blind and Edit as well.

**Why:** 1.0 should say "it worked in the church", not promise it beforehand. The version number follows the proof.

**Reversal trigger:** the first service keeps slipping while the software is ready, and the website's announcement needs a 1.0.

## 2026-11-15 — Tests that need real frames start twice, the second time on loopback only (owner, TST-01, OUT-43)

**Decision:** A daemon test that must see real frames or a real node change first runs with `--no-artnet --no-sacn
--no-serial`, points the node at 127.0.0.1 (or a serial port that does not exist), saves with SIGTERM, and restarts with
only that kind on, marked `// OUT-43: loopback`; `out_43_tests_send_no_dmx` accepts only such a start.

**Alternatives considered:** every start with all three flags, dropping the wire checks of IPC-44, IPC-50, OUT-40 and
IPC-52; or pointing the node at loopback after a start with output on, which sends the Demo to the network until the edit.

**Reasoning:** The FIL-01..03 run found Demo values on the owner's network, where the church rig and the desk's Eurolite
listen. The restart keeps the wire coverage and never sends a frame off the Mac.

**Reversal trigger:** the daemon gains a way to set a node's destination before the first tick (a test-only flag or a
seeded show), which makes the restart unnecessary.

## 2026-11-15 — The flap's hinge: a €2 black piano hinge instead of the Pinet stainless one (owner, HWB-10)

**Decision:** The screen flap hinges on a Duovorm black zinc-plated steel piano hinge, 480 x 25 x 0.7 mm (meubelbeslagonline.nl, €2.32), used uncut at X 72..552 and let 0.7 mm into the walnut and the deck. It replaces the Pinet stainless 25 x 1.0 hinge from RS. Record: `subprojects/hardware/cad/klep/README.md`.

**Alternatives considered:** the Pinet hinge (RS 328-9666); a Hettich stainless matt hinge, 1200 x 32 mm (Hornbach, about €7.55), whose 16 mm leaves are wider than the 12.3 mm walnut bar; a brass-plated Hettich of 20 mm.

**Reasoning:** The owner found the RS hinge too dear. The hinge carries at most about 100 N spread over 480 mm, it has the right width for the walnut bar, and black suits the anthracite and walnut.

**Reversal trigger:** the gate-3 run shows play in the hinge that counts toward the 2 mm of HW-56, or the black finish wears off where it shows.

---

## 2026-11-15 — The screen flap: a walnut frame all round, a 0.38 mm lip, a 95 mm strut on grooves sunk in the deck (owner, HWB-10; amends HW-54)

**Decision:** The flap gets walnut on all four edges, not only on its sides: top and bottom bars of 570 x 12.3 x 24, so the only print joins on the face sit behind the glass and the walnut (HW-58). The glass sits 0.38 mm under the face. A 0.38 mm lip on the printed side fields holds it forward, and clamp strips press it from behind through 1 mm foam, with no glue. The hinge is a Pinet stainless piano hinge, 25 x 1.0 mm (RS 328-9666). The strut pivots 9 mm inside the flap, its foot rod drops into four grooves sunk 5 mm into the deck, and so it is 95 mm long instead of the massing's 85 (grooves at y 454.0, 493.2, 520.8 and 540.2). The cables run 40 mm along the hinge axis, so folding twists them by 45° instead of bending them. Record: `subprojects/hardware/cad/klep/README.md`.

**Alternatives considered:** a printed rim above and below the glass with keyed joins, which would show hairlines; one laser-cut face plate, which waits on the test strips and would set the glass 2 mm deep; black aluminium strips over the joins; true zero-gap flush glass, which needs glue; a rack standing proud of the deck, which hits the folded rod; a cable loop across the hinge line.

**Reasoning:** The owner chose walnut all round from the four options (2026-11-15). It echoes the desk's own walnut frame, protects the glass edges and gives the hinge screws hardwood. Nothing holds glass forward except something in front of it or glue, and a two-layer lip stays within the ±0.5 mm of HW-54.

**Reversal trigger:** the gate-3 run (`tests/hardware/flap.md`) shows the lip breaking off, the glass more than 0.5 mm off the face, more than 2 mm of movement under 20 N, or a cable pulling at its plug.

---

## 2026-11-15 — The desk's form: a flat printed body with a walnut frame, a screen flap on a strut, a laser-cut top plate (owner; amends HW-05, HW-50)

**Decision:** The desk (phase 10) is a flat anthracite body, 594 x 573 mm and 92 mm high at the front, with a 12 mm walnut frame round the top edge and front and side walls receding 16 mm toward the foot. The screen sits on a flap with walnut sides, hinged at the back of the deck and held by a fold-out aluminium strut whose foot drops into a sawtooth rack: 15, 25, 35 and 45°. Keycaps dark grey, fader knobs off-white, the GM knob red; the deck black with white legends. The top skin is one laser-cut plate screwed with M3 button heads into heat-set inserts in a printed under-panel; 1.5 mm black/white engraving plate (EUR 42.56 for the whole plate in one piece at Laserlokaal) or 2 mm black cast acrylic, chosen after the test strips. The preset faders are 60 mm (Bourns PTA6043), the playback faders and GM stay 100 mm. Record: `subprojects/hardware/cad/console/ontwerp/ontwerpblad.html`.

**Alternatives considered:** the first console (ply cheeks, printed bezel, 2020 frame), which the owner found not elegant; eleven side silhouettes, of which a floating slab (B) and a black body with a walnut frame (G); two mixes (M2 tilts the whole screen section); a quadrant with a clamping knob instead of the strut; Braun grey with walnut and aluminium with orange; frame bands of 8 and 20 mm; a printed top with AMS inlay legends (test panel 1: letters lifted from the PEI); bought-in aluminium plates.

**Reasoning:** The owner chose each step from options side by side (brief: sober, precise, playful; Dieter Rams' Braun and Teenage Engineering as references). A strut on a rack cannot slip under a finger on a touch screen, where friction hinges give way. A laser-cut plate gives one seamless top with crisp legends for the price of a few prints, and a new layout is a new plate.

**Reversal trigger:** the test strips show that neither material holds MX switches or reads well; the engineering of HWB-07 finds the flap or the printed body too weak.

## 2026-11-14 — Automatic legends: the lowest group with a legend, whole parts dropped, the softkey until the next look (TTN-06, PBK-54)

**Decision:** PBK-54's group is the lowest-numbered group with a legend whose fixtures are exactly the cue's (a group without a legend is passed over, not a stop). A legend over 32 characters keeps whole parts and ends in "…" ("Voorzijde podium links · Preek…"); a first part that alone does not fit is cut to 31 characters. The Legend softkey after a store stays until the selection changes, Esc, Record or another function, and does not hide the Cue softkeys of a right-click.

**Alternatives considered:** the lowest exact group even when it has no legend (then no group part at all); the softkey only until the next tap anywhere.

**Reasoning:** the spec left these open; a group without a legend says nothing, so the next one that does is the useful name. A softkey that vanishes on the first tap is gone before the operator looks.

**Reversal trigger:** the owner reads PBK-54 the other way, or the softkey gets in the way while programming.

## 2026-11-14 — Go and Back turn a chase: the step is taken in the new direction (TTN-03, CUE-66)

**Decision:** On a running Forward or Backward chase, Back starts step *n* − 1 and sets Backward, Go starts step *n* + 1 and sets Forward, whatever the direction was. A change of direction (Go, Back, the Go block's button, `direction`, the Chase tab) chooses the next step again at once. Go on a Forward chase keeps CUE-32's path, so a step set with Set next still counts. The Go guard (CUE-68) counts a Go from the time the daemon received it, not the tick.

**Alternatives considered:** CUE-32's "one step against the direction" with the new direction set after it, which makes Back on a Backward chase go up; keeping the next step chosen at the step's start until the step after.

**Reasoning:** Titan's Prev Step and Next Step move to the previous or next step number and set the direction; CUE-66's wording allowed both readings, so the spec text now says it. The run showed a turned chase taking one more step the old way.

**Reversal trigger:** the owner reads CUE-66 the other way.

## 2026-11-14 — Releases go by milestone, 1.0.0 is the first service (owner; amends 2026-11-02 and 2026-11-13)

**Decision:** a release goes out only when there is something to install, not after each batch: 15 tags in 12 days (v0.3.0
to v0.9.0) were too many to follow. The next sub-release is **1.0.0**, the release the first Sunday service runs on
(VS4-03, the finish line of phase 1); until then batches land on `main` without a tag. A patch (`0.9.y`, later `1.0.y`)
goes out only for a defect that hits someone on an installed release (the church Mac, the owner's Mac); every other fix
waits for the next release. Claude cuts no release without the owner's word, and pushes no patch tag after an auto-merge
(ARV-15 is withdrawn). The gap review follows a milestone release, so the next one comes after 1.0.0 and the first
service, as the fifth review already said. v0.9.0 (batch G) was cut by Claude on 2026-11-14 against the 2026-11-13 rule
that sub-releases are the owner's; it stays out, as the last release before this rule.

**Alternatives considered:** a fixed rhythm (every two weeks or monthly); a sub-release per two or three batches; no
patch releases at all; a patch after every fix (as before); 1.0.0 only at the end of phase 1, with 0.10, 0.11 … before it.

**Why:** a release is for someone who installs it. The church Mac gets one DMG before the first service, and a show saved
with a newer schema does not open on an older release, so many releases make the installed one fall behind faster.

**Reversal trigger:** after 1.0.0, when real use asks for fixes faster than milestones come.

---

## 2026-11-14 — A file changed outside: show.list only tells; the saver checks against the stamp at hand-over (FIL-05)

**Decision:** SHW-23's check on `show.list` warns once per change ("… Open Kerk to load it, or the next save keeps it
aside") and moves nothing, so Open of the open show can still load the copied file. Each save job carries the open file's
stamp (size, modified time) from when the tick handed it over; the saver keeps a file aside only when it differs from that
stamp and from the saver's own last write.

**Alternatives considered:** keeping the file aside on `show.list` (then Open of the open show could never load a copied
file, the flow decision 5 of P1-41 is for); checking against the open file as the saver sees it (a switch sets the next
show at once, so the last flush of the show being left skipped the check and overwrote a copied file; found in review).

**Reasoning:** nothing is ever lost, and the tick never stats a file.

**Reversal trigger:** the owner wants the list to keep files aside as well.

## 2026-11-14 — The review's orchestrator runs on Opus (owner)

**Decision:** `review.yml` passes `--model claude-opus-5-5` to the code-review plugin's orchestrator.

**Alternatives considered:** the action's default, Sonnet, which skipped the plugin's review agents in two of four runs on
#298 and #299 (ARV-03 then reads *not reviewed*, so the PR goes to the owner).

**Reasoning:** a review that does not run its reviewers is no review; Opus follows the command's steps more reliably. It
costs more of the owner's subscription per review.

**Reversal trigger:** the shadow PRs (ARV-16) show Opus still skipping agents, or the reviews take too much of the plan.

## 2026-11-13 — The review hands its findings to the gate as an artifact; the gate writes the lane into the PR body

**Decision:** the review job stores `findings.json` and the review round as the artifact `findings`; a push of `low` files
only copies the newest such artifact of the branch forward instead of reviewing again (ARV-04), and the round counts real
reviews (ARV-07). The `risk-gate` job puts a `Lane:` line under the PR's `## Tracking` (ARV-17). The failed checks it reads
are those failed when it runs; checks still running count as not failed, since ARB-03's required checks hold the merge.

**Alternatives considered:** a state file on a branch (a write to the repo on every PR); `check-tracking.py --summary`
printing the lane (it runs locally, before any review exists); waiting in the gate for CI to finish (the app build takes
long and a runner would sit idle).

**Reasoning:** artifacts and the PR body need no extra storage or token, and edits by `GITHUB_TOKEN` start no workflow. The review
runs with the run's own `GITHUB_TOKEN`, not the Claude App's: the App's token exchange skips any workflow that differs from
`main`'s, so a PR that changes `review.yml` would never be reviewed. Its comments come from `github-actions`.

**Reversal trigger:** artifacts expire before a PR's next push (90 days), or the gate's view of the checks lets a red PR
through once ARB-03 is on.

## 2026-11-13 — The harness reviews its own PRs and merges the safe ones; a tested rule decides, not a model (owner, IDEA-57)

**Decision:** every PR gets a review by Claude on GitHub (`claude-code-action`, the code-review plugin). A fixed script,
`scripts/risk-gate.py`, puts its findings against the impact of the changed paths and gives a lane: green merges by itself,
amber is fixed by the harness first (at most two rounds), red goes to the owner as today. Core, protocols, daemon, specs,
decisions, CLAUDE.md, CI, release scripts and hardware checklists are always red. It runs in shadow for five PRs before green
may merge (`AUTOMERGE`). Leftover minor findings become `FIX` rows that the harness may build as fix blocks without asking;
after an auto-merge of app or engine code Claude pushes the patch tag. Sub-releases and their gap review stay the owner's.
Criteria in `specs/modules/autoreview.md`, approved 2026-11-13 with all five recommendations; gate 2 in `CLAUDE.md` is amended by ARB-03, not before.

**Alternatives considered:** the owner keeps merging every PR (the handwork the owner wants gone); a model decides from its
own review (no 2026 guidance trusts that; the same input must give the same answer); Claude's managed Code Review (Team or
Enterprise plans only); letting the reviewer approve, as GitHub allows for Copilot (the author's own tool approving its work).

**Reasoning:** the owner cannot catch a defect by reading a diff (2026-10-24), so gate 2 on a docs or UI PR adds a wait and
little safety. Where a defect costs a show (output, merge, show files) the owner stays. A rule in code can be tested,
read and reverted; shadow first shows on real PRs whether it would have merged something wrong.

**Reversal trigger:** an auto-merged PR has to be reverted, or a fix follows within a week on more than one of the first
five green PRs in shadow: `AUTOMERGE` goes off and the table of ARV-05/06 is tightened before it goes on again.

## 2026-11-11 — A hidden workspace stays built and is one accessibility element (UI-81, CTR-10; owner)

**Decision:** Every workspace stays built in the ZStack; a hidden one gets `.accessibilityElement(children: .ignore)` beside
`.accessibilityHidden(true)`. On macOS `.accessibilityHidden` alone left its buttons in the tree, where an accessibility press
landed on them (IDEA-38).

**Alternatives considered:** build only the workspace on show (each window's view state moves into `UIState`, per workspace);
`.disabled` (the hidden button still takes the press and does nothing); an AppKit host per workspace, hidden as an `NSView`.

**Reasoning:** one modifier, nothing rebuilt, so UI-08's view state stays; a probe on the release app proved it.

**Reversal trigger:** a macOS release where the hidden workspace's elements show up again, or where `.ignore` hides the one on show.

## 2026-11-11 — The Fixtures window shows buttons by handle; "an edit of this app" is the next undo change (CTR-04, CTR-07)

**Decision:** The Fixtures window places each button in its handle slot (page, slot), so a gap is an empty tile; while Move
holds a fixture the whole page and one empty page more show. For UI-79 the app counts its own edit as the first `undo` delta that
follows a command it sent (not a read, Undo or Redo).

**Alternatives considered:** keep the dense list and show empty tiles only while Move is armed (the buttons would jump when
arming); an author on the `undo` delta (a wire change for one label).

**Reasoning:** PAT-14 already says the window shows fixtures by handle, and Titan has empty buttons. The undo delta carries no
author; the failure is a second press too many, or, after a selection from this app and another client's edit, one press too
few.

**Reversal trigger:** several apps on one engine edit at the same time (IDEA-34), where the delta needs an author.

## 2026-11-10 — What CTL-70 and CTL-71 refuse (CTR-01, CTR-02)

**Decision:** `control.mapping_device` refuses an empty pattern and any blank `|` alternative (`a||b`, `a|`); the
rest of CTL-22's pattern is free text. `control.deck_clear` removes only deck bindings (keys, dials, touch) of that
page: a mapping shared with MIDI or OSC keeps those, though they sit on page 1 too. A page with no deck bindings
refuses ("deck page 3 holds no keys"), as `control.unbind` refuses a key that is not bound.

**Alternatives considered:** clear every binding with that `deck_page` (it would take a MIDI mapping's whole page 1);
a clear of an empty page as a silent success.

**Reasoning:** the spec says "every binding of one page" of a deck; the deck page means nothing to a MIDI or OSC input.

**Reversal trigger:** a mapping where non-deck inputs are meant to follow the deck page.

## 2026-11-08 — The desk's strip bus stays RS485, polled, with a jam limit (HW-12, HW-37; owner)

**Decision:** Strips, panel and main controller stay on half-duplex RS485 with the main controller as the only master.
HW-37 adds what CAN would have given for free: one board stuck transmitting cannot take the bus down.

**Alternatives considered:** CAN or CAN FD (the owner's question). The RP2350 has no CAN, so each board needs an
MCP251863-class part and an SPI driver in Rust, or CAN in software on PIO next to the motor PID.

**Reasoning:** RS485 runs on the RP2350's own UART, polling gives fixed timing and detects a silent strip without extra
work (HW-31), and frames are not capped at 8 bytes. CAN's real advantage is bus-off for a jamming node, which HW-37
covers. Cost did not decide this. Whether commercial desks use CAN was not checked and played no part.

**Reversal trigger:** the HWB-03 checklist shows the polled bus too slow or a jam that HW-37 does not contain, or the
strip MCU changes to one with CAN built in.

## 2026-11-08 — The BCF2000 runs over DIN MIDI on Apple Silicon (VS1-07; owner)

**Decision:** The BCF2000 is connected with MIDI cables through a USB-MIDI interface, in global setup `S-4`. Its upper
button row (notes 16..23, Mackie's MUTE notes) is bound to the upper handle button next to the REC row (CTL-33).

**Alternatives considered:** a new USB driver (the owner's question; a raw libusb trial showed macOS refuses the OUT
endpoint, so no driver helps); the interface's USB-A host port (no traffic); a separate BCF2000 profile (more to keep
for a row nothing else uses).

**Reasoning:** measured on the owner's M4 Mac: USB from the BCF works, USB to it does not, while DIN works both ways.

**Reversal trigger:** a macOS update or another Mac on which the BCF's USB output works.

## 2026-11-08 — The USB-MIDI box gets the real motorised faders (HWB-01; owner)

**Decision:** The box's two faders are the desk's own Bourns PSM01-082A-103B2 motorised faders on an Adafruit TB6612FNG
driver, with touch sense on their touch track; the parts come from DigiKey (one order, about €100 excl. VAT), the
Cherry switches from Amazon.nl: the MX Experience Box (10 different ones, among them MX2A Honey) to choose the feel before the desk's ~100 are bought (no distributor carries them, Cherry's own shop charges about €11 shipping).

**Alternatives considered:** plain 100 mm faders for the box and motors only on the strip PCB (HWB-02); RS (no Pico 2,
no motor driver).

**Reasoning:** the owner wants to test with the final parts; motor, touch and stall (HW-16, 17) are then proven on the
bench before the strip PCB is drawn.

**Reversal trigger:** the PSM or TB6612 misbehaves on the bench, so the strip needs another motor part or driver.

## 2026-11-08 — Live values reach the screen without SwiftUI

**Decision:** A value that changes many times a second (output stripes, fader levels, cue progress, clocks, the
cursor blink) is drawn by a small AppKit view on its own layer that follows a Combine subject from `EngineClient`;
SwiftUI redraws a zone only when something else in it changes (UI-71).

**Alternatives considered:** finer-grained SwiftUI observation (UI-69, done: 62 % → 37 %), a lower redraw rate,
splitting the window into several hosting views (measured: no gain).

**Reasoning:** Instruments showed any SwiftUI update in the main window costs about 10 ms in AttributeGraph,
whatever its size (SNP-04); a layer update costs almost nothing. With the layers: idle 1.9 %, one breathing fader 4.6 %.

**Reversal trigger:** a SwiftUI release that makes small updates cheap in a large window, measured with `scripts/app-cpu.sh`.


## 2026-11-08 — The app has a CPU budget

**Decision:** On the owner's Mac the release app stays at or under 5 % CPU idle and 15 % with the daemon's `--demo`
(one breathing fader), measured by `scripts/app-cpu.sh` (UI-70). An app PR that touches `EngineClient` or a view that
watches it puts the script's line in its description.

**Alternatives considered:** no budget, profile when it feels slow (how 100 % went unnoticed for a release).

**Reasoning:** a lighting desk that lags while the rig moves is not show-proof; the owner called 64 % unacceptable.

**Reversal trigger:** the measurement proves too noisy to gate on, or a bigger rig needs a different load.

## 2026-11-07 — The wheels are Bourns EM14 optical encoders (HW-07, HWB-01; owner)

**Decision:** The desk's smooth wheels use the Bourns EM14 optical encoder with 64 PPR and no detent (about €28 each, four for about €110); the USB-MIDI box gets one of them. Its 5 V outputs reach the RP2350 through a resistor divider.

**Alternatives considered:** Bourns ENA1J (about €45, too expensive); LPD3806-600BM (a motor-shaft encoder, 38 mm, no manufacturer datasheet); Bourns EMS22Q magnetic (€35–50); a smooth mechanical PEC11R (about €2, wears); an AS5600/AS5601 magnet under a knob of our own design.

**Reasoning:** The cheapest panel-mount optical encoder with a datasheet; the owner keeps quality on wheels and motor faders and accepts this price.

**Reversal trigger:** the EM14 feels wrong in the box run, or a cheaper optical panel encoder with a datasheet turns up.

---

## 2026-11-06 — The remote's login is a screen on the rail, not a Settings window (RMB-03)

**Decision:** RMT-15's *Settings › Remote* is the **Remote** screen on the rail, beside Output and Control.

**Alternatives considered:** a macOS Settings window (⌘,) with a Remote tab.

**Reasoning:** the app has no Settings window; network and device set-up already live as screens on the rail, and
console mode hides the menu bar a Settings window would hang from.

**Reversal trigger:** a Settings window for other preferences; the remote then moves into it.

---

## 2026-11-06 — A phone page on its own LAN port, and parking that keeps everything (IDEA-42, IDEA-43; owner)

**Decision:** the daemon serves a patch page on a second port (7320) on every interface, off until a login is set in
the console; plain HTTP, a salted hash in `state.json`, a token per phone, only patch and highlight commands. The app's
port stays loopback only with `Origin` refused (IPC-01, IPC-02). A parked fixture is off the output and skipped live,
and stays in its groups, palettes and cues for Unpark (`remote.md`, PAT-29..36).

**Alternatives considered:** opening the app's own port to the network; HTTPS with a self-signed certificate; taking a
parked fixture out of its groups.

**Reasoning:** the app's port speaks the whole contract and must not reach the Wi-Fi; a second listener with an allow-list
keeps the phone to what it needs, and IDEA-06 grows on it. A self-signed certificate makes every phone warn. Titan's Park
keeps all programming; skipping live gives the owner's "out of the group" without losing anything on Unpark.

**Reversal trigger:** the page is used on networks strangers share (then HTTPS); an operator who expects a parked fixture
gone from a group for good.

---

## 2026-11-05 — ⌘? opens the manual through the app's key handler, not its menu item (HLP-02 run)

**Decision:** `MacKeys.handle` opens the manual on ⌘? (⌘ ⇧ and the `?` key), as it does ⌘Z; the menu item keeps its shortcut.

**Alternatives considered:** only the menu item's shortcut, as SwiftUI offers it; another shortcut.

**Reasoning:** in the run macOS took the item's ⌘? for its own Help search field, and in console mode, with the menu bar hidden, nothing showed at all. The key handler sees the chord first.

**Reversal trigger:** a macOS version where the menu item's ⌘? reaches the app, or the key handler blocks the Help search someone wants.

---

## 2026-11-05 — The church stays on Lightkey for now; the handoff is checked against the backlog (owner)

**Decision:** The service of 2026-11-08 runs on Lightkey. The first service on CMDMX (VS4-03) has no date yet; the owner picks a Sunday, and the church Mac gets the DMG outside a service week. The earlier hold of the church Mac on an older release was only for that service and falls with it. `STATE.md` becomes one screen without history, and CI compares it with `BACKLOG.md` (TRK-01..03); sessions and a local dashboard read the state from `main` (TRK-04..08).

**Alternatives considered:** the service on CMDMX on 2026-11-08, with the install and the programming in its own week; rewriting `STATE.md` by hand again without a check; the dashboard as a hosted artifact.

**Reasoning:** the install, the programming and the fallback rehearsal were all still open three days before the service. `STATE.md` had grown into a log because only a sentence in `CLAUDE.md` said it should not, and a session on a lagging checkout read an old state. A check that fails is what kept README's status honest; the same rule works here. A local page reads `main` directly, so it cannot lag.

**Reversal trigger:** the check blocks PRs for wording rather than for drift, or the owner stops using the dashboard.

---

## 2026-11-04 — Batch B: As In without changing a show, Update does not touch palettes by itself (IDEA-35 B, P1-29; owner)

**Decision:** The batch takes K6, K11, I6 and IDEA-36; Blind and Edit go apart (P1-31). As In is the default for new cues, while an existing fade out that differs from its fade in stays a number. Off and On are in. Update's softkeys start with playbacks ticked and palettes unticked. All five as recommended; `cuelists.md`, owner decisions.

**Alternatives considered:** Blind in the batch; a stored 0 becoming As In on load; Off and On later; palettes ticked too.

**Reasoning:** a show must keep its output when opened, and a palette reaches every cue that uses it, so that takes a deliberate tick. Titan's Blind page was not found, and it is the largest item.

**Reversal trigger:** the gap review of 0.5.0 finds old cues snapping as a daily annoyance, or a Titan showing palettes ticked by default.

## 2026-11-04 — A small patch before batch B (owner)

**Decision:** K1 (a plain dimmer in the library), K2's hint and manual line, and IDEA-40 go out as patch 0.4.1 before the spec of batch B (P1-30); the rest of the third review's order stays as proposed, subject to the owner's approval of the batches. As a patch it has no gap review (REL-26). Spec approved 2026-11-04: Keys stays off by default (a stray key cannot reach a running show), the dimmer has 8-bit and 16-bit modes, and UI-50 clears only what the app itself said.

**Alternatives considered:** straight to batch B, with these points in E, J and F.

**Reasoning:** they cost anyone new the first ten minutes, and they are small.

**Reversal trigger:** a build turns out larger than its size; then what is left goes back to its batch.

---

## 2026-11-03 — Batch H: an armed function has the console's attention, Esc goes one level up (IDEA-35 H, P1-27; owner)

**Decision:** with Record or a function armed, a tap does what that function does on that target or is refused with a message, and never the normal action; Flash and Swop on a strip pick the target and change nothing on stage (UI-42, 43). `Group n` and `Palette n` with Enter act as a tap (UI-46). Esc goes one level up on every screen whatever Keys says, and opening a screen disarms (UI-44, 45). A delete says what it touches, counted in the daemon (UI-47, IPC-54); empty groups and cues stay. Lock is also a status bar button and ⌘L (UI-48). Arming stays view state in the app, so surfaces are unchanged.

**Alternatives considered:** Flash and Swop dead with a message, or live; refusing on every cue row, or fixture actions on the tile; Esc that only disarms; removing empty groups and cues; a surface lock key with a saved code now; the counts in the snapshot (sent on every change for a rare question); arming in the daemon (a large move for one batch, J4 may need it).

**Reasoning:** Titan makes Select the target of a function and Exit one level up; the same answer everywhere is what the review asked. A delete removes no more than was asked, and a list keeps its numbers. Where Titan is silent or differs, the reason is in the criterion.

**Reversal trigger:** an operator misses a Flash because a function was armed; the 0.4.0 gap review finds Esc leaving a screen by surprise.

---

## 2026-11-02 — An effect palette as the console records it gives no PAT-28 warning

**Decision:** PAT-28 warns about a palette effect only when the entry has the fixture as a member. An entry without members, which is what recording a palette stores (FX-22), counts like a global value and says nothing. Only an entry with members from a show file warns. Values, per fixture and by type, warn as specified.

**Alternatives considered:** warn for a memberless entry on an attribute the fixture loses, which names every effect palette on that attribute even when it was never applied to this fixture.

**Reasoning:** a memberless entry is meant for any target that has the attribute, the reason PAT-28 gives for silence on a global value. Applying it to a fixture without the attribute already skips that fixture (FX-14). Open for the owner to overturn in the DEF-05 review.

**Reversal trigger:** the owner wants a warning for effect palettes; it is one more source in `palette_mode_warnings`.

---

## 2026-11-02 — A mouse still down after the unlock may bring a Flash back (owner)

**Decision:** when the cover has ended a Flash or Swop held with the mouse and the mouse is still down after the unlock, the key can come on again (seen 0.3 s after the unlock, with the mouse moving); letting go ends it. Left as is.

**Alternatives considered:** keep it off until a new press (more code in `HoldKey`, days before a service run).

**Reasoning:** the key is held, so it being on is what the hand says, and letting go always ends it. Getting there takes typing the code with the mouse held, or a second client unlocking.

**Reversal trigger:** an operator is surprised by it on stage.

---

## 2026-11-02 — A build can hold more than one task (owner)

**Decision:** a session, branch and PR hold one build instead of one task: at most three tasks that are one behaviour, depend on each other or change the same code, at most one of them M. The main session proposes the builds with the spec; each task keeps its own subagent, brief, commit and review (`CLAUDE.md`, *Builds*). This amends "one PR per task" (2026-10-16) and the one-feature-per-session habit. Batch A2 is the first: DEF-01 + DEF-02, DEF-03, DEF-04 + DEF-05, in the approved order.

**Alternatives considered:** keep one task per PR (slower, and related tasks are reviewed apart); one build per batch (a diff across daemon, app and core that cannot be reverted in parts); a CI check on bundle size (judgement, not arithmetic, so a written rule first).

**Reasoning:** the owner wants a somewhat faster flow with quality kept. Lighter models build, so what stays small is the brief per task, not the PR.

**Reversal trigger:** a bundled PR where a defect slipped through review because of its size, or where one task had to be reverted and could not be alone.

---

## 2026-11-02 — Batch A2: what is held survives the lock, a failing engine never stops being retried (IDEA-35 A2, P1-26; approved by owner)

**Decision:** a Flash, Swop or momentary DBO held when the lock comes stays, and its release passes the lock (IPC-53). An effect member on a mode without the entry's attributes leaves the entry, with a warning (PAT-27); palettes keep their values and warn (PAT-28). The restart line goes at the first command from the app (REL-27). A failing engine is retried with a backoff up to 30 s, without end (REL-28).

**Alternatives considered:** the lock ends every hold; the hold lasts until the unlock; effect members stay and warn; a timer or a click for the restart line; stopping after n tries with a Retry button. The reasons per question are in `ipc.md`, `patch.md` and `release.md`, *Owner decision(s)*.

**Reasoning:** locking must not change the stage and nothing may stick; values and effects of a cue must not disagree; a show-proof console keeps trying while it is open.

**Reversal trigger:** a run where a release through the lock does something an operator did not mean, or where the 30 s retry harms.

---

## 2026-11-01 — The system-sleep assertion lives in the daemon (IDEA-35 A1; approved by owner)

**Decision:** the daemon holds `PreventUserIdleSystemSleep` for its whole life (OUT-38). The app only keeps the display awake, in console mode (UI-35).

**Alternatives considered:** the app holds both (an app crash would let the Mac sleep while the daemon, which outlives it, keeps the show); a `caffeinate -w` child (no FFI, but one more process and the assertion does not carry the daemon's name); a setting (nothing to choose: a console that may sleep during a show is no console).

**Reasoning:** what sends must keep the machine on, and only the daemon has I/O (`CLAUDE.md`). macOS drops the assertion with the process, so it cannot leak. The daemon already uses small `unsafe` blocks to reach macOS.

**Reversal trigger:** a Mac where the assertion fails or harms; the Linux desk (IDEA-30) gets its own answer.

---

## 2026-11-02 — What a sub-release is, and a gap review after each (owner)

**Decision:** a sub-release (`0.x.0`) is a finished batch that changes what an operator can do or how they work. The amount of code or PRs does not count. Everything else is a patch (`0.x.y`) without a review. After each sub-release comes a gap review from a new angle, with the app running as well as the code read; an angle that gives no daily points any more is dropped. For IDEA-35: A2 is a patch on 0.3, H is 0.4.0, B is 0.5.0, then one per batch unless a batch is too small.

**Alternatives considered:** a review at every release; sub-releases by amount of work or by date.

**Reasoning:** a review costs about 400,000 tokens of agents, and a review finds what it is aimed at, so repeating one adds little. The group gap came from real use, which reading code does not replace.

**Reversal trigger:** the reviews stop finding daily points, or the cost outweighs what they find.

## 2026-11-01 — Hardware moves from phase 3 to phase 10; multi-user support in phase 3 (owner)

**Decision:** the hardware phase (IDEA-23, IDEA-30) is now phase 10, which leaves phases up to 9 for other work. Only the number changes: it stays the parallel track of 2026-10-25, so `## Phase 3 track — hardware` in that entry is now `## Phase 10 track — hardware`. Phase 3 now holds multi-user support (IDEA-34) and the timeline (IDEA-05).

**Alternatives considered:** keep hardware at phase 3 and number new phases after it.

**Reasoning:** the owner wants room for phases with other work below 10. A phase number is not an order: hardware keeps running beside phase 1 (owner, 2026-11-01).

**Reversal trigger:** none expected.

## 2026-11-01 — Group handle actions: a mastered group is not deleted, Move takes masters along (P1-24)

**Decision:** Delete of a group that a group master uses is refused with a warning naming the
master (PRG-86); Move takes the group masters to the new number (PRG-88); Copy keeps the legend
(PRG-87). A group's number stays its cell, so Move is the renumber.

**Alternatives considered:** delete the group and leave the master mastering nothing (GRM-02; a
Scale master below full would let its fixtures jump up); delete the master with the group;
Titan's unassigned groups in a show library.

**Reasoning:** show-proof: no group action changes the stage; the same reference rules as palettes.

**Reversal trigger:** the owner wants to delete mastered groups in one step often enough to need it.

---

## 2026-10-31 — macOS CI and release jobs run on `macos-15` (VS8-11)

**Decision:** the `app` CI job and the release DMG job move from `macos-14` (retired by GitHub on
2026-11-02, with brownouts before) to `macos-15`, on its default Xcode (16.4, Swift 6.1.2). No
toolchain or Xcode is pinned: `Package.swift` stays at tools-version 5.9, so the app still compiles
in the Swift 5 language mode; the lowest Swift that must build the app moves from 5.10 to 6.1.

**Alternatives considered:** `macos-latest` (moves under us without a PR); pinning an Xcode with
`xcode-select` (nothing needs it yet).

**Reasoning:** the smallest change that keeps every PR and release building after 2026-11-02.

**Reversal trigger:** `macos-15` is announced for retirement, or the app needs a newer Swift than its default.

---

## 2026-10-30 — Cue fixture order is tapped in a grid inside the Times tab (SEL-06)

**Decision:** UI-34's "the Fixtures window shows each item's step number" is built as a grid of the
cue's own items, drawn with the Fixtures window's cells, inside Playback Options ▸ Times. Besides
Auto increment there is a **Next step** button, so with Auto increment off the shared step can move on.

**Alternatives considered:** close the Options screen and put the real Fixtures window in an
order mode (it is hidden behind the screen, and may not be in the current workspace).

**Reasoning:** the screen replaces the window grid; the cue's items only (hard in the cue) are
exactly what `cue.order` accepts, so nothing can be tapped that the engine would refuse.

**Reversal trigger:** the owner wants it in the Fixtures window itself (SEL-07 run).

## 2026-10-29 — Selection orders: order and grid, one set of positions (P2-02)

**Decision:** Order tools (Reverse, Shuffle, Sort, Revert) permute the selection; a grid (wings,
groups, blocks, flip) gives shared positions with the FX generator's own function (FX-07). Next/Prev,
Fan, new effects and palette and cue overlap read the same positions. All ends a stage and keeps the
grid; a group stores its grid; a cue stores each item's position (`programmer.md` PRG-71..84).

**Alternatives considered:** Onyx-style stepping modes only (no stored order); a separate Fan/FX
toggle (Onyx); a MAtricks pool (grandMA3, later).

**Reasoning:** Titan keeps the recorded order in groups and cues; one position function means a stage,
a fan and an effect over the same selection always agree, and costs one function in core.

**Reversal trigger:** operators find All keeping the grid surprising in the home run (SEL-07).

## 2026-10-29 — A timed Clear fades an effect's part, not only its size (FXB-02)

**Decision:** FX-19's "fades every entry's size to 0" is built as: the effect's contribution fades linearly, output = base + (effect − base) · (1 − p), then the entry goes. For relative and colour effects this is exactly size → 0; for an absolute dimmer effect size → 0 would jump to `top` first.

**Alternatives considered:** literal size → 0 (an absolute Dimmer chase would go to full, then drop).

**Reasoning:** FX-19's intent: an effect never stops with a jump from Clear.

**Reversal trigger:** the owner wants the literal size fade.

## 2026-10-29 — Effects are entries (shape + parameters + members) on a built-in shape library (P2-01)

**Decision:** an effect is an entry owned by the programmer, a cue or a palette: a built-in shape (waves, Pan/Tilt paths, colour shapes), its parameters and its ordered members; effect palettes hold entries without members and are applied to the selection. Relative by default, absolute for dimmer waves and colour shapes; one effect per attribute; the playback's *m* scales the size; an effect clock advanced from tick timestamps with the chase speed sources. See ADR-011 (amends ADR-007 decision 2), `effects.md` FX-01..44.

**Alternatives considered:** per-fixture inline copies (ADR-007's field); one global FX table (ONYX); layered effects (Titan, grandMA3 phasers); user key-frame shapes now; multiplicative dimmer effects.

**Reasoning:** start from a result with good defaults and three big controls (Titan's speed, not ONYX's parameter page); spread needs the member order in one place; sharing only where the operator asks for it (effect palettes).

**Reversal trigger:** operators in the owner's runs keep wanting two effects on one attribute, or their own waveforms.

## 2026-10-28 — Gel numbers use LEE's published tungsten x, y; the full table waits for LEE's permission (P1-23)

**Decision:** a gel number sets the target colour to the CIE x, y LEE publishes for the filter on a 3200 K tungsten source, converted to linear BT.2020 (PRG-67..70). Palettes store only the colour; the gel is read back from it. LEE's full table ships only with LEE/Panavision's written permission (VS2-50); until then tests use a few rows and no table ships.

**Alternatives considered:** computing chromaticity from the spectral curves (only 405–700 nm on the pages, and LEE's own x, y are from its full measurement); D65 or daylight as the source (the gel on the fixture's white, but L201 then reads deep blue, not the daylight white techs know); shipping LEE's values without asking (copyright Panavision, database right); a starter set before LEE answers (owner: wait).

**Reasoning:** the numbers mean the colour on a theatre lamp (ETC Eos and Hog do the same); LEE's values need no spectral maths; the CT gels then agree with PRG-66's steps.

**Reversal trigger:** LEE refuses (then a user-supplied gel file), or operators expect gels as on daylight/LED white (then a source setting with LEE's Source C x, y).

## 2026-10-28 — Demo profiles are keyed `<manufacturer>/<model>` (VS2-47)

**Decision:** the Demo show patches each profile under `<manufacturer>/<model>` (`Demo/RGBW Par`, `Demo/Dimmer`, …), the key `profile.save` installs under (IPC-14 amended). This replaces the short keys (`rgbw`, `dimmer`) from the VS2-07 run; fixture buttons already show only the model part.

**Alternatives considered:** let the editor send the fixture's own key with `profile.save` (wire change to IPC-38 for a Demo-only problem).

**Reasoning:** one rule for every key in every show; no wire change.

**Reversal trigger:** shows need keys that differ from their profile's manufacturer/model (then IPC-38 takes the key).

## 2026-10-28 — The profile editor asks the engine for emitter defaults and the gamut check (VS2-46)

**Decision:** LIB-37's default CIE per emitter name and whether a CIE point can auto-mix come from a stateless daemon query, `profile.emitter {name, cie?}`, answered to the asking client without the tick (IPC-46 amended). The app fills the defaults once when Auto-mix is switched on and shows the engine's status line.

**Alternatives considered:** the name table and the gamut test in Swift; putting defaults in the `patch.profile` reply (stale once a CIE is typed).

**Reasoning:** the app holds no lighting logic (ARCHITECTURE); one query covers both the defaults and a typed CIE.

**Reversal trigger:** the editor needs the whole profile checked live (then a `profile.check` dry run of LIB-02 replaces it).

## 2026-10-28 — Extra emitters may be mixed automatically, opt-in per fixture type (owner, IDEA-32; ADR-010)

**Decision:** automatic mixing of White, Warm White, Amber, Lime, … from the target colour comes ahead of calibration: opt-in per mode, default off; the direct emitter wheels stay live and add on top; an emitter's colour comes from GDTF `cie`, else a name-based default, editable in the profile editor. Colour temperature becomes a Kelvin view with CTO/CTB steps on the target colour; LEE numbers stay in IDEA-02. Method and criteria in ADR-010 (P1-22, approved 2026-10-28 with its four questions as proposed: direct adds on top, profile order, 1800–10000 K, Kelvin for every colour fixture).

**Alternatives considered:** wait for calibration (ADR-005 as written); a full least-squares solve; maximum-brightness mixing.

**Reasoning:** whites and ambers by hand cost four wheels per look; the nominal model plus an output factor per emitter is predictable and changes no stored colour.

**Reversal trigger:** auto-mixed fixtures visibly mismatch the RGB-only pars and the output factor cannot fix it (pull IDEA-03 forward).

## 2026-10-28 — Notarisation waits for the Apple Developer membership; tags build ad hoc until then (owner, VS8-09)

**Decision:** the owner does not join the Apple Developer Program yet (99 USD a year). A tag without the signing secrets builds an ad hoc release with a warning instead of failing (REL-20 amended); the install texts on the page, in the release notes and in the manual stay the not-notarised steps until the first notarised tag, whose PR changes them (REL-22 amended, VS8-10). The VS8-08 code stays: setting the five secrets switches notarisation on.

**Alternatives considered:** keep failing tags without secrets (no release possible until the owner joins); drop the notarisation code until then.

**Reasoning:** the church Mac must keep getting new versions now; the install text must match the DMG it sits next to; the built code costs nothing while it is off.

**Reversal trigger:** the owner joins and sets the secrets (VS8-10 restores the failure on a tag without secrets), or the site is to be announced (DECISIONS 2026-10-27 *own website*: notarisation comes first).

## 2026-10-28 — Notarise app and DMG with a Developer ID, no entitlements (owner, VS8-08)

**Decision:** releases are signed with a Developer ID under the hardened runtime with no entitlements and outside the sandbox (REL-17/18); `make-dmg.sh` notarises and staples the app and then the DMG (REL-19); the signing secrets live in repo secrets and a tag without them fails (REL-20); `workflow_dispatch` without them still builds ad hoc with a warning. The first notarised tag is the next one after the build task; the site is announced after it. Enrol as Colourmotion if it is a registered business, else as an individual. This reverses the 2026-10-27 *not notarised* decision, whose trigger (the website) is reached.

**Alternatives considered:** staple only the DMG (needs internet on first open); notarise in `release.yml` steps (the app must be stapled before the DMG exists); network and serial entitlements (none exist outside the sandbox); failing `workflow_dispatch` without secrets.

**Reasoning:** the church Mac must open a new version offline; one script keeps local and CI builds the same; an empty entitlement set is the smallest surface to notarise.

**Reversal trigger:** a gate-3 run shows a hardened-runtime denial (then add only that entitlement), or Apple's notary service is too slow for a release on a Sunday morning.

## 2026-10-28 — The website ships before the logo and the domain: a placeholder mark and github.io first (owner, VS8-03)

**Decision:** VS8-03 no longer waits for VS8-02 or the domain name. The site uses a placeholder lockup and favicon, clearly marked, in `subprojects/website/brand/` under the BRD-21/23 file names; VS8-02 replaces those files and no page changes. Until the owner names the domain the site is served at `https://aottens.github.io/CMDMX/`; the domain is then one line in `subprojects/website/CNAME` plus the Pages and DNS settings (WEB-20, `tests/hardware/website.md`).

**Alternatives considered:** keep VS8-03 blocked on the logo (the owner has not found it yet) and on the domain.

**Reasoning:** the real Colourmotion logo comes later (owner, 2026-10-28); the build, the release hook and the download block do not depend on it, and all pages use relative links, so the move to an own domain changes no page.

**Reversal trigger:** the placeholder is still there when the site is announced (VS8-08), or the own domain needs more than the CNAME line.

## 2026-10-27 — CMDMX gets its own website and domain; it goes live as a preview before notarisation (owner, P1-21)

**Decision:** the rename (`brand.md`) keeps the bundle id and moves the data folders once; the GitHub repo becomes `Aottens/CMDMX`, the local folder keeps its name. The website (`website.md`) is static on GitHub Pages under an own domain, rebuilt after every release so it always offers the latest DMG, with the manual of that release (mdBook). It may go live as a preview with the DMG not notarised; notarisation (VS8-08) comes before the site is announced. No price on the site until IDEA-21. English only for now.

**Alternatives considered:** github.io address first; notarise before the site goes live; a JavaScript widget that asks GitHub for the latest release at view time; a site framework (Astro, Jekyll).

**Reasoning:** baking the release in at build time needs no JavaScript and no API limits; mdBook is one binary with search and a print page; keeping the bundle id keeps the macOS permissions on the church Mac.

**Reversal trigger:** the site is announced before VS8-08 is done, or the manual outgrows mdBook (versions side by side, translations).

## 2026-10-27 — The installed app starts and stops its own engine; Quit stops output (owner, VS4-07)

**Decision:** the DMG's app carries the daemon and starts it at launch (REL-10); ⌘Q stops it after it has written the show (REL-13, REL-14). If the app crashes the daemon keeps output and the next launch adopts it (REL-11). Builds are universal; the version comes only from the `v*` tag (REL-01). First tag `v0.1.0`.

**Alternatives considered:** a daemon that keeps running after Quit with a separate *Stop engine* item; a launchd agent; Apple Silicon-only builds.

**Reasoning:** the Lightkey fallback needs the Eurolite free, and nobody at the church should need Terminal; a universal build makes the church Mac's chip irrelevant.

**Reversal trigger:** an operator needs output to survive a deliberate Quit (e.g. a second UI on another Mac): then add a keep-running choice.

## 2026-10-27 — The church Mac runs ColourmotionDMX from a versioned DMG, not notarised yet (owner, VS4-01)

**Decision:** on Sunday ColourmotionDMX runs on the church Mac beside Lightkey (fallback: stop the daemon, start Lightkey). It gets there as a DMG with a version number, built by GitHub (VS4-07). The DMG is not notarised for now: the first open on the church Mac is right-click › Open once.

**Alternatives considered:** the owner's Mac with the Eurolite moved over USB on fallback; building from source on the church Mac; notarising now (Apple Developer account).

**Reasoning:** the fallback is quickest when both programs sit on one Mac; the owner wants plain DMGs with versions, not a build tree on the church Mac; one right-click is acceptable until there are other users.

**Reversal trigger:** the DMG goes to anyone besides the owner (website, IDEA-20) or Gatekeeper stops allowing the right-click open: then notarise.

## 2026-10-27 — GDTF import: file in, user profile out; `gdtf` crate in core, bytes in (owner, P1-12)

**Decision:** a `.gdtf` file is imported once by Import GDTF… and saved as a user profile (LIB-34); importing a model that already is a user profile replaces it. `cmdmx-core::library::gdtf` parses with the `gdtf` crate (MIT) and takes the archive's bytes, read as a zip in memory, which amends ADR-006 decision 4 ("strings in") for GDTF only; core gains `gdtf`, `zip`, `uuid` and a second `quick-xml` version. Emitter chromaticity (`cie`) is stored now for IDEA-03. Tests use GDTF files written for this project plus the crate's MIT test file; a manufacturer file is committed only if its licence allows.

**Alternatives considered:** a GDTF folder indexed like the QLC+ set and converted on pick (a third library source); refusing an import over an existing user profile; our own GDTF parser on `quick-xml`.

**Reasoning:** ADR-006 converts every format once into the own model; the crate follows the GDTF 1.2 spec closely, which is less risk than a parser of our own; emitter colours are why GDTF is in phase 1.

**Reversal trigger:** the crate fails on real manufacturer files or stops being maintained; then parse `description.xml` ourselves as the QLC+ importer does.

## 2026-10-26 — Protocol v1: items on the wire, the show keeps strings (VS2-33)

**Decision:** on the IPC wire a whole-fixture item stays a JSON integer and a cell is a string `"901.2"` (IPC-42), so every whole-fixture message reads as before; the show file keeps writing every item as a string (schema 7). The core gets a serde helper for the wire form and `Item`'s own `Serialize` stays the show's. IPC-42's "sub-selection" is the existing `targets` key, not a new key; `contents` entries, `cue.view` fixtures and `located` keys carry items too. `v` goes to 1 for every message; the app's `protocolVersion` goes to 1 in the same PR.

**Alternatives considered:** strings everywhere on the wire (a needless change to every whole-fixture message); a `cell` field next to each `fixture` (two keys for one item, and lists of objects instead of ids).

**Reasoning:** IPC-42 asks for integer-or-string; keeping the two encodings apart lets the show schema and the protocol move independently.

**Reversal trigger:** a remote client that cannot cope with mixed-type arrays.

## 2026-10-25 — Box firmware details: palette in blocks of 8, end-snap, settled position per connection (HWB-01)

**Decision:** the HW-20 feedback palette has 16 colours, one per block of 8 velocities (0–7 off, 120–127 white; `wire-map.md`). A fader value within the deadband of an end stop snaps to 0 or 16383, so full travel is reachable before HW-15 calibration exists. HW-18 is read as: no value until the fader has settled, then its settled position once, again on every new USB connection, so a new host learns where the faders are. Prototypes use the pid.codes test PID `0x1209:0x0001`. The firmware workspace gets its own CI job (host tests and an RP2350 build).

**Alternatives considered:** a hue wheel over 1–126 (no named colours to set); sending nothing until the fader moves (the host would not know the position after a reconnect).

**Reasoning:** named colours at fixed velocities are easy to set as `on_value`; the settled position per connection matches what a motor strip does at boot.

**Reversal trigger:** the `CMDMX Desk` profile (HW-21) needs more colours or a brightness per key.

---

## 2026-10-25 — The reference desk: Tiger Touch II size, one screen, Linux compute (owner, HW-01)

**Decision:** the open-hardware reference desk is a Tiger Touch II-size console with one 15.6" PCAP touch screen, 10 motorised playback faders (two keys each), 10 plain preset faders (one key), a plain grand master, four optical wheels and a keypad, four isolated DMX ports on an own ENTTEC-Pro-compatible board and the rest on Art-Net/sACN. Its compute is Linux on an N100-class mini-PC; development and proofs of concept run on the Mac, and the cross-platform UI is IDEA-30 (phase 3, after the surface). The surface is smart two-fader strips (own RP2350, RS485) behind one USB-MIDI main controller; firmware in Rust. Hardware licence CERN-OHL-S v2, build guide CC BY-SA 4.0. Quality before price. All in `specs/modules/hardware.md`.

**Alternatives considered:** Quartz size (compact, 12" screen) or Sapphire Touch (two screens, 45 faders); Mac mini as the reference with a paid touch driver (UPDD), or without touch; plain faders everywhere; AS5600 magnetic wheels; CERN-OHL-W.

**Reasoning:** macOS has no native touch support and a desk without touch is not acceptable; Linux touch is native. The DMX board and USB-MIDI surface reuse OUT-31 and CTL, so the engine does not change. Professional parts (motor faders, optical encoders, isolated DMX) because the owner wants pro quality.

**Reversal trigger:** the cross-platform UI (IDEA-30) turns out not to be feasible, or a touch driver for macOS becomes free and native.

## 2026-10-25 — Cell values stored by item, show schema 7 (VS2-32)

**Decision:** an item is written as a string, `"901"` for a whole fixture and `"901.2"` for a cell, both as a map key (cue values, palette per-fixture values, programmer contents) and in a list (groups). A whole fixture's key is byte-identical to the old fixture-id key, so cue and palette keys need no migration; groups become `{id, items}` (schema 7, migration 6 → 7 turns `fixtures: [901]` into `items: ["901"]`). A palette's shared value for a type's cell lives in a separate optional `shared_cells` (`type → cell → attribute → value`), because profile keys may contain dots (`"Acme/Wash 2.0"`).
**Alternatives:** keys like `"<type>.2"` inside `shared`; numbers for whole fixtures and strings for cells in group lists; cells in side maps next to the fixture-keyed ones (the VS2-30/31 stopgap).
**Why:** one key type everywhere removes the twin maps; strings keep JSON map keys and list entries the same shape; a separate field cannot be misread.
**Reversal trigger:** none expected.

## 2026-10-25 — Phase 3 (hardware) runs as a parallel track beside phase 1 (owner)

**Decision:** the open-hardware desk (IDEA-23, phase 3) starts now as a parallel track instead of after phase 1. It lives in `subprojects/hardware/` with its own `STATE.md`, spec `specs/modules/hardware.md` (`HW-nn` criteria) and the `## Phase 3 track — hardware` section of `BACKLOG.md`. Its only contract with the software is the general control layer (CTL): the surface is a USB-MIDI (later possibly HID) device mapped like any other controller. Hardware tasks run in their own sessions and PRs, never touch `subprojects/engine` or `subprojects/app`, and never move a phase-1 task. A hardware need that would change the software becomes an IDEA or a backlog row for the software, not a change in a hardware PR. First task HW-01: the owner answers the open questions of `docs/research/hardware-desk.md` and approves `hardware.md`.

**Alternatives considered:** wait until phase 1 is done; build the surface inside the engine tracks.

**Reasoning:** the CTL layer already decouples the surface, so firmware can be tested against today's app through Learn, and long lead items (PCB rounds, parts, case drawings) no longer wait for the software.

**Reversal trigger:** hardware work delays a phase-1 task, or the surface needs an engine change before phase 1 is done.

## 2026-10-25 — Cells in the merge: the virtual cell Dimmer and per-item Off/Locate (VS2-31)

**Decision:** the virtual cell Dimmer is full until a cell value proposes it; a fixture's Dimmer is the master and does not count as a value for it, and the Grand Master and group masters act on the master only. In the programmer a cell's entry (value, else located) beats the fixture's; Off and Locate act on the items they target only. Cell values stay in the programmer until VS2-32 stores them (PRG-47, 51 refined).

**Alternatives considered:** the fixture Dimmer as the cell Dimmer's fallback (squares the level under a master); HTP-nobody-is-0 for the cell Dimmer (every existing show would go dark on cell fixtures); Off on a fixture also clearing its cells.

**Reasoning:** output of every show without cell values stays byte-identical, a cell is never mastered twice, and each item behaves through its own attributes as PRG-47 says.

**Reversal trigger:** the owner expects Off or Locate on a whole fixture to reset its cells as well.

## 2026-10-25 — Busy check with a second daemon stands; BCF2000 run postponed (owner)

**Decision:** the Stream Deck `Busy` line (CTL-44) counts as passed with a second daemon holding the deck; the Elgato app is not installed, so its own line is waived and VS7-07 is done. The BCF2000 run (VS1-07) waits until the owner finds the controller; it stays `gate3`. Order of work: VS2-35..36 (Fan), then VS2-31..34 (cells); the church service (VS4-03) the Sunday after.

**Alternatives considered:** install the Elgato app only for this check.

**Reasoning:** another program holding the HID device is the case the line tests; which program does not matter to the daemon.

**Reversal trigger:** a user reports the Elgato app is not detected as Busy.

## 2026-10-25 — Deck keys: level on top, a lock on fixed keys, levels only shown (VS7-07 run, owner)

**Decision:** a key image has one bar, on top: the level fills it in the halo colour (white without a halo), the rest is the halo at 25 %; nothing along the bottom. A key whose action does not follow the console page (`<page>.<slot>`, `playback <id>`) shows a lock, on the deck and on screen. A continuous action (`gm`, `fader`, `playback <id> level`) on a key only shows its level; a press sends nothing. The app sets a deck's page (`control.deck {page}`), and `control.binding`/`unbind` pick a key's binding by deck page (CTL-46, 47, 50, 57, 58, 67 amended).

**Alternatives considered:** level bar on top and halo bar at the bottom; GM key as flash-to-full or not allowed; a lock only in the app.

**Reasoning:** the owner's deck stands tilted, so the bottom edge of the keys is hard to see; a key sends 1 then 0, so a GM key pulled the grand master to 0 in the run, a blackout from one press.

**Reversal trigger:** a model whose keys read better with the bar at the bottom, or a wish to drive a level from a key (then as its own action, not `gm`).

## 2026-10-25 — Stream Deck renderer crates and font confirmed (VS7-05, ADR-009)

**Decision:** the key image renderer in `cmdmx-control` uses `fontdue` 0.9 (MIT/Apache-2.0/Zlib) and `jpeg-encoder` 0.7 ((MIT/Apache-2.0) and IJG), both with `default-features = false`, and the built-in font Atkinson Hyperlegible Bold (SIL OFL 1.1, `cmdmx-control/fonts/`, licence beside it). JPEG quality 90 without chroma subsampling, so small text stays crisp.

**Alternatives considered:** the crates with their default `simd`/`std` features; Inter or Roboto as the font.

**Reasoning:** without SIMD and with fontdue on `libm` the bytes are the same on the arm64 Mac and the x86-64 CI, so the golden images (CTL-51) hold on both. Atkinson Hyperlegible is made for legibility at small sizes, is 55 KB and has the `…` glyph.

**Reversal trigger:** the golden images differ between Mac and CI, or the owner finds the keys hard to read in the VS7-07 run.

## 2026-10-25 — Fan: four curves, latched, wheels only (P1-20, owner)

**Decision:** Fan is live engine state toggled by the Fan key, off on a new selection; a fanned wheel turn changes each target by `d · k` with *k* from the curve over the targets that have the attribute, in selection order (items, cells included). Phase 1 has Line, Mirror, Wings and Arrow with the factors of PRG-58; Mirror and Arrow are redefined because the UI v0.1 sketch had them as each other's negative. Only wheels fan; fanned values are plain manual values. Spec PRG-56..62, UI-30, IPC-43, CTL-59; build tasks VS2-35..36.

**Alternatives considered:** press-and-hold Fan; Titan's seven curves, Fan parts and group options now; a keypad fan; the sketch's formulas.

**Reasoning:** the four curves cover moving-head spreads, V shapes and rainbows; the rest is Titan polish that plugs into the same factor rule later. Engine state means every surface fans alike and the UI holds no lighting logic.

**Owner answers (2026-10-25):** all seven recommendations of P1-20 (see the spec's Owner decisions).

**Reversal trigger:** the owner finds a curve shape wrong against Titan on a real rig.

## 2026-10-25 — Stream Decks over native USB HID from the daemon (ADR-009, P1-19, owner)

**Decision:** Elgato Stream Decks are devices on the general control layer, driven by the daemon over USB HID (`hidapi`, own `deck` thread); no Elgato plugin. A deck is opened only while enabled, then exclusively (`Busy` while the Elgato app holds it); models are a table, not code; the daemon renders the key images (halo bar, legend, function, level bar, state) with a pure renderer in `cmdmx-control`; decks have their own pages besides the console page; links by drag onto an on-screen deck and by Learn. Spec CTL-44..58, ADR-009; build tasks VS7-05..08.

**Alternatives considered:** an Elgato Stream Deck plugin talking OSC/IPC; both routes; a shared open; the app rendering the images.

**Reasoning:** a show must not depend on a second program (the Elgato app, a Node runtime) running; the daemon keeps the deck alive with the app closed. The Elgato app and Bitfocus Companion can already send OSC to `/cmdmx` for whoever wants that route.

**Owner answers (2026-10-25):** all nine recommendations of P1-19 (see the spec's Owner decisions).

**Reversal trigger:** raw HID on macOS proves unreliable in the gate-3 run, or Elgato changes the protocol beyond the open references.

## 2026-10-25 — Fan is phase 1, Align stays phase 2 (IDEA-27, owner)

**Decision:** plain Fan (spread a value over the selection order) moves from phase 2 to phase 1; spec task P1-20. Align stays in phase 2.

**Alternatives considered:** Fan and Align together in phase 2 (`PROJECT.md` until now).

**Reasoning:** fanning positions of moving heads is basic programming; a phase-1 console without it is not a general console.

**Reversal trigger:** none expected.

## 2026-10-25 — Per-cell selection (P1-13, owner)

**Decision:** `programmer.md` PRG-46..55, `ui.md` UI-29, `ipc.md` IPC-42. A selection item is a whole fixture or one cell (`901.2`); cell ranges follow Titan's keypad table (`901 . 2 Thro 4` = cells 2–4 of 901, `901 Thro 904 . 2` = cell 2 of each); a cell without a Dimmer gets a virtual Dimmer under the master Dimmer; within one source a cell value beats the fixture value, between sources the ENG rules decide per cell; cues, groups and palettes key cell values by item; Unfold opens cells in place in the Fixtures window; IPC `v` goes to 1.
**Alternatives:** grandMA's running cell count; cells with colour only (`@` refused on a cell); Titan's Unfold replacing the whole page; cells as a separate list next to the selection.
**Why:** Titan is the behavioural reference for the keypad; a virtual cell dimmer makes cell chases on the Shehds possible; unfolding in place keeps the other fixtures in view.
**Reversal trigger:** pixel fixtures with dozens of cells make in-place Unfold unusable (then a page per fixture, as Titan).

## 2026-10-25 — IPC protocol versioning (P1-06, owner)

**Decision:** `ipc.md` IPC-41: `v` is one integer for the whole contract and goes up only on a change an older peer would misread (key removed or renamed, type/unit/meaning changed, command reshaped); new types, commands and keys do not raise it. Daemon and app each speak one version, no negotiation. The app checks the snapshot's `v` and on a mismatch closes, renders and sends nothing, shows both versions in place of the offline banner and keeps retrying; the daemon answers a command with another `v` with an `error` naming both versions. Tick, DMX output and other clients never notice. Build task VS1-09.
**Alternatives:** version negotiation (a daemon speaking several versions); bumping `v` on every addition.
**Why:** app and engine ship together from one repo, so one version each is enough; the snapshot arrives first, so the app sees a mismatch in both directions and the operator gets a clear message instead of a misread console.
**Reversal trigger:** remotes from other releases (IDEA-06) must keep working across an engine update.

## 2026-10-24 — The church remote gets a TouchOSC layout made for ColourmotionDMX (VS4-04, owner)

**Decision:** VS4-04 builds a new TouchOSC layout on the `/cmdmx` schema (CTL-36/37), shipped in the repo, instead of exporting the old church layout from the iPad mini and binding its addresses with custom-address Learn (CTL-38). CTL-38 stays for other people's layouts. Amends owner decision 8 of `control-surfaces.md`.

**Alternatives considered:** export the old `.tosc` and learn its addresses (the 2026-10-23 plan).

**Reasoning:** a layout tailored to the console uses its feedback (legends, page, cue texts, messages) that the old layout cannot show, and VS4-04 no longer waits for the old iPad.

**Reversal trigger:** the church operators need the old layout's look and placement unchanged.

## 2026-10-24 — Range edits in the patch table (P1-15, owner)

**Decision:** Move, Renumber, Name, Change Mode and Remove work on a multi-row selection in the patch table. Each range command is checked as a whole and refused naming the first clash (no parking), worked in number order, one undo step. Move places the range back to back from one start; Renumber keeps the order and closes gaps; a name ending in a number counts up ("Par 1…6"), another name is given to all; Change Mode needs the mode name on every fixture and refuses instead of re-packing when a bigger footprint no longer fits. Wire: `ids` on the existing `patch.*` commands. Moving several handles at once is a later task. Criteria PAT-19..25, IPC-40.

**Alternatives considered:** Titan's repatch that keeps the spacing between fixtures; re-packing the range on a mode change; one profile per range; click order; new `*_range` commands.

**Reasoning:** back to back is what a rig of identical pars needs and what the owner asked; silent re-packing would move fixtures nobody asked to move; number order matches the sorted table.

**Reversal trigger:** the owner misses Titan's keep-spacing repatch in a real patch session.

## 2026-10-24 — Merged = done; tracking checked in CI (owner)

**Decision:** A task PR sets its own `BACKLOG.md` row to `done (date, #PR)`, or `gate3: <checklist path>` when only the owner's hardware run is left. Statuses are `todo · doing · done · gate3 · blocked` (first word of the cell); `review` and `merged` are gone. Open points from a run become their own backlog row or IDEA in that PR. Root `STATE.md` is the handoff (focus, next, gate 3, blocked, owner decisions), not a log. `scripts/check-tracking.py` runs in CI: status vocabulary, gate3 paths exist, every IDEA section has an index row, and a task id in the PR title is not left `todo`.

**Alternatives considered:** a catch-up "sync planning" PR now and then (#60, #83); a notes column next to Status; GitHub Issues as the task list.

**Reasoning:** the rows were written before the merge ("in review") and nobody flipped them after, so drift was built in; a check in CI catches it in the same PR instead of relying on memory.

**Reversal trigger:** the check blocks real work more often than it catches drift.

**Amended 2026-10-24 (owner: "ik ga het in een review niet zien"):** the owner cannot catch drift by reading diffs, so the PR shows it. Every PR description carries `## Tracking`, the output of `scripts/check-tracking.py --summary origin/main` (new tasks, status moves, ideas, open points), also written to the CI job summary; CI fails without it. Run files end with `## Open points`, each point `→` the row, IDEA or checklist it went to.

**Amended 2026-11-01 (owner: the README status on GitHub is not updated consistently):** counting lines caught nothing: one 400-character line passed, finished work stayed in "next", and the version went stale the moment a tag was pushed. `## Status` now names no version (it links the latest release), keeps lines to 120 characters and names next by BACKLOG ids; CI fails when a named id is done, and `--summary` warns when a task finished and the status did not change. Not chosen: failing every PR that finishes a task without touching the status, which forces churn and merge conflicts between parallel sessions.

## 2026-10-23 — Library browsing and the profile editor (P1-14, owner)

**Decision:** The Patch screen's Add panel becomes a full-width strip with one search field over Manufacturer, Model and Mode columns (search narrows the columns; no separate result list), with an "In this show" entry and channel counts per mode from the index. A full-screen profile editor edits one mode at a time: per channel name, group, HTP/LTP, Default/Locate/Highlight and slots (From/To/Name, colour on C channels, Split/Merge/Remove). Slots stay per channel, not ONYX's separate wheels linked to channels. Save writes both the show's copy (one undo step, all or nothing: used modes keep their footprint, an attribute used by stored content may not disappear) and the user profile. Test uses a new absolute `programmer.set`, so it is ordinary programmer content. Gobo pictures wait for the icon library (IDEA-14); Lightkey slots are typed by hand. Criteria LIB-19..27, IPC-35..39; sketch `specs/ux/library-and-profile-editor.html`.

**Alternatives considered:** keeping the 320 px side panel with a result list; ONYX's wheel editor plus channel linking; saving to the library only (the show keeps its own copy, SHW-05, so fixtures would not change); carrying values across an attribute rename.

**Reasoning:** one interaction for search and browse; slots are already per channel in the model (LIB-15), so linking wheels would add a step and a concept; a profile edit is mostly made to change the fixtures in front of you.

**Reversal trigger:** profiles that need modes added in the editor, or renames that must keep recorded values.

## 2026-10-23 — Mackie Control profile built into the daemon; Channel ◀▶ as actions (VS1-07)

**Decision:** The shipped profile is a mapping file in `subprojects/engine/profiles/`, compiled into the daemon (`include_str!`), so it ships with the app and cannot be edited on disk; an edit writes a user copy of the same name that hides it, deleting the copy brings it back. A mapping's `device` may list several patterns separated by `|`. Channel ◀▶ are catalogue actions `channel next/prev` that move the surface's fader window and send no engine command. Any page change resets the window. Extender units are ordered by device name until the Control screen (VS7-04) lets the user set the order.

**Alternatives considered:** a profile file in the app bundle read at start (one more path to find and keep read-only); a fixed Mackie driver outside the mapping (then its buttons could not be relearned, CTL-33).

**Reasoning:** smallest change on the VS7-02 layer; every Mackie binding stays a normal, relearnable binding, and the driver only adds the window, 10-bit faders, touch and rings.

**Reversal trigger:** profiles that users should update without a new build, or a surface whose units must be ordered before VS7-04.

## 2026-10-23 — Control is a general MIDI and OSC layer; named hardware are profiles on it (P1-05, owner)
**Decision:** `cmdmx-control` is a general control layer: any MIDI device in and out (CoreMIDI in the daemon), notes/CC/14-bit CC/pitch bend/program change mapped to one action catalogue (faders, handle buttons, Go/Back, page, GM, programmer keys, keypad, wheels) that sends the engine's existing commands; Learn, feedback (motor faders, LEDs, value echo), mappings as portable JSON files, several devices at once; OSC in and out with a `/cmdmx` schema and custom addresses. The Behringer BCF2000 in Mackie Control mode is one surface profile on it (ADR-003 amended), the church TouchOSC remote one OSC client. Spec `specs/modules/control-surfaces.md` (CTL-05..43 draft; CTL-01..04 kept as the Mackie Control wire format). VS1-07 and VS4-04 re-scoped under it; new tasks VS7-01..04.
**Alternatives considered:** a BCF2000/MCU driver first with generic MIDI later (ADR-003 as written); a driver per device; OSC only for the TouchOSC layout.
**Reasoning:** the owner corrected that the work talked only about the BCF2000; the church is a playground, not the limit. One action vocabulary keeps lighting logic out of the control layer and makes every input obey undo and refusals like a screen button.
**Owner answers (2026-10-23):** mappings per Mac, not in the show; new devices disabled until enabled once; Pickup by default; OSC off by default and any sender when on unless an allow list is set; `/cmdmx` on ports 8000/9000; only the Mackie Control profile ships in phase 1; MSC in phase 2; Mackie defaults as CTL-33; `midir` plus an own OSC codec. The church TouchOSC layout (old iPad mini) is exported in VS4-04 if possible, else rebuilt on `/cmdmx`.
**Reversal trigger:** a surface needs behaviour the action catalogue cannot express without lighting logic in `cmdmx-control`.

## 2026-10-22 — Multi-universe output: nodes in the show (P1-18, owner)
**Decision:** output nodes are show data (`output` key, schema 6; OUT-13). Each universe gets a default Art-Net node (port-address n−1, broadcast) and sACN node (universe n, multicast), both enabled, added automatically when the universe gets its first fixture; the serial port is stored in the show (missing port = Degraded); several serial nodes allowed, `auto` at most once; `--artnet-target`, `--sacn-unicast`, `--sacn-priority` and `--serial` are removed, `--no-*` stay as run-time kill switches; output edits are undoable edits (OUT-25..37).
**Alternatives considered:** Titan's defaults (16 fixed lines, Art-Net off); the serial port per Mac in the daemon's state file; keeping the flags as overrides.
**Reasoning:** send only what is patched; Art-Net on keeps today's behaviour and the owner's Art-Net check at home; one place (the show) for routing like Titan; flags that fight the show's config confuse.
**Reversal trigger:** a show moved between Macs keeps failing on its stored serial port, or a venue's network suffers from broadcast Art-Net.

## 2026-10-22 — Undo lets go of LTP attributes as Clear does (PRG-45, owner)

**Decision:** when undo or redo leaves an LTP attribute out of the programmer or the located set, it follows `clear_ltp` like Clear and Off (Release → playback value or profile default; Freeze → keep). Build task VS5-04.

**Alternatives considered:** keep held LTP output as live state untouched by undo (UNDO-09 as built), so Pan/Tilt stay where Locate put them after Undo.

**Reasoning:** one rule for whatever lets go of a value is easier to learn; the output matches programmer and playbacks after an undo; grandMA's Oops and Titan's Clear behaviour let go the same way. Freeze stays available for those who want values to stay.

**Reversal trigger:** operators expect undo never to move a light that undo did not explicitly touch.

## 2026-10-22 — Undo: snapshots of the edit state, edits only, one shared history (ADR-008, P1-10, owner)

**Decision (owner approved the seven recommendations):** one engine-wide undo (`specs/modules/undo.md`, UNDO-01..20, IPC-30/31). A step is one accepted command that changes show or programmer; wheel turns, colour-picker drags and selection taps in a row merge into one step, by command order, never by time. Live actions (Go, faders, Flash, GM, page) are not undoable and not in the history. Linear redo, 100 steps, memory only (emptied by Open/New and a restart), autosave writes undone state like any edit, one history shared by all clients. Steps save the edit state before the command (ADR-008), not inverse commands.

**Alternatives considered:** inverse commands per module; undo of live actions; history in the show file; per-client histories; time-based grouping.

**Reasoning:** snapshots make every module undoable without per-module code, so undo stays complete as modules are added; Titan undoes fixture and cue changes, not playback; time-based grouping would break the deterministic core.

**Reversal trigger:** memory of 100 snapshots is too large on a real rig, or operators expect Go to be undoable.

## 2026-10-22 — Phase 1 is driven by what a general console needs; undo first (owner)

**Decision:** the focus is a well-working general DMX lighting application; the church stays the reference venue and first proof, not what orders the work. Next, in this order: (1) undo — spec P1-10, then build it; (2) VS2-05 Locate, Highlight, Off, Rem Dim and Clear; (3) multi-universe output (OUT-13, P1-18); (4) control surfaces (P1-05, then VS1-07 and VS4-04). Church hardware runs (VS2-13 gate 3, VS4-05 gate 3) and the specs P1-14/P1-15 come after.

**Alternatives considered:** multi-universe output first (biggest gap: only line 1 leaves the daemon); undo last, or only its spec early.

**Reasoning:** undo touches every module, like the effect room of ADR-007: the more is built without it, the more has to be rebuilt; building it first makes VS2-05, output config and control surfaces undoable from the start. Locate/Highlight/Clear are what an operator uses every minute. More than one universe is a must, but the owner has not needed it yet.

**Reversal trigger:** a rig larger than one universe needs to run before undo is done.

## 2026-10-22 — A relative effect layer in the merge, effect references in contents (ADR-007, P1-17, owner)

**Decision:** ADR-007 accepted, `engine-merge.md` ENG-14..19 approved: per fixture, attribute and tick the output is base value → effect → clamp → group masters → Grand Master/DBO → frame. A relative effect adds an offset evaluated from the tick time, an absolute one replaces the base. At most one effect per attribute (highest priority, then most recently activated, also on HTP), chosen independently of the base owner. The held LTP value stays the base. Cue and palette contents (and the programmer's) may hold an optional effect reference next to a value; absent until effects exist, so show schema 5 is unchanged. No effect code in phase 1. See `specs/ADRs/ADR-007-relative-effect-layer.md`.

**Alternatives considered:** effects as ordinary absolute sources; effects after the group masters; several effects adding up on one attribute (left open for `effects.md`); inline effect definitions in cues.

**Reasoning:** a circle must run around the position a cue gives (what made Titan shapes quick); a Limit master must stay a hard limit; references match palettes. Fixing the order now means the phase-2 FX generator (IDEA-18) does not redo the merge cue lists and group masters are built on.

**Reversal trigger:** the phase-2 FX design study shows effects must act after the masters or live inline in cues.

---

## 2026-10-21 — Group masters as on Titan, mastering everything after the merge (P1-16, owner)

**Decision:** `specs/modules/group-masters.md` GRM-01..19 approved with its six recommendations: the master level is saved in the show (schema 5), so a restart never changes the stage; the programmer is mastered too, as by the Grand Master; Disabled locks the last effect and re-enabling jumps to the fader; masters of different modes on one fixture apply Scale → HTP → Limit, then the Grand Master/DBO; default buttons none/Flash with Swop as a `Custom` choice; several masters per group. Build tasks VS3-06 (core) and VS3-07 (IPC + app).

**Alternatives considered:** every master at its no-effect level after a restart; mastering only playbacks; Disabled = no effect, or a pickup on re-enable; one master per group.

**Reasoning:** the church's front spots on 1.8 must stay where they were after a daemon crash; a Limit has to be a hard limit; Titan allows a group button on any number of handles.

**Reversal trigger:** operators find a dark programmed fixture under a master at 0 confusing despite the amber level (then master only playbacks).

## 2026-10-21 — Cue lists over IPC and in the app (VS3-05, owner)

**Decision:** `ipc.md` IPC-24..28 and the `ui.md` amendments of UI-03, 13, 18, 19, 22, 23: `cue.view` is answered by the tick to the asking client only (never waiting); taps and handle buttons carry their receive time; `master.record` without a number takes the lowest free one; `playback.options` list/chase/master fields are each optional; entries carry the handle's button functions, so the app never applies `handle_buttons` itself. Magenta (#E54BB4 / #B8288A) means a tracked value. Show-wide playback settings sit in a Settings tab of Playback Options; BPM/Rate masters are recorded from Record-context softkeys.

**Alternatives considered:** the app choosing master numbers and button labels itself; a separate settings screen; broadcasting the Cue view to every client.

**Reasoning:** the app stays a thin client (CLAUDE.md); a tap must not be rounded to the 25 ms tick (CUE-33).

**Reversal trigger:** the Cue view needs live refresh on edits from other clients (then a revision counter on entries).

## 2026-10-21 — Serial output on its own 30 ms timer (VS4-05, OUT-24, owner)

**Decision:** The serial node's thread keeps the latest frame handed over and writes it every 30 ms, counted from the start of the previous write (~33 Hz), instead of skipping every second tick (20 Hz). Art-Net and sACN stay on the 40 Hz tick.

**Alternatives considered:** keep 20 Hz; a slower 25 ms tick for everything; frames cut to the highest patched channel (shorter writes, kept as the next step if fades still step).

**Reasoning:** the upgrade path named on 2026-10-18: a dragged fade on the RGBL par showed visible steps at 20 Hz, and 33 Hz was steady on the MK2 in the C-sender test. The tick stays 40 Hz and never waits on the serial port (OUT-11).

**Reversal trigger:** the par flickers at 33 Hz on the real rig, or steps remain (then frames cut to the highest patched channel).

## 2026-10-21 — Chase details for VS3-04 (CUE-30..34, owner)

**Decision:** Go on a chase whose fader is at 0 runs it with its HTP out; the kill point only acts when the level falls to 0 (as cue lists with `KillAtZero`). On a paused chase Back and Go to cue step with the crossfade and the chase stays paused; Stop again goes back; only Go resumes. Tap and a typed tempo on a chase following a BPM master go to the master, and a tap on a master starts the next step of every running chase on it at the tap (beat sync). Back goes one step against the direction (Random: the step shown before) and wraps with `Loop`; `StopOnFinal` runs one round per direction (Bounce 1 2 3 2 1, Random as many steps as the chase has).

**Alternatives considered:** killing a chase at once at fader 0; Back resuming a paused chase as on a cue list; a master tap that only sets the tempo; Back in number order without wrapping, Bounce and Random always looping.

**Reasoning:** common practice on Titan and grandMA (the fader is the intensity master, Prev/Next Step while stopped); a BPM master exists so several chases tap in time.

**Reversal trigger:** operators at the church find a paused chase that does not resume on Back confusing.

## 2026-10-21 — Cue lists track in phase 1; one Go block on the connected list plus Go per handle (P1-08, owner)

**Decision:** Answers to the first `specs/modules/cuelists.md` gate-1 questions. (1) A cue list lives on any handle with its own Go on a handle button; the Go block, Space and the Cue list window act on the connected list (last fired or tapped, else the first list in the show), as on Titan. (2) Handle buttons follow what is on the handle (memory Swop/Flash, cue list Go/Flash, chase Tap/Flash, BPM master Tap), configurable per kind for the show. (3) The cue-list fader at 0 keeps the list on its cue by default (`KillWithOff`), configurable. (4) **Tracking moves from phase 2 into phase 1** (Track/Block/Cue Only/Solo, Update modes, Cue view); this reverses that part of the 2026-10-17 phase-1 decision. (5) BPM masters by Tap/typing by default, Titan's fader modes as options; Rate masters 0–200 %. Ableton sync becomes IDEA-16 (phase 2). Follow-up the same day: a list or chase on a handle takes these best-practice buttons by default; the setting `handle_buttons` switches to Titan's factory Swop/Flash or a custom pair per kind. The spec (CUE-01..55) is approved.

**Alternatives considered:** a Go block pinned to one list, or no Go block; fixed Swop/Flash everywhere; Titan's Kill At 0 as default; cue lists without tracking until phase 2 (each cue a whole intensity look); BPM on the fader only.

**Reasoning:** Titan practice; the owner programs big shows, where a list without tracking is not workable; cues already store touched attributes only, so tracking needs no change to stored cues.

**Reversal trigger:** tracking makes the church service harder to program than Lightkey, or the connected-list model confuses operators at the church.

## 2026-10-18 — Playbacks follow Titan; a playback holds a list of cues (P1-04, owner)

**Decision:** `specs/modules/playbacks.md` PBK-06..45. Playbacks live on stored handles (page.slot) with Titan's paging locks; recording stores the programmer (touched attributes only by default, Record By Channel) with palette references and fallback values; fader modes 0/1/2 with delay/fade in/fade out/overlap per cue (mode 1 falls no faster than full scale per fade-out time); Titan kill point, release mask (empty global default) and release time (2 s); fixed Swop/Flash plus Latch; automatic halo from the cue's colour; DBO as live toggle. A playback stores a list of cues (one in phase 1), so P1-08 cue lists need no second migration. Chases with BPM/Rate masters move to P1-08; group masters get their own spec (P1-16); attribute-group times come with P1-08.

**Alternatives considered:** Mixed or By Fixture as record default; Titan key profiles now; halo only as a user choice; a separate cue-list storage kind; chases and masters inside `playbacks.md`.

**Reasoning:** market-conform Titan behaviour; touched-only cues keep phase-2 tracking open; one storage shape for memories and cue lists keeps the show file stable.

**Reversal trigger:** a Titan behaves differently in modes 0/1, or operators miss key profiles in the church.

## 2026-10-18 — Palettes follow Titan, market practice over the church (P1-03, owner)

**Decision:** `specs/modules/palettes.md` PAL-01..32. A palette is a reference: programmer and playbacks store `{"palette": id, "value": fallback}`; the merge resolves it every tick and uses the fallback when the palette resolves nothing or is deleted (Titan's delete behaviour). Global covers intensity, Pan, Tilt and Colour as on Titan, with Pan/Tilt stored in degrees via the profile's physical ranges. Record By defaults to Mixed (Channel as option). A palette lives on the cell it was recorded on and gets the next free number; its window only proposes the record mask (not ONYX's place-decides model). No Edit in phase 1 (Include + Record → Merge); icons via SF Symbols plus own glyphs, the show stores only our own icon ids; overlap time is per fixture.

**Alternatives considered:** freezing current values on delete; Pan/Tilt shared only (church-sized); Channel as default; fixed number ranges per window (the sketch); an open SVG icon set (Lucide).

**Reasoning:** the owner wants ColourmotionDMX to be market-conform, not church-sized; Titan is the behavioural reference; a place-decides model is what the owner finds annoying in ONYX.

**Reversal trigger:** Avolites users find a deviation in practice, or a browser remote needs icon files (then map our ids to an open set).

## 2026-10-18 — Eurolite MK2: 250000 baud over Apple's VCP driver, not auto-detected

**Decision:** The serial node opens the port at 250000 8N1 (OUT-20, was 115200). An FTDI port with a generic product string ("FT232R USB UART") is never opened automatically; the "no interface" log line names it with a `--serial <path>` hint (OUT-09/23). The owner chose this over treating every FTDI 0403:6001 port as ENTTEC Pro and over a serial-number allowlist.

**Alternatives considered:** detaching Apple's FTDI driver and using D2XX/libusb (as Lightkey's admin prompt suggests); probing ports with the ENTTEC "get widget parameters" request; auto-using every FTDI port; a USB-serial-number allowlist.

**Reasoning:** On the owner's Mac the MK2 followed a full/off pattern at 250000 baud through the stock VCP driver, so no admin rights or driver change are needed. At 115200 a 518-byte frame took ~54 ms per 25 ms tick and the unit ignored it. The MK2 does not answer ENTTEC requests and shares its product string with Open DMX clones, so neither probing nor the string can identify it, and sending Pro frames to an unknown FTDI device (an Open DMX clone, an Arduino) is not show-proof. Once the show stores node config (OUT-13), the chosen port is stored there. Same day, OUT-24: serial writes at most every 30 ms (20 Hz with 25 ms ticks), because the MK2 flickered an LED par at 40 Hz and was steady at ≤ 33 Hz; the owner chose this over a 33 Hz own-timer serial thread (upgrade path if fades step visibly).

**Reversal trigger:** an MK2 unit that answers label 3 or reports a Pro product string (then detection covers it), or the owner wants plug-and-play before OUT-13 lands.

## 2026-10-18 — The church patch: numbers in blocks of 100 per type, profiles from QLC+ where exact (VS2-13, owner)

**Decision:** The church rig gets user numbers in blocks of 100 per fixture type (101–120 Showtec pars, 201–204 Phantom 25, …, 1201), names are the Lightkey short names with duplicates moved to the next free one (P45, MH9, MH10). Types QLC+ has with Lightkey's channel order come from QLC+; the other eight are channel lists from the Lightkey show; the Shehds zoom channel is called Zoom (user profile). Made once by `cargo run -p cmdmx-daemon --example church` (PAT-15..18).

**Alternatives considered:** numbers equal to the Lightkey short names (P27 → 27); 1..56 in address order; all twelve types as channel lists; a Lightkey profile importer first.

**Reasoning:** Titan-style blocks keep each type together on the command line and in the Fixtures window; QLC+ profiles carry slots and ranges the channel lists lack; an importer can come later (IDEA-13 asks for slot editing anyway).

**Reversal trigger:** the owner finds the block numbers harder to use in a service than the Lightkey names.

## 2026-10-17 — Work towards the real UI early, zone by zone

**Decision:** UX-02 (the SwiftUI main screen as UI v0.1) is split into a UI spec (UX-02.0) and four zones (UX-02a shell, b attribute bar, c side column, d playback area), built now on top of the existing IPC instead of after the engine features. A zone whose engine part is not built yet is shown disabled and labelled with the spec it waits for; new engine features land straight in the real layout.

**Alternatives considered:** keep the thin working layout until palettes, playbacks and cue lists exist, then build the main screen in one go.

**Reasoning:** owner: the sooner we work in the real UI, the more feel we get for it, and the project becomes interesting to follow for outsiders earlier. Building each later feature into its final place also avoids reworking a temporary layout.

**Reversal trigger:** the real layout slows engine work down (e.g. placeholders need rework each time a spec lands).

## 2026-10-17 — The QLC+ library is fetched at a pinned commit, not committed (VS2-11)
**Decision:** `subprojects/engine/scripts/fetch-qlcplus.sh` downloads QLC+'s `resources/fixtures` (commit 3d832ce, 1781 files, 18 MB) with its Apache-2.0 licence and a NOTICE into the git-ignored `vendor/qlcplus`; the daemon indexes it in the background. Only the three church files live in the repo (tests, LIB-09).
**Alternatives:** committing the whole set (18 MB of third-party files in every clone and diff); a cargo build script with network access (breaks offline and reproducible builds).
**Why:** small repo, reproducible version, clear licence boundary. The app bundle will copy the folder in when the daemon ships inside it.
**Reversal trigger:** CI or packaging needs the files without network access (then vendor a compressed archive).

## 2026-10-17 — Colour defaults to open white; the virtual dimmer also scales emitters (owner)
**Decision:** The `Colour` attribute defaults to open white (1, 1, 1), so a fixture brought up on its dimmer alone shows white (LIB-03). On a mode without a dimmer channel the virtual Dimmer (Grand Master included) scales every colour channel **and** every emitter (LIB-04). Hue/Saturation are HSV of the target colour and keep max(r, g, b) (PRG-30). Colour in the app is its own task (VS2-14).
**Alternatives:** black as the default colour (dimmer up shows nothing until a colour is picked); scaling only RGB (a Grand Master blackout would leave Lime/White burning on virtual-dimmer pars).
**Why:** no "I see nothing" surprise on LED fixtures; a blackout must darken everything.
**Reversal trigger:** an operator finds white-at-dimmer-up gets in the way of programming (then make the default a profile/show setting).

## 2026-10-17 — Extra emitters are recognised by a flag, not by name (LIB-17, owner)
**Decision:** Every profile attribute carries an `emitter` flag; the engine treats an attribute as an extra emitter (direct wheel PRG-34, ADR-005 palette zeroing, defaults) only by that flag, so any number of emitters with any name works (Amber, Warm/Cold White, UV, Royal Blue, …). Duplicate names take the channel name on import; C/M/Y next to RGB are emitters, CTO/CTB are not.
**Alternatives:** a fixed list of emitter names (breaks on Warm/Cold White, which QLC+ has no preset for, and on unknown LED colours).
**Why:** same principle as GDTF's `ColorAdd_*` family; the owner wants every deviating emitter under direct control, not just White and Lime.
**Reversal trigger:** none foreseen; per-emitter colour data (IDEA-03) is added alongside the flag, not instead of it.

## 2026-10-17 — Own profile model filled by importers, QLC+ first (ADR-006, accepted)

**Decision:** The engine's own profile model is the only internal fixture format; importers convert QLC+ `.qxf` (bundled, Apache-2.0), typed channel lists and GDTF (phase 1), later OFL, into it. Patch: internal id + user number as on Titan; no church-driven cuts (owner). Supersedes ADR-004 in part. See `specs/ADRs/ADR-006-own-profile-model-with-importers.md`.

**Alternatives considered:** GDTF internal (ADR-004); QLC+ format internal; own curated library.

**Reasoning:** The church's fixtures are in the QLC+ library, not in GDTF or OFL; OFL does not export GDTF; the owner does not want to reinvent the library.

**Reversal trigger:** QLC+ profiles prove unreliable for the church fixtures, or GDTF-share gains the budget brands.

---

## 2026-10-17 — Colour as a target colour plus direct emitters (ADR-005, accepted)

**Decision:** One `Colour` attribute per fixture holds a linear RGB target colour in the BT.2020 reference space; White, Lime and other extra emitters are ordinary attributes the operator drives directly; phase 1 maps the target colour nominally onto each fixture's RGB or CMY channels; a colour palette with a target colour zeroes the emitters it does not mention. See `specs/ADRs/ADR-005-target-colour-and-direct-emitters.md`.

**Alternatives considered:** raw DMX per emitter; CIE xyY storage; sRGB reference space; automatic white/lime extraction.

**Reasoning:** Palettes must work across the church's three LED colour systems now and accept gels and calibration later without rewriting shows; the owner wants White and Lime under direct control.

**Reversal trigger:** nominal mapping makes the mixed pars unusable side by side, or direct-only emitters are too much work for everyday whites.

---

## 2026-10-17 — Programmer behaviour choices (P1-02)

**Decision:** Clear defaults to selection-then-programmer (Titan's one-press Clear is a setting); Locate removes the located attributes from the programmer; a typed command-line selection replaces the selection while tapping adds; Fan and Blind stay out of phase 1 (greyed in UI v0.1); undo gets its own item (P1-10). Spec: `specs/modules/programmer.md`.

**Alternatives considered:** Titan's defaults for Clear and Locate; Fan/Blind in phase 1; undo inside the programmer spec.

**Reasoning:** A first Clear that keeps your work is safer during a service; with Locate, what is on stage is what gets recorded. Fan is phase 2 in `PROJECT.md`; undo spans programmer and show edits.

**Reversal trigger:** Avolites muscle memory at the church makes the Clear or Locate deviation trip the operator.

## 2026-10-17 — Main-screen sketch is UI v0.1

**Decision:** `specs/ux/main-screen.html` (UX-01, iteration 2 with owner tweaks) is UI v0.1: the reference for the SwiftUI main screen and for the programmer, palette and playback specs. Its layout (workspace rail, fixed 2×2 window grid, function buttons, keypad + command line, softkeys, attribute bar, pages, playback strips, Go block, GM/DBO) and visual rules (flat, dense, hairlines, colour only for state) hold until the owner changes them. Background: `specs/ux/research.md`.

**Alternatives considered:** iteration 1 (generic dark dashboard, rejected by the owner); a 1:1 copy of the Titan look (dated).

**Reasoning:** The owner judged it right ("this becomes v0.1, we build on this first"). It keeps the Titan layout an Avolites user knows and gives it a modern, strict look.

**Reversal trigger:** the SwiftUI build or a church test shows a zone that does not work in practice; change the sketch first, then the app.

---

## 2026-10-17 — Phase-1 finish line: replace Lightkey in the church

**Decision:** Phase 1 is done when a real Sunday morning service in the church is programmed and run on ColourmotionDMX instead of Lightkey. Phase 1 is cut into milestones VS2 (programming), VS3 (running: cue list + busking), VS4 (the church).

**Alternatives considered:** an abstract feature list as the end of phase 1.

**Reasoning:** A real venue, rig and user keep the scope honest and force the hardware track to happen. The church is the owner's own playground, so what works there can move to other setups.

**Reversal trigger:** the church rig stops being representative of the shows the owner wants to run.

## 2026-10-17 — Phase 1 is programming the building blocks of any show

**Decision:** Phase 1 changes from "one evening of busking" to "program the building blocks of any show": a robust programmer at the core, palettes, cues on playbacks and in cue lists, and enough playback to run them. Cue-list tracking moves to phase 2; timelines (IDEA-05) to phase 3.

**Alternatives considered:** keep busking as the phase-1 goal; put tracking in phase 1.

**Reasoning:** The owner programs big shows; busking is one way of running them, not the goal. Cues store only touched attributes (Titan programmer behaviour), so tracking can be added without changing the show file.

**Reversal trigger:** the cue data model turns out to block tracking.

## 2026-10-17 — IPC transport: WebSocket

**Decision:** App and daemon talk JSON over a WebSocket on loopback. The same contract serves remote clients (iPad/phone/browser, like Titan Remote) later.

**Alternatives considered:** plain TCP with length-prefixed JSON (no extra crate).

**Reasoning:** The owner wants a remote later; browsers only speak WebSocket. Swift has WebSocket support built in; the daemon needs one small crate (choice in the IPC spec).

**Reversal trigger:** the WebSocket crate adds measurable latency to fader feel (> ~10 ms, see ADR-002 trigger).

## 2026-10-17 — `serialport` crate for the ENTTEC Pro output

**Decision:** The daemon uses `serialport` 4.x with default features off for USB product-string detection and raw serial I/O (VS1-04, OUT-09/20).

**Alternatives considered:** `libc` termios plus IOKit or `ioreg` parsing for the product string.

**Reasoning:** std cannot read USB descriptors or set a tty raw; doing both by hand is much more unsafe code. Default features off drops `libudev`, so the Linux CI needs no system package.

**Reversal trigger:** the crate misbehaves with the Eurolite MK2 at the church, or blocks the tick despite its own thread.

## 2026-10-16 — Public GitHub repo, back to one PR per task

**Decision:** The repo is public at github.com/Aottens/ColourmotionDMX from now on (answers the "public from day one?" question). Work goes through one PR per task again; this reverses the local-review entry below.

**Alternatives considered:** keep local review; private repo until vertical slice 1.

**Reasoning:** The owner created a public remote; PRs give CI on every task.

**Reversal trigger:** none expected.

## 2026-10-16 — Local review instead of PRs while there is no remote

**Decision:** One branch per task; the owner reviews `git diff main...<branch>` and approves; merge with `--no-ff` so the merge commit marks the review.

**Alternatives considered:** push to GitHub and use PRs now.

**Reasoning:** The repo is local only; a PR adds nothing until there is a remote and CI to run.

**Reversal trigger:** a GitHub remote is added — switch back to one PR per task.

## 2026-10-16 — Fixture format: GDTF as internal format, OFL/QLC+ import later

**Decision:** Fixture profiles are GDTF files plus a small JSON overlay for Titan-specific fields (attribute group, locate values, virtual dimmer, highlight). See ADR-004.

**Alternatives considered:** own JSON format; Avolites `.d4` XML; QLC+ `.qxf`.

**Reasoning:** GDTF is the open industry standard with the largest library (GDTF-share); Avolites itself imports GDTF since Titan v17. Writing our own format means writing our own library, which is the one thing a two-person project cannot do.

**Reversal trigger:** GDTF parsing turns out to be unreliable for common entry-level fixtures, or the overlay grows into a full format of its own.

## 2026-10-16 — Controllers speak Mackie Control first

**Decision:** The first control-surface driver implements Mackie Control Universal (MCU). BCF2000 runs in MC mode. A generic MIDI note/CC mapping is the second driver. See ADR-003.

**Alternatives considered:** custom CC mapping per controller; HUI.

**Reasoning:** MCU gives 10-bit faders, motor feedback, button LEDs and encoder rings under one protocol, and works unchanged with BCF2000, X-Touch, X-Touch Compact and iCON. One driver, whole family.

**Reversal trigger:** MCU's fixed 8-channel bank model gets in the way of configurable fader counts in a way that cannot be solved with bank offsets.

## 2026-10-16 — Engine runs as a separate headless process

**Decision:** The engine is a daemon; the macOS app is a thin client over local IPC. See ADR-002.

**Alternatives considered:** single process with engine thread.

**Reasoning:** Show-proof requirement: a UI crash or hang must not touch DMX output. Also enables remote UIs later.

**Reversal trigger:** IPC latency measurably hurts fader feel (> ~10 ms end-to-end) and cannot be fixed with a lighter transport.

## 2026-10-16 — Rust engine, Swift/SwiftUI app

**Decision:** Engine and protocols in Rust; native macOS UI in Swift/SwiftUI built with SwiftPM and Command Line Tools only. See ADR-001.

**Alternatives considered:** all-Swift; C++/Qt (industry norm); C#/.NET (Titan, Onyx); Tauri/web UI.

**Reasoning:** The owner does not write the code himself, so a second language costs nothing in learning; the primary requirement is "must not crash", which favours Rust's error model over Swift's trapping unwraps; Rust has mature crates for sACN, Art-Net, serial, MIDI and GDTF. UI stays native for macOS feel.

**Reversal trigger:** FFI/IPC friction between the two languages dominates feature work.

## 2026-10-16 — 8 faders per page by default, count is configuration

**Decision:** `faders_per_page` defaults to 8 (BCF2000, X-Touch, nanoKONTROL all have 8); 10 or 16 are settings, not forks.

**Alternatives considered:** fixed 10 (Titan T3/Titan Mobile layout).

**Reasoning:** No affordable MIDI controller has 10 faders; two on-screen-only faders are the two you cannot find while busking.

**Reversal trigger:** none expected; the setting covers it.

## 2026-11-05 — While building a list, the stage's tools do their normal work

**Decision:** From Create List or Create Chase until it ends, fixture tiles, group tiles, palette cells and the command line do their normal action; only a handle stores, a cue row is refused (CUE-62, amends UI-42).

**Alternatives considered:** keep UI-42 as it is (fixtures refused, a palette tap records), or let any other tap end the building.

**Reasoning:** Titan's flow changes the programmer between cues; the spec left open how the next look is made. Owner's choice in the REC-12 build.

**Reversal trigger:** operators store into a handle by accident because a tile no longer looks armed.

## 2026-10-16 — Repo language English, conversation Dutch

**Decision:** All files in the repo are English (open-source audience). Conversations with the owner are Dutch; CLAUDE.md says so.

**Alternatives considered:** all Dutch.

**Reasoning:** Contributors and fixture-library ecosystem are international.

**Reversal trigger:** project stays private indefinitely.
