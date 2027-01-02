# HAZ-01

Status: todo
Size: M
Group: haze
Spec: LIB-52..56, SHW-53

Core and show: the haze level and its fan from QLC+ and GDTF files and back, what Locate, Highlight, Rem Dim, `@`, the Plan and CMDMXVIZ do with it, the channel type and the flag in a profile, the next schema; tests `lib_52_…` to `lib_56_…`, `shw_53_…`. Needs the spec approved.

The `ignore_masters` part of SHW-53 is built (CMP-01, schema 36); the schema step here is for `haze` only.

The masters darken the light itself of a lamp without a dimmer (ENG-34, CMP-01). What counts there as "no dimmer" is any HTP attribute of group I, so once a haze level and its fan are HTP
that test must leave them out (LIB-52..54), in the engine and in the message of PAT-54: a hazer with LEDs of its own would otherwise keep them lit in a blackout.
