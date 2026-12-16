# Building and testing the app on Linux and Windows

Part of this project's agent notes (`CLAUDE.md` points here); these rules are as binding as that file.

- The app (`app/`, egui) is in the root workspace and builds on each machine with plain cargo; build its packages on
  its machine in a throwaway worktree of the pushed branch
  (`~/Projects/wt-hdm-linux-<topic>`, `%USERPROFILE%\Projects\wt-hdm-windows-<topic>`), then remove it. Name it
  after your task: sessions sharing one folder removed it under each other's builds (2026-11-10).
- Linux: `sh linux/scripts/build-linux.sh --install` (or `--test-flatpak` for a test copy with its own id and list)
  runs flatpak-builder as the Flathub app `org.flatpak.Builder` (there
  is no `flatpak-builder` command on the Linux machine); Rust comes from the `rust-stable//25.08` SDK extension. For fast
  compile loops, run cargo inside the SDK with a kept target folder: `flatpak run --filesystem=home --share=network
  --command=sh org.gnome.Sdk//49 -c "export PATH=/usr/lib/sdk/rust-stable/bin:\$PATH
  CARGO_TARGET_DIR=\$HOME/.cache/hdm-check-target; cargo build --release -p hdm-app"` (check.sh's folder, which worker-disk.py keeps under its cap; never a folder of your own). Check the
  window in dunkelherzmann's signed-in session on screen, where he can watch (his rule, 2026-11-27: "I prefer being able to
  see what's happening when it happens"), not in a virtual or headless compositor; read it with Master Control's
  `screenshot`, or `--capture FILE`.
  Paths given to the Flatpak (`--capture`, `HD_DATA_DIR`) must be under the home folder: the sandbox has its own
  `/tmp`, so a picture "saved" to `/tmp` never appears on the host.
- Keep on Top's GNOME helper (`linux/gnome-extension/`, built into the app, which installs it): GNOME loads a new extension only at
  login, so test it with a real log-out in his session: `gnome-session-quit --logout --no-prompt`; GDM logs dunkelherzmann
  back in by itself (automatic and timed login are on, his choice, 2026-11-27) and Master Control answers again in
  about 45 s. Windows started through Master Control before the log-out are gone after it, and one started just after
  the login closed again within a minute (Files quit, the app's window closed): start test copies once Master Control
  has been back a minute. The helper's `IsAbove(app_id)` says whether an app's windows are kept above; afterwards
  `UninstallExtension` over org.gnome.Shell.Extensions and take the uuid out of `enabled-extensions`. Don't use a
  headless `gnome-shell` under `dbus-run-session` instead: he can't see it, it writes his real dconf database, and
  its document portal unmounts his session's `/run/user/1000/doc` when it quits (fix:
  `systemctl --user restart xdg-document-portal`). Bump `shell-version` in its `metadata.json` when GNOME gets a new
  major version, or GNOME refuses to run it.
- Commands on the Linux and Windows machines go through Master Control: `mc-exec linux|windows "…"` (its exit code is
  the command's; long output keeps only its end), and `mc-exec MACHINE --put LOCAL REMOTE` / `--get REMOTE LOCAL`
  copy files (absolute paths: `echo %USERPROFILE%` gives the Windows home). Windows tests with several steps: write a
  `.ps1` file, copy it over and run it with `-ExecutionPolicy Bypass -File`. The shell there is `cmd`: chain commands
  with `&&`, never `;` (it became part of a file name). Inline `cmd` one-liners lose PowerShell's quotes. Start processes with `Start-Process -PassThru` and stop them by that id, never by name: dunkelherzmann's own copy
  and browser run there too. The worktree may have been removed by another session: check it exists first. Make the
  script remove an existing worktree before `git worktree add`, and print the commit it builds (`git log --oneline
  -1`): when `add` fails on a leftover folder, the build silently tests the old branch (pictures from it misled #75).
  A copy started through Master Control's `exec` runs elevated in the desktop session, and while it runs its locked
  `dist\` .exe leaves the worktree half-deleted. Stop it through Master Control, and never with
  plain `taskkill /PID n`: without `/F` that sends WM_CLOSE, which only hides Herb's DM to the tray, so the copy
  keeps running and keeps the .exe locked. Use its Quit, or Master Control's `kill` (2026-11-18).
  On Windows a fresh worktree gets `.agents` and `.claude` skill junctions into `~/.agents/library`, so `git worktree
  remove` unregisters it but leaves the folder: remove each junction with plain `rmdir` (no `/s`, and never PowerShell's
  `Remove-Item -Recurse` through one), then the empty folders (2026-12-05).
- Windows: `powershell -ExecutionPolicy Bypass -File windows\scripts\package-windows.ps1` builds the app and `hdm.exe`
  into `dist\` and the installer (`-Test` makes a test copy's installer, with its own id, name and
  folder, which installs beside his app). Scripts are blocked on the Windows machine, so every `.ps1` runs with
  `-ExecutionPolicy Bypass`, which lifts the block for that one run without changing the system setting.
  Paths with "Herb's" in them don't survive `mc-exec windows '…'`: the apostrophe ends the shell's quoting and
  vanishes, so a command made a new "Herbs Download Manager" folder. Put such steps in a `.ps1` (`Join-Path
  $env:LOCALAPPDATA "Herb's Download Manager"`), copy it over with `mc-exec windows --put` and run that.
  The installer is Inno Setup 6 (`windows/installer`, Inno Setup in `~/.agents/config/tools.json`).
  To see SmartScreen, mark the file as downloaded (a `Zone.Identifier` stream with ZoneId=3) and double-click it in
  Explorer: started from a terminal, Windows shows the older "unknown publisher" warning instead.
  To update his installed copy, run the setup with `/VERYSILENT /SUPPRESSMSGBOXES /CLOSEAPPLICATIONS
  /RESTARTAPPLICATIONS` and check its exit code (5 = it couldn't close the app, and the old files stay). Started from
  master-control's `exec` the installer runs elevated and so does the copy it reopens: close that copy (WM_QUERYENDSESSION
  then WM_ENDSESSION to its window) and open it again with `explorer.exe "<path>"`, which starts it as him.
  A screenshot taken right after a menu opens catches Windows' fade-in, and a dark menu looks pale: wait a second
  before judging its colours (a "light tray menu" bug was logged by mistake that way, 2026-11-17). To open the tray
  menu, right-click its icon with Master Control.

- **Removing a build worktree on Windows:** skill junctions (`.agents\skills`, `.claude\skills`) can appear in it, and
  `git worktree remove --force` then leaves the folder behind. Take each junction off with `cmd /c rmdir <junction>`
  (the link only) and the emptied folders with `rmdir`; never a recursive delete through them, which can reach the
  library they point at (2026-12-05).
- **A Windows "could not execute process … (os error 32)" or LNK1104 in `scripts/check.sh`** means something else is
  using the shared check build folder; it is not a test failure. Run it again. Killing a command on the Mac never stops
  what it started on a worker: stop its job with Master Control's `kill`. A check does that for its own run when it is
  stopped, and, holding the machine's slot, for any left there (`scripts/check-worker.sh`, 2026-12-06). So don't run
  your own cargo in `hdm-check-target`: the next check stops it.
- **Is his Linux copy running?** `flatpak ps` also lists flatpak-builder's build sandboxes under the app's id
  (`org.herbsdownloadmanager.app`): read the child pid's command line (`ps -o args -p PID`; a build shows `bwrap …
  install.sh /app`) before taking a row for his copy. A Master Control `kill` of a job running `build-linux.sh` leaves
  its flatpak-builder running in the same build folder: find it (`pgrep -fa '^flatpak-builder'`) and stop its `bwrap`
  tree before the next build there (2026-12-06).
- **A test launcher for a GNOME activation check** (a `.desktop` in `~/.local/share/applications` that runs the test
  Flatpak) needs `StartupNotify=true`: without it gnome-shell starts it with no `XDG_ACTIVATION_TOKEN` and a minimized
  window can't come back. gnome-shell keeps an edited entry's old `Exec`, so give a changed launcher a new file name;
  a new entry shows in the app grid only after the overview is closed and opened again (2026-12-10).
- **The Windows home is `C:\Users\Usuario`.** `mctl push windows FILE %USERPROFILE%\…` makes a stray `dunkelherzmann` folder
  there; ask `echo %USERPROFILE%` first (2026-12-10).
- **The Linux test Flatpak (`--test-flatpak`, `…EguiTest`) is one per machine:** another session's build replaces yours
  once the `linux` slot is free. Run the live check right after the build, and read `flatpak info`'s date to see
  whose build is installed (2026-12-10).
- **Stop only the Flatpak instances your own run started,** by the instance id you noted at launch, never every
  `…EguiTest` row of `flatpak ps`: another session's flatpak-builder sandbox is listed under that id too, and a
  cleanup by app id killed W4's build twice (exit 137, 2026-12-12). Hold the `linux` slot (`slot.py run linux`) for
  any live run or cleanup of the test Flatpak.
- **Linux and Windows test builds use line tables only** (`CARGO_PROFILE_DEV_DEBUG=line-tables-only`, as
  `scripts/check.sh` does on both): full debug info takes twice the disk, and on Windows about 10 GB more memory across
  its 24 jobs (2026-12-06). Set it for your own `cargo test` there too, unless you need to inspect variables in a
  debugger.
- **Never move the worker checkouts to another branch** (`git reset` there) while a suite runs on them: wait for the
  run's end, or use a second checkout.
- **Testing a branch that isn't pushed** on Linux or Windows (`scripts/check.sh` tests only pushed branches): `git
  bundle create FILE BASE..BRANCH`, `mctl push` it, fetch it into a ref that isn't a branch (`refs/egui/head`), reset
  a throwaway worktree to it, and run cargo there.
