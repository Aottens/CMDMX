# Cells without a Dimmer channel are not held at a Release (FIX-218, owner)

**Decision:** the part of #650 that held a cell without a Dimmer channel of its own at a factor while its master falls is taken out. Such a cell
goes as before #650 (PRG-47) and can get lighter at a Release, short of FX-108, until FIX-220 is built.
**Alternatives:** a third way to hold the cells in the same build, which would also have closed finding 2 of the review of #649.
**Reasoning:** two reviews in a row found new majors in that part, also in shows without a dip; the old behaviour is known.
**Reversal trigger:** FIX-220 is built and the random comparison of FIX-218 stays equal.
