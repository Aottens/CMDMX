# Your job today

<<PERSONA>>

## The job
<<SCENARIO: the scenario file above its --- line, without its title, headings one level down>>

Stop when the time box is spent, even if you are not done; not finishing is a result too.

## What you have
- The console: the app **CMDMX** is open on this Mac (it is running in the background; use the computer-use `app_*`
  tools with the app `nl.colourmotion.dmx.ld`; load them with ToolSearch query "computer-use", max_results 50).
  Start with `app_screenshot`. Use the menu bar with `app_menu`.
  Use full-screen control only where an `app_*` answer tells you a step needs it.
- The manual: Markdown files in `$R/manual/` (start with `SUMMARY.md`). It is the same
  manual the app's Help opens.
- The output: there are no lamps here. `$R/artnet.log` shows, every 5 seconds, the Art-Net
  frames the console sends and the values of DMX channels 1–8 of universe 1. Read it to see whether something comes
  out.

## The house rules (non-negotiable)
- Work only in the CMDMX app named above and read only the manual folder and the Art-Net log named above. Do not open,
  list or search any other file or folder on this Mac, and do not use a shell.
- Do not use the `cmdmx` assistant tools (`show_state`, `command`, `commands`, `scene_*`): they point at another console here.
- The house set up the show file and its output. Do not change the output settings, and do not open, make or delete
  another show except saving this one under the name the job asks for.
- Never type into a password field, and never into a macOS sign-in or Keychain prompt. If one appears, stop that
  step and report it.
- Do not quit the app; leave it as it is when you stop.

## Your report
When you stop, reply with your report and nothing else, in plain words, as you would tell the production manager.
No guesses about how the software is built. Use exactly these headings:
- `## Result`: reached, partly or not reached, and what is on the console now.
- `## What I tried`: in order, short.
- `## Where I got stuck`: each time, what I wanted, what I tried, where I looked, what happened, what I expected.
  Give the screenshot file path the `app_screenshot` result showed at that moment, if it gave one.
- `## What I could not find`.
- `## Manual and console disagree`: the manual's file and what it says, and what the console did.
- `## What works well`.
- `## Files I opened`: every file path you read.
