<p align="center">
  <img src="assets/logo.svg" width="112" alt="Potato logo: a pixel potato">
</p>

<h1 align="center">Potato</h1>

<p align="center"><b>Run more for less.</b></p>

<p align="center">
  <a href="https://github.com/birchir/potato/releases/latest"><img src="https://flat.badgen.net/github/release/birchir/Potato?color=D9A35B" alt="Latest release"></a>
  <a href="https://github.com/birchir/potato/releases"><img src="https://flat.badgen.net/github/assets-dl/birchir/Potato?color=D9A35B&label=latest%20downloads" alt="Downloads of the latest version"></a>
  <a href="https://github.com/birchir/potato/stargazers"><img src="https://flat.badgen.net/github/stars/birchir/Potato?color=D9A35B" alt="GitHub stars"></a>
  <img src="https://flat.badgen.net/static/Windows/10%20%7C%2011/555" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://flat.badgen.net/static/license/MIT/555" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://github.com/birchir/potato/releases/latest"><b>Download Potato.exe</b></a>
</p>

<p align="center">
  <a href="https://youtu.be/60MhHW1o3L8"><img src="assets/thumbnail.jpg" width="820" alt="Watch the Potato trailer on YouTube"></a>
</p>

<p align="center">
  <img src="assets/screenshot.png" width="820" alt="The Potato window: the Overview, with a live picture of every alt, a CPU and RAM graph, and who is playing what">
</p>

Potato is one small Windows app that turns every Roblox client on your PC down to the minimum: lowest graphics, the
FPS cap you type, trimmed RAM and a lower CPU priority. That includes clients in other Windows accounts' RDP logins,
so a PC running alts in several RDP sessions gets them all from one window, each with its own settings.

On a PC running 4 clients, one click of **Free Roblox RAM** freed 3.4 GB.

## Install

1. Download `Potato.exe` from the [latest release](https://github.com/birchir/potato/releases/latest).
2. Run it. Windows warns about apps that aren't signed yet: click **More Info**, then **Run Anyway**.
3. Say yes to the admin prompt. Potato needs it to reach Roblox in other accounts' RDP logins.

Closing the window minimizes it to the taskbar and Potato keeps working. Quit Potato (right-click its tray icon, or in Settings) really closes it. New versions install themselves from the banner at the top.

## What it does

| | |
|---|---|
| **Lowest graphics and an FPS cap** | Uses Roblox's own Graphics Quality and Maximum Frame Rate settings, per account, and puts them back every time Roblox rewrites them. Some macros set their own FPS each time they open Roblox, so set it there too. |
| **Even Lower Graphics** | Every Fast Flag Roblox still accepts that lowers quality: lowest textures, no grass, blockier shapes, a gray sky and frozen lighting. |
| **Free RAM** | Moves RAM Roblox isn't using out of the way, on a timer or a click, and clears the files Windows keeps in RAM when it gets full. |
| **Play alts inside Potato** | The Overview shows every alt live. Click one and it fills the window, ready to play, and one click switches to the next. Alts nobody is looking at only send a picture now and then, which costs a fraction of the CPU, while everything in them keeps running at full speed. |
| **Overview** | What Roblox uses of the PC's CPU and RAM, graphed, with every client's game, avatar, RAM and CPU. |
| **CPU control** | Priority, a hard CPU limit per client, its own CPU cores and Windows 11 Efficiency Mode. On Windows 11, Fewer Wake-Ups stops Roblox waking your CPU hundreds of times a second. RDPs and AutoHotkey can get their own cores, away from Roblox. |
| **Optimize** | One Optimize Now button turns on freeing Roblox's RAM every 5 minutes, Windows' High Performance plan, Smoother RDPs (Windows' Remote Desktop picture and connection settings for laggy alts), Lighter RDPs and Fast Startup off. Lighter RDPs turns off OneDrive, Phone Link, background apps and game recording in your alts and frees the RAM Windows holds in them. It never changes your own login, and turning it off puts every setting back. Each one has its own switch to turn it back off. CPU boost off and separate CPU cores for RDPs are listed apart under Optional, and Optimize Now leaves them alone. A setting that lets your PC run less or use more CPU is marked Lowers Performance. |
| **Stop Windows Updates** | Stops Windows updating and restarting by itself, so an update can't undo alts signing in together, and keeps it stopped. The Microsoft Store can't install or update apps until you undo it. |
| **Restart into the same server** | Closes clients and reopens each one in the server it was in, public or private. On a click, every few hours, or when a client grows past a memory limit you set. |
| **Clean up after outages** | One Client Only closes the older copy when a second Roblox opens on the same account. Rejoin After A Crash reopens a client that closed by itself. |
| **Open maximized** | Every Roblox window fills the screen with its title bar kept, in every RDP login. |
| **Discord reports** | Posts each account's RAM, CPU, uptime, freezes and restarts to a Discord webhook, with a screenshot of each RDP's Roblox. |
| **RDP alts** | Allow Multiple RDPs, so all your alts can be signed in at once. It uses [TermWrap](https://github.com/llccd/TermWrap) (MIT), downloaded from its GitHub release and checked against a fixed SHA-256, so Windows updates don't undo it. Potato makes new alt accounts, opens each one with no password box, and puts a shortcut for each on your desktop, at 1366x768, 1800x768 or 1920x1080. Alts' passwords never expire, so they can't get locked out. Lag And Picture has TCP instead of UDP, 60 FPS, picture quality, compression and hiding alts from the sign-in screen, and there are repairs for alts that won't connect. |
| **Set Up** | Step by step from a new PC to alts signed in to Roblox: how many this PC can run, a restore point, the alts, and Roblox installed in each one. You sign in on Roblox's own screen. |
| **Fix Frozen Alts** | Notices when an alt stops responding, connects it again, and restarts it if that doesn't help. An alt whose screen is just standing still is left alone. |
| **Private servers** | Save private server links under a name, pick one for each alt, and send it there with one click. |
| **Upload cap and timer** | Limits how fast Roblox uploads on a slow connection, and turns the PC off at a time you pick. |

## Is it safe?

Potato never asks for your Roblox login and never reads your cookie. It only reads which Roblox account is signed in on each Windows account, to show its avatar. It doesn't inject into Roblox, read its memory
or unlock its frame rate. It changes Roblox's own settings files and uses the same Windows features as Task
Manager. Every file it changes gets a backup first, and **Undo Everything
Potato Changed** puts them all back. Before its first change to Windows, Potato has Windows save a restore point.
**Uninstall Potato** in Settings puts Windows' settings back to their defaults and deletes Potato.

It works alongside macros that read the screen. Lowest Graphics and an FPS cap of 25 or more are the settings those
macros ask for themselves. Leave Even Lower Graphics off on an account a macro runs, since it changes how the game looks.

## How it works

- **Settings:** each account's `AppData\Local\Roblox\GlobalBasicSettings_*.xml` (`SavedQualityLevel`,
  `GraphicsQualityLevel`, `FramerateCap`, `Fullscreen`). Potato only edits values already in the file, and only while
  that account's Roblox is closed, since Roblox writes the file when it exits.
- **Even Lower Graphics:** `ClientAppSettings.json` in each Roblox version folder, and in the
  `Modifications` folder of launchers that keep their own copy. Only flags on Roblox's
  [allowlist](https://devforum.roblox.com/t/allowlist-for-local-client-configuration-via-fast-flags/3966569),
  since Roblox ignores the rest. Your own flags stay. Turning it off, or turning Potato off for the account, takes
  Potato's flags out again; a Roblox that's already open drops them the next time it starts. Roblox no longer accepts the old render-resolution flags, so
  Even Lower Graphics can't make the game pixelated.
- **RDP logins:** Windows only lets a program move windows, play with audio and take screenshots in its own login. So
  Potato keeps a copy in `C:\Program Files\Potato` and adds itself to Windows' startup programs (you can see it and turn
  it off in Task Manager), which runs `Potato.exe --helper` in each login. The helper maximizes, mutes, counts freezes,
  takes screenshots, reopens clients there and opens the alts you picked when you sign in.
- **Alts inside Potato:** each one is Windows' own Remote Desktop control in a small process of its own
  (`Potato.exe --view`), so one that hangs can't take Potato down. Its connection goes through Potato on this PC, which
  reads the picture every half second for a preview and every 5 seconds when nobody can see it. While Potato is closed,
  each open alt is a normal window.
- **Frozen alts:** Windows sends no picture while nothing moves, so after 30 quiet seconds Potato's helper in the alt draws
  a dot. Only an alt whose dot never arrives counts as frozen.
- **Restarts:** a public server comes from the client's own log (its last `Joining game` line, so teleports are
  followed), a private server from the link code in the command line it started with. The login ticket in that
  command line is never read out or stored. The helper then opens Roblox's own join link
  (`roblox://experiences/start?...`).
- **CPU and memory:** `SetPriorityClass`, `SetProcessAffinityMask`, job-object CPU caps and Efficiency Mode on each
  client; `EmptyWorkingSet` and `NtSetSystemInformation` for memory; a Windows QoS policy for the upload cap.
- **Updates:** the app checks GitHub's latest release every 10 minutes, downloads `Potato.exe`, checks it against the
  release's SHA-256 and restarts into it.

## Build

```powershell
cargo test --lib
cargo build --release
```

The settings logic is plain Rust and its tests run on any OS. Off Windows the app builds against fake accounts
(`src/system_demo.rs`), so `cargo test --test window -- --ignored` draws the real window to `target/window-*.png`
(needs a GPU, or a software Vulkan driver like lavapipe). The logo is a pixel map in `assets/logo.txt`;
`python scripts/icons.py` redraws the icon files from it.

## License

MIT. Not affiliated with Roblox Corporation. Geist and Geist Mono fonts, under the SIL Open Font License. Phosphor icons, under the MIT License
(`assets/fonts/OFL.txt`).
