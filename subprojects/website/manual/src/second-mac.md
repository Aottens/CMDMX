# Operating from a second Mac

The console Mac stands at the back of the hall, and you want to program from the front row, or a second operator
wants to help. The CMDMX app on another Mac can open the console that runs on the first one, over the network: the
whole app, every window, live. What you do on one Mac shows on the other at once.

On this page **Mac 1** is the Mac that runs the show and sends DMX, and **Mac 2** is the one that connects to it.
The show, the engine and the DMX output stay on Mac 1. Mac 2 is a second screen and keyboard on the same console.

## Turn it on at Mac 1

Click **Network** in the rail, beside Remote.

- **Password**: 8 to 64 characters. It shows as dots and is never shown again, so type it each time you turn
  Network on.
- **Port**: 7322 unless you choose another (1024 to 65535).
- **Turn on** starts it. While it is on, the screen shows this Mac's name and its addresses, as Mac 2 types them,
  and the Macs that are connected, by name and address. **Turn off** closes every connection.

Network is kept by the engine, not in the show: opening another show keeps it, and after a restart it is on again.
It is set on Mac 1 only. On Mac 2 the Network and Remote screens say **Set on** Mac 1's name and have nothing to
edit, so no one at Mac 2 can change the password or switch the way in off.

If the port is taken by another program, the message line says so and Network stays off: choose another port.

## Connect from Mac 2

1. Make sure both Macs are on the same network. The first time, macOS asks whether CMDMX may use the local network:
   allow it.
2. Choose **File › Connect to a Mac…**. The sheet lists the consoles it finds on the network by name. When it finds
   none, type Mac 1's address from its Network screen, such as `192.168.1.20` (or `192.168.1.20:7322` for another
   port). A console listed in grey with *another release* runs a version that does not match: install the same
   release on both Macs.
3. Type the password and click **Connect**. A wrong password says **Wrong password** in the sheet, and nothing else
   changes. After five wrong tries Mac 1 asks you to wait 30 seconds.

Connected, Mac 2 stops its own engine, so only Mac 1 sends DMX. The status bar reads **On** with Mac 1's name in
blue, and the window title says it too. Mac 1's Network screen lists Mac 2, and both Macs' message history says
that it connected.

Mac 2 keeps the password in its Keychain, and the next launch connects to the same console again by itself.
**File › Use this Mac's engine** ends it: Mac 2 disconnects and starts its own engine again, and the next launch
starts on it. While Mac 1 cannot be reached, the status bar has a **Use this Mac's engine** button that does the same.

## One console, two Macs

Both Macs work on the same console, as two people at one desk:

- **One programmer and one selection.** Fixtures selected on Mac 2 are selected on Mac 1 too, and a wheel turned on
  either Mac changes the same programmer. Agree who programs.
- **One undo.** Undo on either Mac takes back the last change, whoever made it.
- **One page, one show.** Faders, Go, records, palettes and patch edits made on one Mac show on the other within a
  moment.
- **One lock.** Locked from either Mac, both show the lock cover and refuse every change; the code unlocks it from
  either. Lock without a code uses the code saved on Mac 1.
- **The assistant** runs on Mac 1. Its switch and banner show on both Macs and work from both.

What each Mac keeps for itself: the workspace and screen it shows, which windows are open and where, console mode
and keep-awake, the day theme, the keypad and Keys switches, and the Patch screen's options.

**Control surfaces stay on Mac 1.** A Stream Deck, the BCF2000 or an OSC tablet works for the console when it is
connected to Mac 1. Plugged into Mac 2 it does nothing. The on-screen deck works on both Macs.

## What waits for Mac 1

The shows live on Mac 1. On Mac 2 the Show screen says **Shows on** Mac 1's name, and Open, New, Save As, Rename,
Delete and Merge act there. Mac 2 keeps no copy.

**Import GDTF…** on Mac 2 reads the file from Mac 2's own disk and sends it along, up to 30 MB. A larger file says
to import it on Mac 1.

What needs a file or a window on Mac 1 is done at Mac 1. On Mac 2 these are grey, and their help says **Do this on**
Mac 1's name (in a menu, the item itself says so):

- media **Import…**, Replace… and Collect media (videos are too large to send);
- Show in Finder and Reveal in Finder;
- **Console › Show engine log**;
- **Window › CMDMXVIZ** (the visualiser reads the DMX on Mac 1).

**Report** on Mac 2 writes the report on Mac 1 and says where, in the message history, without opening it.

## When the network drops

Mac 1 carries on: its show, its output and its cues keep running, and its message history says that Mac 2 left.

Mac 2's status bar reads Mac 1's name and **offline: retrying**. It tries again every 2 seconds and logs in again
with the Keychain's password, and then shows the console as it is now. It does not start its own engine meanwhile,
so the lamps never get a second source. To stop waiting and work on this Mac's own show instead, press **Use this
Mac's engine** in the status bar. A Flash or Swop key held on Mac 2 when the network went stays held: let it go
on Mac 1.

**Quit** on Mac 2 asks first and says that Mac 1 keeps running. It never stops Mac 1's engine.

If Mac 1's password changed, Mac 2's next login is refused: it stops trying, so the old password cannot lock it out,
and the **Connect to a Mac** sheet opens with Mac 1's address filled in and **Wrong password** shown. Type the new
password and click **Connect**.

## Security

The connection is not encrypted. The password and the show cross the network readable to anyone on it who
listens, as with the [phone remote](remote.md). What keeps the console safe instead:

- Network is off until you set a password on Mac 1, and only Mac 1 can change or switch it off.
- After five wrong passwords from one Mac, it waits 30 seconds.
- Only Macs on the local network are served: a port opened on the router does not open the console to the
  internet, and no web page can reach it.
- The lock refuses every change from both Macs.

Use it on the venue's own network or a cable between the Macs, never on a public Wi-Fi, and use a password you use
nowhere else. Turn Network off when you do not need it.
