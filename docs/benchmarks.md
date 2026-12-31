# Benchmarks

Potato next to other tools, measured on 2026-12-31. Every reading is here, including the ones Potato loses.

Potato's version numbers started again at 1.0.0 after this. The 1.11.1, 1.12.1 and 1.13.1 below are builds from before that.

## Running An Alt

Every reading, in % of one CPU core. Lower is better. Each one is an average over 40 seconds.

| The Alt Is | App | Reading 1 | Reading 2 | What Is Counted |
|---|---|---|---|---|
| Hidden | Potato 1.11.1 | 7.3 | 7.4 | All of Potato + Remote Desktop |
| Hidden | Potato 1.12.1 | 2.7 | 2.8 | All of Potato + Remote Desktop |
| Hidden | Nexus 0.1.0 Beta 2 | 17.6 | 17.5 | Its service and capture program + Remote Desktop |
| Small Preview | Potato 1.11.1 | 23.9 | 23.6 | The alt's own Potato programs + Remote Desktop |
| Small Preview | Potato 1.12.1 | 3.8 | 3.9 | The alt's own Potato programs + Remote Desktop |
| Small Preview | Nexus 0.1.0 Beta 2 | 12.5 | 12.5 | Its service and capture program + Remote Desktop |
| Being Played | Potato 1.11.1 | 30.9 | 30.8 | All of Potato + Remote Desktop |
| Being Played, Second Session | Potato 1.11.1 | 66.8 | 64.2 | All of Potato + Remote Desktop |
| Being Played, Second Session | Potato 1.12.1 | 58.8 | 58.6 | All of Potato + Remote Desktop |
| Being Played | Nexus 0.1.0 Beta 2 | 80.9 | 85.3 | Its service and capture program + Remote Desktop |

### How It Was Measured

- **The PC:** a Windows 10 Pro 22H2 virtual machine with 4 CPU threads (Ryzen 7 7735HS), 8 GB of RAM and no graphics card.
- **Same start:** each app ran on its own copy of the same disk, with one new alt at 1366x768 and the app's default settings.
- **Same work:** a full-screen moving picture in the alt that aims for 30 pictures a second. It isn't counted in the results.
- **The meter:** the processor cycles each program used. Task Manager's kind of CPU time read about 3 times too low here.

### What It Doesn't Show

- **No graphics card.** Nexus copies and decodes the picture on the graphics card when there is one. Here that work
  fell on the CPU, so its numbers should be lower on a normal gaming PC. That hasn't been measured.
- **No Roblox.** Roblox doesn't open inside an alt on a virtual machine. Roblox's own CPU use comes on top in both apps.
- **The apps' own windows.** Without a graphics card, drawing a window takes a lot of CPU. That is left out where it could be
  told apart: 40 to 41% for Potato's preview page, 239% for Nexus's preview page and 164 to 173% while playing in
  it. Potato's "Being Played" number includes its window.
- **Speed.** With Nexus's window open, the test picture ran at 20 to 28 pictures a second, against 30 to 31 in Potato.
- **Playing, measured twice.** Later the same day Potato 1.11.1 read 64 to 67% while playing, against 31% in the first
  session, and why isn't known. Nexus wasn't measured again, so only compare readings from the same session.
- **1.12.1, hidden.** Measured in the second session, 30 seconds each.
- **The preview.** Up to 1.11.1 Potato's small preview cost nearly as much as playing the alt when the picture never stopped
  moving. 1.12.1 fixes that. It was measured later the same day, in the same virtual machine.

### Three Alts, In And Out Of Potato

Three alts at once, two of them with a moving picture, averaged over 20 seconds on the same kind of virtual machine, with
an unreleased build after 1.13.1. Remote Desktop, Potato, Windows' desktop drawing and its remote service together, in %
of one CPU core.

| The Alts Are | Reading 1 | Reading 2 |
|---|---|---|
| In Windows' own Remote Desktop windows | 46.6 | |
| Inside Potato, hidden | 20.8 | 17.6 |

Roblox itself isn't counted.

## Freeing RAM

One click on each tool's clean button with Bee Swarm Simulator open. All numbers are in MB.

| Tool | Round | Free RAM Before | Free RAM A Minute Later | Change | Roblox Before | Roblox Lowest | Roblox A Minute Later |
|---|---|---|---|---|---|---|---|
| Potato 1.11.1 | 1 | 3787 | 4835 | +1048 | 2268 | 256 | 671 |
| Potato 1.11.1 | 2 | 3743 | 4761 | +1018 | 2374 | 292 | 770 |
| Potato 1.12.1 | 1 | | | +1845 | | | |
| Potato 1.12.1 | 2 | | | +1453 | | | |
| Mem Reduct 3.5.2, Next To 1.12.1 | 1 | | | +1029 | | | |
| Mem Reduct 3.5.2, Next To 1.12.1 | 2 | | | +1146 | | | |
| Mem Reduct 3.5.2 | 1 | 3945 | 5723 | +1778 | 2107 | 270 | 730 |
| Mem Reduct 3.5.2 | 2 | 4734 | 5927 | +1193 | 2152 | 302 | 701 |
| Process Lasso 19.2 | 1 | 3410 | 3982 | +572 | 2428 | 2378 | 2390 |
| Process Lasso 19.2 | 2 | 3848 | 3768 | -80 | 2110 | 1964 | 1751 |

What each tool uses itself, in the background with the game open, over 40 seconds (RoALT is [below](#potato-and-roalt)):

| Tool | CPU, % Of One Core | Its Own RAM |
|---|---|---|
| Potato 1.11.1 | 2.3 and 2.2 | 77 and 78 MB |
| Mem Reduct 3.5.2 | 0.04 and 0.03 | 3 and 3 MB |
| Process Lasso 19.2 | 4.9 and 4.7 | 18 and 18 MB |

### How It Was Measured

- **The PC:** the same kind of virtual machine as above. Each tool ran on its own copy of the same disk.
- **The buttons:** Free PC RAM in Potato, Clean Memory in Mem Reduct and Trim Now in Process Lasso, with default settings.
- **The routine:** a fresh game, then the tool in front, then time to settle, then one click. Process Lasso's first round
  used the game from after its install, which had been open for longer.
- **The CPU meter:** the same as above, with each tool's window closed.

### What It Doesn't Show

- **Potato 1.12.1 against Mem Reduct.** 1.12.1 cleans the same things Mem Reduct does by default. The two took turns on the same
  disk after one restart: Potato, Mem Reduct, Mem Reduct, Potato. The first clean after a restart always frees more, so
  Potato's first number flatters it. In the second round both started from 4.3 GB free, and they came out about equal.
- **Only two rounds each.** Windows' own programs come and go, so small differences mean little.
- **An extra click.** Potato's disk had one practice clean before round 1. That one freed about as much.
- **Different jobs.** Process Lasso is made for sharing out the CPU, not for freeing RAM. Its automatic RAM trimming is off by
  default and wasn't tested.
- **Speed in the game.** Freed RAM comes back as the game needs it. Whether the game runs better wasn't measured.

## Potato And RoALT

What each app uses itself, minimized, with Bee Swarm Simulator in front. Each reading is an average over 25 seconds.

| App | CPU, % Of One Core | All Its Memory | Of That, In RAM |
|---|---|---|---|
| Potato 1.13.1 | 0.9, 0.8 and 1.0 | 75 MB | 20 to 35 MB |
| Potato 1.13.1, While It Freed Roblox's RAM | 3.8 | 75 MB | 20 MB |
| RoALT 1.9.0 | 1.1 and 1.1 | 194 MB | 20 and 21 MB |

- **The PC:** the same virtual machine as above, on a copy of its disk. RoALT was counted with the browser programs it runs its window in.
- **CPU is a tie.** Potato frees Roblox's RAM every 5 minutes, and that brings its average up to about the same as RoALT's.
- **RoALT had no accounts.** Adding one means giving it a Roblox login, so it had no game to look after. It may use more with one.
- **Not tested:** RoALT's own RAM trimming, CPU limits and lower graphics, since they work on games it opened itself.
- **Windows open:** left out. Without a graphics card, drawing a window takes a lot of CPU in any app.
