# ZNB-06

Status: todo
Size: S
Group: zones
Spec: ZON-14, REL-17

The notarised app loads the user's NDI runtime: `cmdmx-media` signed with `com.apple.security.cs.disable-library-validation` in `make-dmg.sh`, as OBS's DistroAV is; REL-17 says no entitlements, so the owner decides first (`tests/manual/runs/2026-12-10-ZNB-05.md`, Open points). Needs the owner's word and VS8-08.
