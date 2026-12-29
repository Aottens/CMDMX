# FIX-78

Status: doing
Size: M
Group: fixes
Spec: UI-79, IPC-31, LNK-07

Run of LNK-05 (`tests/manual/runs/2026-12-13-LNK-05.md`): Undo on Mac 1 of a group Mac 2 had just recorded asked "Undo Record group 5, done before this app opened? Undo again to go ahead": UI-79's guard counts only this app's own edits (`undoEarlier`, `subprojects/app/Sources/CMDMX/EngineClient.swift:1987`), so a step another client made while this app was open reads as from before it; LNK-07 says Undo on either Mac takes back the last change, whoever made it. The owner chose on
2026-12-29: keep asking twice, with a text that says who did it. The daemon numbers the steps and says who made each (IPC-31), the
app picks the text (UI-79).
