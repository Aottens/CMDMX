# ADR-015: Zones are a composed canvas on the plan, played as a fixture; media is decoded in a helper

**Status:** accepted (owner, 2026-12-10: "Akkoord, alles", every recommendation of P2-14)
**Date:** 2026-12-10
**Origin:** IDEA-63 (owner 2026-12-10: the pixel effects feel like an FX engine; a DyLOS as Onyx has it), IDEA-58
**Amends:** ADR-014: its reversal trigger is met ("one picture over several selections at once, a canvas that does not
follow the members"); pixel effects stay as a shape kind, zones are added beside them

## Context
ADR-014 made a pixel effect a shape kind whose picture is sampled at its members' places, scaled into their bounding
box. That gives quick moving looks, but not a picture composed in layers and laid over a part of the stage that stays
put when fixtures move, nor video or a live picture. Onyx DyLOS draws zones on the 2D plan, stacks content in slots and
plays a zone as a multi-part fixture through cues; the owner wants that, extensive and easier to use, with NDI so the
church rig can follow the projector.

## Decision
1. **A zone is a rectangle on the plan** with its own canvas; its members are the placed fixtures and cells inside it.
2. **A zone is a fixture**: a handle, a profile the daemon makes, attributes per layer; programmed, recorded, faded,
   released and mastered as any fixture. No media playback of its own.
3. **Layers of any content in one stack**, up to eight, blended in linear RGB with alpha; the core samples only the
   members' points per tick.
4. **The zone sits between the playbacks and the programmer** in the merge, by its Intensity and the picture's alpha.
5. **Video and NDI are decoded in `cmdmx-media`**, a Swift helper the daemon starts and watches, frames through shared
   memory; the core takes frames as input. The NDI runtime is the user's install, never shipped.
6. **Video files live in a media folder** found by hash; images stay in the show.

## Consequences
- Every playback feature works on zones with no new playback code; the Composer is a view over programmer values.
- A second process to ship, sign and watch; a decoder crash holds the last frame instead of stopping DMX.
- Shows reference files outside the show file: moving a show needs its media (a later *Save with media*).
- Two ways to make a moving picture (pixel effects and zones): the manual says when to use which.

## Alternatives considered
- **Extend pixel effects with layers** (FX-91's blends): rejected by the owner (answer 2: a composer, extensive).
- **A media playback of its own** (Titan's Pixel Mapper keeps its own playback): a second set of fades and rules.
- **Decode in the daemon with FFmpeg**: a large C dependency in the process that drives DMX.
- **Ship the NDI library**: licence terms to settle before every release; DistroAV also asks for the runtime.

## Reversal trigger
Operators need a zone on more than one plan at once, a canvas that is not a rectangle, or media the helper cannot
decode within 100 ms.
