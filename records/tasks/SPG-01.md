# SPG-01

Status: todo
Size: M
Group: control-surface-page
Spec: CTL-79..84, 86, 87, IPC-79

Core and daemon: the slots of any page, a page per MIDI device and Stream Deck with `page hold` and its own page keys, a fader window per held unit, Unfold, `state.json`, `control.page` and `held_pages`; tests `ctl_79_…` to `ctl_84_…`, `ctl_86_…`, `ctl_87_…`, `ipc_79_…`. A held button that lets go of what it pressed (CTL-83) is built (FIX-171), also over a channel window; here it needs only its `ctl_83_…` test on a held surface. Needs P1-48.
