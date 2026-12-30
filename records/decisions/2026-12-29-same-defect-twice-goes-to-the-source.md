# The same kind of defect twice goes to the source (ARV-20, owner)

**Decision:** the review stays as it is. When it finds the same kind of defect a second time in one subject, there is no next fix of one case: first a test that finds the whole kind, or a change of the design, which goes to the owner.
**Alternatives:** fewer or lighter reviews; two fix rounds for each PR whatever the findings are, as ARV-11 alone has it.
**Reasoning:** the reviews ran in the busiest weeks too (184 PRs merged from 8 to 16 December, 74 from 21 to 29 December, with about as many fixes), so they are not what holds the work up. What did was one subject, how light is let go and taken over, mended case by case since #650, with the review finding the next case each time. Random shows against a model find that kind in a minute.
**Reversal trigger:** writing the test takes longer than the cases it finds are worth, or the rule stops work on small defects.
