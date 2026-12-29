# FIX-78

Status: done (2026-12-29, #665)
Size: M
Group: fixes
Spec: UI-79, IPC-31, LNK-07

Run of LNK-05 (`tests/manual/runs/2026-12-13-LNK-05.md`): Undo on Mac 1 of a group Mac 2 had just recorded asked "Undo Record group 5, done before this app opened? Undo again to go ahead": UI-79's guard counts only this app's own edits (`undoEarlier`, `subprojects/app/Sources/CMDMX/EngineClient.swift:1987`), so a step another client made while this app was open reads as from before it; LNK-07 says Undo on either Mac takes back the last change, whoever made it. The owner chose on
2026-12-29: keep asking twice, with a text that says who did it. The daemon numbers the steps and says who made each (IPC-31), the
app picks the text (UI-79).

## Built

The core's undo history numbers each step and keeps who made it; the daemon tags every command with its client (app, second Mac,
phone or tablet, assistant, surface) and publishes `step`, `last`, `run` and `by`. The app picks the text of the first Undo from
them. A fader move no longer counts as an edit of this app, so the question still comes when another client then records.
Tests `ipc_31_*` (core, link, surface) and `by` in the assistant and remote tests. By hand, with one app: the texts for the second Mac (a
network client), another program on this Mac, the assistant and "before this app opened", and no question after an own edit. Not
seen in the app: the view from the second Mac, and the texts for a phone and a surface (`tests/manual/two-macs.md`).
