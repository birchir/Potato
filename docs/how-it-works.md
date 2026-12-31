# How Potato Works

What Potato changes on your PC, and how. The main page is the [README](../README.md).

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
  reads the picture every half second for a preview and every 5 seconds when nobody can see it. What that costs is measured
  in [benchmarks](benchmarks.md). While Potato is closed,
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
