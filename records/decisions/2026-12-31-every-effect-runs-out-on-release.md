# Every effect of a look that is let go runs out with its light (FIX-307, ENG-30, FX-108, owner)

**Decision:** on a Release a movement or colour effect shrinks to nothing over the release time, as the light and the dimmer effects do. By the same rule it
goes over the fade out when a playback group takes a look in fader mode 1 out, and it keeps its clock when it is fired again meanwhile.
**Alternatives:** it stops at once, as it did; only on a Release and not by a group, which would need an exception.
**Reasoning:** one rule for all that is let go; three exceptions left the engine.
**Reversal trigger:** an operator wants a movement to stop at once while its light still goes.
