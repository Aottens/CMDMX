# Easy on a tablet

The Easy view of a show ([Easy mode](easy.md)) also runs in a browser: on an iPad, another tablet, a phone or a
computer on the same network as the Mac. The volunteer walks around with the same large tiles, and the console stays
where it is. There is no app to install and nothing to build twice: what you put on the Easy view is what the tablet
shows, and nothing else of the console can be reached from it.

## Turn it on

1. Build an Easy view first, if the show has none ([Building the view](easy.md#building-the-view)). Without one the
   tablet says so and waits.
2. Click **Remote** in the rail. Under **Easy on a tablet** type a password of 8 to 64 characters and click **Turn on**.
   It is a password of its own: the phone's login under *Patch on a phone* does not open the tiles, and this one
   does not open the patch.
3. The screen shows the address, such as `http://192.168.1.20:7320/easy`, with a QR code. The code holds only the
   address, never the password.

The password and whether the page is on are kept by the engine on this Mac, not in the show, so they stay when you open
another show or restart. Up to 8 tablets can be connected at once; the screen says how many are.

## Connect the tablet

1. Join the tablet to the same network as the Mac. The page needs no internet.
2. Scan the QR code with the camera, or type the address in the browser, and log in with the password. The tablet
   remembers it, also when the engine restarts in the middle of a show.
3. On an iPad, tap **Share** and **Add to Home Screen**. *CMDMX Easy* then opens full screen, without the browser's
   bars. It asks for the password once more there.

Before a show, set up the tablet itself:

- **Settings › Display & Brightness › Auto-Lock** on **Never** (on older iPads under **General**), and the charger in. A page
  cannot keep the screen on by itself.
- **Guided Access** (**Settings › Accessibility**, on older iPads **General › Accessibility**) keeps a volunteer on the
  page: switch it on and set a passcode, open *CMDMX Easy* and press the Home or top button three times. The same three presses and the
  passcode end it. The page has no **Leave Easy** and does not ask for the Easy code: there is nothing behind it.

## What a volunteer sees

The bar on top shows the show name, the output dots, **Online** and the clock. Below it are the sections and tiles, the
same as on the console's Easy screen and always up to date with it: a look turned on at the Mac turns green on
every tablet.

- Tap a **look** or **Blackout** to turn it on or off; tap **Go** or **Back** on a cue list. A tile reacts when the finger
  lifts, so scrolling over the tiles changes nothing.
- Slide a **fader** or the **Grand Master** up or down, anywhere on its tile. It moves by the distance you slide, so a
  touch alone never makes the light jump, and it stops at its max.

| The page says | What it means |
| --- | --- |
| **Console offline: the lights stay as they are** | The connection is gone; the engine runs on and nothing on stage changes. Taps do nothing and are not kept for later. The page keeps trying, and comes back by itself. |
| **Console locked** | The console is locked at the Mac. Unlock it there. |
| **"…" has no Easy view.** | The show that is open now has no Easy view. |
| **Too late, tap again** | The network held the tap up for over 3 seconds, so the console ignored it. |
| **The view changed, tap again** | The view was edited at the console just before the tap. |
| **Too many devices** | Eight tablets are connected already. It goes on trying. |

## Shut a tablet out

Type a new password and click **Turn on** again: every tablet is logged out and has to log in with the new one. Do this
when a tablet is lost, or after an evening with people you do not know. **Turn off** closes the page for everyone.

## Which tablets work

- iPads from **iOS 9.3**, which includes the iPad 2 and the first iPad mini.
- Current Safari, Chrome, Firefox and Edge, on a tablet, a phone or a computer.

## Use the venue's own Wi-Fi

The page is not encrypted: anyone on the same network who listens can read the password, and could then press the tiles.
So use the venue's own secured Wi-Fi, not a guest network, and a password you use nowhere else. The page
answers only devices on the local network, never the internet. After five wrong passwords a device has to wait 30
seconds.

If the port is already taken by another program, the message line says so and the page stays off: choose another
**Port** on the Remote screen. The port is shared with the phone's patch page, so a new one disconnects every phone and
tablet.
