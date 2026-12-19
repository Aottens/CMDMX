# The brand: brief (IDEA-88, phase 2)

Status: **draft, 2026-12-18; direction B (the gel book) chosen by the owner the same day (section 11).** A brief, not a spec: no criteria. It is what every later phase (territories,
marks, system, applications) is checked against. Research: `docs/research/brand-ecosystem.md`. Decisions: DECISIONS
2026-12-18. It stays here while IDEA-88 runs, beside the DECISIONS and IDEAS that track it; the masters and the brand
book live in `Aottens/colourmotion` (section 13). It moves there when IDEA-88 is done.

## 1. In one paragraph
Colourmotion makes three Mac apps for people who run light and pictures at live events: **CMDMX**, a lighting console;
**CMDMXVIZ**, a 3D view of the rig; **CMVERSE**, a presentation program. Each runs alone and does its whole job; together
they know each other. They are open, built to keep running when something fails, and made for the Mac. The brand has to
say that in one look: tools you can trust on a Sunday morning and at a festival, made with care by someone who uses them.

## 2. What we offer (the promises the brand carries)
| Promise | What is true today | What the brand may claim |
| --- | --- | --- |
| **Show-proof** | The engine runs in its own process; killing the app mid-show dropped no DMX frame; output holds the last good frame on any error. | "It keeps running." Never "never fails". |
| **Open** | Open source; GDTF, MVR, QLC+ fixtures; MIDI and OSC from any maker; works beside other makers' products. | Open formats, open code, no lock-in. |
| **Mac-native** | SwiftUI app, Apple Silicon and Intel; CMVERSE also comes to Windows later. | Made for the Mac first. |
| **A way of working** | CMDMX follows the workflow Titan operators know (descriptive mention only, BRD-25). | Familiar to people who learnt on a big desk. Never their name or look in the brand. |
| **Alone and together** | Each app is complete without the others (DECISIONS 2026-12-16). | A family you can adopt in part. |
| **Approachable** | Easy mode for volunteers; programming by asking the assistant; a manual in plain words. | Serious tools a volunteer can use. |

## 3. Audience
From the inside out:
1. **The volunteer** at a church or small venue: runs the service in Easy mode or from one cue list. Wants calm, clear,
   nothing that looks dangerous. Must not feel the brand is for someone else.
2. **The technical lead** of a church, school or theatre: programs the show at home, sets up the rig, trains volunteers.
   Chooses the software. Judges by trust and by how much time it saves.
3. **The freelance or professional LD** on a Mac: knows Titan, grandMA or Onyx. Judges in seconds whether a tool is a toy.
   The brand must pass that test, or the first two never hear about it from them.
4. **The maker community**: people who build the open desk, contribute fixtures and code. Want to see the craft.

## 4. Character: nuchter, precies, speels
The same three words as the desk (`subprojects/hardware`), so the hardware and the software are one family.
| Word | Means | Does not mean |
| --- | --- | --- |
| **Nuchter** (sober) | Plain words, few colours, nothing decorative, no hype; shows the product as it is. | Cold, grey, corporate, anonymous. |
| **Precies** (precise) | Every form explainable on a grid; real values (gel numbers, Kelvin, channel numbers); tight type. | Technical noise, data as decoration, a spec sheet. |
| **Speels** (playful) | One unexpected move per mark; light that moves when it may; a colour that is a real gel. | Cartoon, mascot, rainbow, jokes. |

## 5. Architecture (decided 2026-12-18)
- **Endorsed family.** CMDMX, CMDMXVIZ and CMVERSE each have a mark of their own, built on one grid, one typeface family and
  one colour system. "… by Colourmotion" is the endorsement; Colourmotion has a maker mark of its own.
- The names are written in capitals (BRD-01, BRD-26). The shared **CM** prefix is the family's spine; the marks may use it.
- Each mark must work alone (an app icon in the Dock, 16 px in a menu) and next to the others (the website, a slide).

## 6. Where form, colour and motion come from
Real things, not a mood board of other brands:
- **The desk:** anthracite body, walnut frame, off-white fader knobs, dark grey keys, a red grand-master knob, the group
  row *I P C G B E S FX* (memory of the desk's form, `cad/`).
- **Light itself:** LEE gel numbers and Kelvin whites (2700 K to 6500 K) as the source of colour; a gel's name and number
  may appear with its colour.
- **Time:** a fade, a crossfade, a cue going live: the products are about change over time, so the identity may move,
  but only the way a fade moves (no bounce, no spin).
- **The grid:** the fader pitch and the key grid of the desk as one possible module.

## 7. Do and don't
**Do:** explainable geometry; one typeface family with a monospace companion under an open licence; dark and light from
the start; real product screenshots in real use; real numbers; a gel's colour with its name.
**Don't:** see the ban list in `docs/research/brand-ecosystem.md` (generic AI and SaaS clichés; lighting and church
clichés; anything near Avolites or Titan, BRD-25).

## 8. How a proposal is judged
1. Readable at 16 px and still itself at 1024 px; works in one colour, on dark and on light.
2. Each of the three marks is recognisably its own app, and recognisably one family with the others.
3. Its construction can be told in two sentences on a grid.
4. It passes the critic (ban list and field scan only) and stands apart on the positioning map.
5. A volunteer would not be put off by it; a pro LD would not take it for a toy.

## 9. Deliverables (phases 4 to 7)
Mark sketches as a family at 16/32/1024 px dark and light; refinement (and the owner's choice of a human designer's
pass); the system (grid, type, colour, motion, icon rules for macOS 26) and a brand book; applications: the umbrella
website, social images, a one-pager, slide template, the desk badge. Masters live in the brand repo; the product repos
take their assets from it (BRD-21..24 for CMDMX).

## 10. Open questions for the owner
- ~~The brand repo's name~~: `Aottens/colourmotion`, public (owner, 2026-12-19).
- ~~The domain~~: colourmotion.nl, the owner's (owner, 2026-12-19). Open: where the site is served, GitHub Pages or
  the owner's Hetzner server, and what happens to the mail that runs on the current host.
- Is "speels" right, or is there a better third word? (Asked 2026-12-18, not answered yet; the brief keeps it.)

## 11. The chosen direction: the gel book (owner, 2026-12-18)
Board: https://claude.ai/artifact/H4jwqTwPKCUfjiaUxgiRgb. Not chosen: A, the instrument; D, the key grid; cut by the
critic: the plan from above in Kelvin whites.
- **Form:** a swatch from a LEE gel book, upright, with its rivet hole. Each app is one swatch with a cut of its own: a
  fader slot (CMDMX), a lens hole (CMDMXVIZ), a screen window (CMVERSE). The cut makes the mark, so it works in one
  colour; the gel and its number are the second signal. The maker mark stacks the three swatches with a fixed offset;
  where they overlap, the colours multiply as stacked filters do.
- **Type:** Schibsted Grotesk for words, Fragment Mono for numbers (gel numbers, cue numbers, values), both SIL OFL.
- **Colour:** L115 Peacock Blue (CMDMX), L132 Medium Blue (CMDMXVIZ), L110 Middle Rose (CMVERSE): hue from the LEE
  chromaticity in `subprojects/engine/gels/lee.json`, lightness set for use; light-table white (≈ RAL 9016) and ink
  (≈ RAL 9005). Gels are fills with a label, never text colour. At most two gels in one view, except the maker mark.
- **Motion:** a gel slides over another and the overlap changes with it, linear, as a crossfade.
- **Phase 4 must prove:** the three cuts stay distinct at 16 and 32 px in one colour (BAN-43); three gels together do
  not read as a rainbow (BAN-20); the swatch construction is told in two sentences on a grid (BAN-41).

## 12. The chosen mark: the card (owner, 2026-12-19)
Sketches: https://claude.ai/artifact/3i7spx8wtVJsQtB3qzUpXA. Not chosen: S, the strip (10–12 × 24: at 16 px the hole and
the window blur into one blob); Q, the tile (24 × 24: strongest at 16 px, but it stops being a swatch).
- **Construction:** a 32 grid in even units, so every edge lands on a whole pixel at 16 px. The card is 16 × 24 at
  (8, 4), corner radius 2; the rivet hole Ø 2 at (11, 6), top left, as a swatch hangs on its pin;
  it shows from 32 px (section 13).
- **Cuts:** fader slot 4 × 14 at (14, 6), round ends (CMDMX); lens hole Ø 12 centred at (16, 12) (CMDMXVIZ); screen
  window 12 × 6 at (10, 10), square corners (CMVERSE). At 16 px: 2 × 7, Ø 6 and 6 × 3 pixels.
- **Maker mark:** the three cards side by side, each with its cut, as a page of the book; the stack of section 11
  read as the field's generic "layers" glyph and is dropped. Overlap and multiply stay for motion, not for the mark.
- **Colour:** CMVERSE moves from L110 Middle Rose to **L128 Bright Pink** (#cd4f68 at OKLCH L 0.6): L110 turned
  brick-orange, near Avolites' red and ProPresenter's orange. With L115 (#039773) and L132 (#0287d1) every gel is at
  least 3.2 : 1 on light-table white, and at least 3.4 : 1 on ink and on the sketches' dark ground #24282b.
- **Phase 5 (refinement) must:** make the three cuts the products' own, not stock shapes (they can read as camera,
  screen, toggle), e.g. a real fader slot's proportions and a 16 : 9 window; draw a one-card maker mark for 16 px
  (the row of three is too busy there); draw the wordmarks as paths; build the `.icns` and the layered macOS icon.

### 12.1 The cuts, refined (owner, 2026-12-19; phase 5, round 1)
Options: https://claude.ai/artifact/16LgxWqdtwM1nM7FmWtY3K. These replace the cuts above.
- **CMDMX, two faders (F4):** two slots 4 × 16 at (10, 10) and (18, 10), each crossed by a fader knob of card colour,
  4 × 2, at different heights: (10, 16) and (18, 20). Every edge is even, so at 16 px: two 2 × 8 slots with 1 px
  knobs.
- **CMDMXVIZ, the lens (L1):** the hole Ø 12, now centred at (16, 14), clear of the rivet.
- **CMVERSE, now and next (W2):** the current picture 12 × 6 at (10, 8) and the next one 6 × 4 at (10, 16), as in the
  presenter view. At 16 px: 6 × 3 and 3 × 2.
- **Maker mark at 16 and 32 px (M1):** the blank card in ink with a larger rivet hole, Ø 4 at (12, 8). At 16 px each
  app has a cut and no hole (the rivet shows from 32 px), the maker a hole and no cut. From 48 px up (13) the maker mark
  is the three cards side by side.
- **Dropped by the critic:** a slot with a wide knob (a cross), a hexagon (off the grid), a hole over a floor line (a
  sun on the horizon), a picture over a bar (a monitor), two overlapping cards (the crop icon), three bands (a menu).

## 13. The system and the brand book (owner, 2026-12-19; phases 5 and 6)
Phase 5 ends without a human designer's pass (owner). The masters, their scripts and the brand book live in the public
repo https://github.com/Aottens/colourmotion (owner); the book is its `index.html`, viewable at
https://claude.ai/artifact/8QPLwAEm9QCsXasnmwHLeD (draft 1). A master is never edited by hand: `build.sh` makes every
file from the numbers in its `scripts/`. These rules amend sections 11 and 12:
- **Sizes:** the mark's edges sit on even units, so they land on whole pixels at every multiple of 16 px. The rivet's
  top and bottom sit on odd units: sharp at multiples of 32 px, half a pixel soft at 48 px, which is accepted. It
  shows from 32 px; at 24 px it is 1.5 px across, too small to read as a hole. Below 48 px the maker mark is
  the one blank card (M1), from 48 px the row of three, 2 units apart. Clear space: 4 units round the card or lockup.
- **Wordmarks:** Schibsted Grotesk as paths, kerned from the font, tracking +0.02 em; names in 800 caps, "by
  Colourmotion" and "Colourmotion" in 600 mixed case. The lockup puts the name (cap 9) and byline (cap 4.5) beside the
  card, 6 units away, the text block centred on it; below 48 px high the short lockup drops the byline.
- **Colour:** each gel in three steps at OKLCH L 0.93 (tint), 0.6 (gel) and 0.35 (deep), on paper #f1f0ea, ink
  #0e0e10 and the dark ground #24282b. A gel is a fill, not body text; tint on ink and deep on paper carry text
  (at least 9.5 : 1). In a product view at most two gels; one app, one gel, named by gel number, never by LEE's colour
  name. On a photo a mark stands on a paper, ink or dark plate. Warnings use the system colours: the brand has no red.
- **Type:** Schibsted Grotesk 800/600/400 for words, Fragment Mono for numbers, sizes 13 · 15 · 17 · 20 · 26 · 40 ·
  64. The apps keep the system font (SF) as a chosen exception; the brand type is for the website, print and the
  About windows. The brand repo carries Schibsted Grotesk's file; Fragment Mono's joins it before anything ships.
- **App icons:** the mark on paper, flat, one background and one shape; macOS adds its own shape and glass. The `.icns`
  is built with `iconutil`; the layered `.icon` waits for Icon Composer, which needs Xcode (not installed).
- **Motion:** one gel slides over another, linear, 400 to 800 ms; no bounce or spin; reduced motion keeps the still mark.
- **Voice:** plain, precise, a little playful; say what happens with the number in it ("Go fades cue 12 in 3
  seconds"), never hype ("Unleash stunning lighting effects!").
- **Not done yet:** the site's hosting (section 10); a licence for the marks and scripts (the repo reserves all rights until
  one is chosen; IDEA-21); phase 7, the applications.
