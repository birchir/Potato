<p align="center">
  <img src="assets/logo.svg" width="96" alt="Potato logo: a pixel potato">
</p>

<h1 align="center">Potato</h1>

<p align="center">A free Windows app that makes Roblox use less of your PC, so you can run more alts at once.</p>

<p align="center">
  <a href="https://github.com/birchir/potato/releases/latest"><img src="https://flat.badgen.net/github/release/birchir/Potato?labelColor=222&color=555" alt="Latest release"></a>
  <a href="https://github.com/birchir/potato/releases"><img src="https://flat.badgen.net/github/assets-dl/birchir/Potato?labelColor=222&color=555&label=latest%20downloads" alt="Downloads of the latest version"></a>
  <a href="https://github.com/birchir/potato/stargazers"><img src="https://flat.badgen.net/github/stars/birchir/Potato?labelColor=222&color=555" alt="GitHub stars"></a>
  <img src="https://flat.badgen.net/static/Windows/10%20%7C%2011/555?labelColor=222" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://flat.badgen.net/static/license/MIT/555?labelColor=222" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://github.com/birchir/potato/releases/latest"><b>Download Potato.exe</b></a> ·
  <a href="#comparison">Comparison</a> ·
  <a href="#features">Features</a> ·
  <a href="#is-it-safe">Is It Safe?</a>
</p>

<p align="center">
  <img src="assets/screenshot.png" width="820" alt="The Potato window: the Overview, with a live picture of every alt, a CPU and RAM graph, and who is playing what">
</p>

Potato turns every Roblox client on your PC down to the minimum: lowest graphics, the FPS cap you type, trimmed RAM and a
lower CPU priority. That includes alts in other Windows accounts' RDP logins. You control them all from one window, and
each one has its own settings.

On a PC running 4 clients, one click of **Free Roblox RAM** freed 3.4 GB.

## Install

1. Download `Potato.exe` from the [latest release](https://github.com/birchir/potato/releases/latest).
2. Run it. Windows warns about apps that aren't signed yet: click **More Info**, then **Run Anyway**.
3. Say yes to the admin prompt. Potato needs it to reach Roblox in other accounts' RDP logins.

Closing the window minimizes it to the taskbar and Potato keeps working. Quit Potato (right-click its tray icon, or in Settings) really closes it. New versions install themselves from the banner at the top.

## Comparison

What each tool can do:

| | Potato | [Nexus Instance Manager](https://github.com/Noksispacking/nexus-instance-manager) | [RoALT](https://github.com/inspectsoftware/RoALT) | [Process Lasso](https://bitsum.com/) | [Mem Reduct](https://github.com/henrypp/memreduct) |
|---|---|---|---|---|---|
| Alts In Their Own Windows Logins | Yes | Yes | No | No | No |
| Plays Alts Inside Its Window | Yes | Yes | No | No | No |
| Saves Roblox Logins And Opens Them For You | No | No | Yes | No | No |
| Roblox Graphics And FPS Cap | Yes | Yes | Yes | No | No |
| Frees RAM | Yes | No | Roblox Only | Yes | Yes |
| CPU Cores And Priority | Yes | No | Yes | Yes | No |
| Slows Down Other Programs Hogging The CPU | Yes | No | No | Yes | No |
| Works On Programs Other Than Roblox | Partly | No | No | Yes | Yes |
| Price | Free | Free | Free | Free, Pro Is Paid | Free |

### Running An Alt

**Potato used less CPU than Nexus in every test.** This is the CPU it takes to run one alt. 100% is one CPU core, and lower is better.

| The Alt Is | Potato | Nexus 0.1.0 Beta 2 | Potato Uses |
|---|---|---|---|
| Hidden | **3%** | 18% | 84% Less |
| Shown As A Small Preview | **4%** | 12% | 69% Less |
| Being Played | **59%** | 83% | 29% Less |

Both ran on the same virtual machine, in different sessions on the same day. It had **no graphics card**. Nexus is built to use one, so expect it to do better on a PC that has one. We haven't
measured that yet.

### Running In The Background

What each app uses itself, minimized with Bee Swarm Simulator open:

| | Potato | RoALT 1.9.0 |
|---|---|---|
| Memory | **75 MB** | 194 MB |
| CPU, % Of One Core | About 1% | About 1% |

RoALT had no accounts added, so it wasn't looking after any game yet.

### Freeing RAM

**Potato freed the most RAM in both rounds.** One click with Bee Swarm Simulator open, on a PC with 8 GB. Each tool was tested twice.

| | Potato | Mem Reduct 3.5.2 | Process Lasso 19.2 |
|---|---|---|---|
| More Free RAM A Minute Later | **1.8 and 1.5 GB** | 1.0 and 1.1 GB | 0.6 and -0.1 GB |

Potato and Mem Reduct now clean the same things, and the first clean after a restart always frees more, so treat them as about
equal. Process Lasso leaves busy programs like the game alone on purpose. Its main job is sharing out the CPU, which this
doesn't test. What each tool uses in the background is in the full results.

Measured on 2026-12-31 on a Windows 10 virtual machine. [How it was measured, and every reading](docs/benchmarks.md).

## Features

### Roblox

| | |
|---|---|
| **Lowest graphics and an FPS cap** | Uses Roblox's own Graphics Quality and Maximum Frame Rate settings, per account, and puts them back every time Roblox rewrites them. Some macros set their own FPS each time they open Roblox, so set it there too. |
| **Even Lower Graphics** | Every Fast Flag Roblox still accepts that lowers quality: lowest textures, no grass, blockier shapes, a gray sky and frozen lighting. |
| **Free RAM** | Moves RAM Roblox isn't using out of the way, on a timer or a click, and does the same for every program when the PC gets full. |
| **CPU control** | Priority, its own CPU cores and Windows 11 Efficiency Mode. **Slow Down CPU Hogs** lowers the priority of programs that hog a nearly full CPU and puts it back once it calms down. It never touches Roblox, RDPs, macros, Windows or the program you're using. On Windows 11, Fewer Wake-Ups stops Roblox waking your CPU hundreds of times a second. RDPs and AutoHotkey can get their own cores, away from Roblox. |
| **Restart into the same server** | Closes clients and reopens each one in the server it was in, public or private. On a click, every few hours, or when a client grows past a memory limit you set. |
| **Clean up after outages** | One Client Only closes the older copy when a second Roblox opens on the same account. Rejoin After A Crash reopens a Roblox that closed by itself, in the private server you picked for that Windows user or the one it was in. |
| **Open maximized** | Every Roblox window fills the screen with its title bar kept, in every RDP login. |

### Alts

| | |
|---|---|
| **Play alts inside Potato** | The Overview shows every alt live. Click one and it fills the window, ready to play, and one click switches to the next. An alt you can't see only sends a picture every 5 seconds, while everything in it keeps running at full speed. RDPs already open in Windows' own Remote Desktop move in with one click, and Potato asks for the alt's Windows password if it doesn't have it. |
| **RDP alts** | Allow Multiple RDPs, so all your alts can be signed in at once. It uses [TermWrap](https://github.com/llccd/TermWrap) (MIT), downloaded from its GitHub release and checked against a fixed SHA-256, so Windows updates don't undo it. Potato makes new alt accounts, opens each one with no password box, and puts a shortcut for each on your desktop, at 1366x768, 1800x768 or 1920x1080. Alts' passwords never expire, so they can't get locked out. RDP Speed, under Performance, has TCP instead of UDP, letting alts use your graphics card, an older display driver for RDPs that crash with 3 or more open, and picture quality. Alts can be hidden from the sign-in screen, and there are repairs for alts that won't connect. |
| **Set Up** | Step by step from a new PC to alts signed in to Roblox: how many this PC can run, a restore point, the alts, and Roblox installed in each one. You sign in on Roblox's own screen. |
| **Fix Frozen Alts** | Notices when an alt stops responding, connects it again, and restarts it if that doesn't help. An alt whose screen is just standing still is left alone. |
| **Private servers** | Save private server links under a name, pick one for each alt, and send it there with one click. |

### Your PC

| | |
|---|---|
| **Overview** | What Roblox uses of the PC's CPU and RAM, graphed, with every client's game, avatar, RAM and CPU. |
| **Optimize** | **Apply Recommended Tweaks** sets everything up like the macro guides in one click: every account on Max Savings, 2 logical cores for each RDP, Roblox's RAM freed every minute, Windows' High Performance plan, Lighter RDPs, Low picture quality, minimized RDPs kept running and Fast Startup off. Lighter RDPs turns off OneDrive, Phone Link, background apps, game recording and see-through effects in your alts and frees the RAM Windows holds in them. It never changes your own login, and turning it off puts every setting back. Each one has its own switch to turn it back off. CPU boost always stays on. **Logical cores** are split by themselves while an RDP has Roblox open: your Robloxes share 2 for each RDP, and Remote Desktop and AutoHotkey get the last 2. Both numbers can be changed or turned off. What Things Cost says what each alt uses and what each setting saves. **Remove Windows Bloat** makes a restore point and opens the [Win11Debloat](https://github.com/Raphire/Win11Debloat) script, and **BIOS Settings** lists what to change for your Intel or AMD CPU. |
| **Stop Windows Updates** | Stops Windows updating and restarting by itself, so an update can't undo alts signing in together, and keeps it stopped. The Microsoft Store can't install or update apps until you undo it. |
| **Upload cap and timer** | Limits how fast Roblox uploads on a slow connection, and turns the PC off at a time you pick. |
| **Discord reports** | Posts each account's RAM, CPU, uptime, freezes and restarts to a Discord webhook, with a screenshot of each RDP's Roblox. |

## Is It Safe?

Potato never asks for your Roblox login and never reads your cookie. It only reads which Roblox account is signed in on each Windows account, to show its avatar. It doesn't inject into Roblox, read its memory
or unlock its frame rate. It changes Roblox's own settings files and uses the same Windows features as Task
Manager. Every file it changes gets a backup first, and **Undo Everything
Potato Changed** puts them all back. Before its first change to Windows, Potato has Windows save a restore point.
**Uninstall Potato** in Settings puts Windows' settings back to their defaults and deletes Potato.

It works alongside macros that read the screen. Lowest Graphics and an FPS cap of 25 or more are the settings those
macros ask for themselves. Leave Even Lower Graphics off on an account a macro runs, since it changes how the game looks.

[How Potato works](docs/how-it-works.md) lists every file and Windows feature it uses.

## Build

```powershell
cargo test --lib
cargo build --release
```

The settings logic is plain Rust and its tests run on any OS. Off Windows the app builds against fake accounts
(`src/system_demo.rs`), so `cargo test --test window -- --ignored` draws the real window to `target/window-*.png`
(needs a GPU, or a software Vulkan driver like lavapipe). The logo is a pixel map in `assets/logo.txt`;
`python scripts/icons.py` redraws the icon files from it.

## Help

Found a bug or have an idea? [Open an issue](https://github.com/birchir/potato/issues) and say which Windows version and
which Potato version you have.

## License

MIT. Not affiliated with Roblox Corporation. Geist and Geist Mono fonts, under the SIL Open Font License. Phosphor icons, under the MIT License
(`assets/fonts/OFL.txt`).
