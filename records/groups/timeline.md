# The timeline and timecode (IDEA-05; spec P2-20)

The owner wants timecode soon: LTC, and a timeline CMDMX plays by itself (2026-12-16); phase 2, and no release waits for
it. Spec `timeline.md` TML-01..38, SHW-52, IPC-78 and ADR-016, after field research
(`docs/research/timecode-timeline.md`); approved by the owner 2026-12-16, every recommendation accepted.
Builds: TLB-01 alone (L; the engine's timeline on its own clock); TLB-02 alone (L; the song); TLB-03 alone (L; the
window); TLB-04 alone (M; recording, to be reverted alone); TLB-05 + TLB-06 (preset tracks, then Easy, the manual and the
run on the finished timeline; TLB-05 is the one M); TLB-07 + TLB-08 + TLB-09 (LTC as one behaviour across the layers;
TLB-08 is the one M; needs TLB-03 only, so it can go ahead of TLB-04). The owner's LTC run is gate 3 of TLB-09.
