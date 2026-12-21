# Brand files

Copied unchanged from the brand repo, https://github.com/Aottens/colourmotion, `masters/` at commit 99e7196:

| here | brand repo master |
|---|---|
| `favicon.svg` | `cmdmx-16.svg` (16 px cut, no rivet) |
| `lockup.svg` | `lockup-cmdmx.svg` |
| `lockup-dark.svg` | `lockup-cmdmx-paper.svg` |
| `cmdmx.icns`, `cmdmxviz.icns` | same names (app icons) |

`make-images.sh <colourmotion checkout>` (macOS) remakes the copies and renders `favicon-32.png`,
`apple-touch-icon.png`, `og-image.png` and `social-preview.png`. Its output is committed, so CI renders nothing.
Never edit a copy by hand: change the brand repo and run the script again.

- Colours (WCAG contrast): L115 gel `#039773`, the CMDMX mark, a fill and not text: 3.24:1 on paper `#f1f0ea`,
  5.21:1 on ink `#0e0e10`. L132 `#0287d1`, CMDMXVIZ: 3.41:1 on paper, 4.95:1 on ink.
  Ink text on paper 16.89:1; paper text on GitHub's dark `#0d1117` 16.57:1.
- Clear space: 4 units of the 32-unit grid round the card or lockup.
- Minimum sizes: the rivet shows from 32 px (`favicon.svg` is the 16 px cut without it); below 48 px high the short
  lockup drops the byline.
- Typeface: Schibsted Grotesk (SIL OFL), set as paths, so no font is needed. The font and `fonts/OFL.txt` are in the brand repo.
- The social preview is uploaded by the owner in GitHub's settings (Settings › General › Social preview).

The full brand book is the brand repo's `index.html`.
