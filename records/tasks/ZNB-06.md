# ZNB-06

Status: blocked: VS8-08, the Apple Developer account (around 1.0)
Size: S
Group: zones
Spec: ZON-14, REL-18

The notarised app loads the user's NDI runtime: `cmdmx-media`, and nothing else, is signed with
`com.apple.security.cs.disable-library-validation` in `make-dmg.sh`, as OBS's DistroAV is; `check-dmg.sh` checks it (REL-18). The
owner said yes on 2026-12-29. Found in `tests/manual/runs/2026-12-10-ZNB-05.md`, Open points.

## Owner
Nothing now: it can only be tried on a notarised build, so it waits for the Apple Developer account (VS8-08).
