# State

Current checkout only; `git log` is the history.

## Release and scope

- Latest local Hub release tag: **v0.1.9**, `Kaan88/mdhub`. This checkout still builds as **v0.1.9**
  and has draft notes for **v0.1.10**. The Windows installer, `hub.exe`, `hub-update.txt` and
  `hub.txt` are published from the release tag.
  The owner previously verified an installed copy and the v0.1.0 → v0.1.1 self-update.
- Eleven compiled-in apps: mdedit, mdview, Sprawl, Inbound, Purge, mdmail, Claude Switch, Sözlük,
  Claude Workers, mdcap and mdfan (D-035, D-042, D-046, D-050, D-053, D-055). `NO_SAMPLE` in
  `crates/hub-core/tests/samples.rs` lists the apps awaiting a checked-in release sample.
  mdcap v0.1.0 (a beta, published 2026-12-10) carries `hub.txt`; its sample is checked in.
  mdfan v0.1.0 is pending. Its provisional `tools/samples/mdfan/hub.txt` has the local build's
  size and SHA-256. Refresh it from the published v0.1.0 release before merging the catalog entry.
- Hub reads each app's latest release on GitHub; mdedit and mdview have the legacy fallback
  (D-003). Hub verifies the download before placing or running it. No other servers or accounts.
- `hub-core` owns manifest, detection, transport, installation, rollback and persistent state.
  `bins/hub` owns the engine, workers, winit/softbuffer UI, native tray, and offscreen shots.

## In this checkout

- The window exists only while open. Close normally returns to the tray; Quit ends Hub.
  The native tray has an update badge, a menu and one balloon per check with new updates.
  The initial check is scheduled two minutes after launch, not run on the launch path.
  The Run-key setting is off by default. Hub's self-update downloads first (`hub.exe.download`)
  and swaps on Restart now or quit, through the shared `updater::Guarded` session begun at
  launch (D-048, D-052): the installation's lock, one-step replace; a locked installation keeps
  the download and says so. It does not swap at the next start.
- **List order (D-057):** md apps first by default (grids too); a list head sorts by its column,
  then reverses, then back to the default; saved in `settings.ini`, the selection kept.
- **Toolkit pieces (D-052, D-056):** all four shared crates are pinned at `72704f5`. The filter box is
  the shared `FramedField` with `FieldInput` (selection, clipboard, undo, edit menu); the row menu
  opens on a right press, the Menu key and Shift+F10; icon-only buttons have tooltips; the notes
  scrollbar is `BarPointer` (a held track repeats); notes text is `richtext::block`; progress bars
  are `draw_progress_with`; "Update Hub" is a disabled row on a copy that was not installed.
- **Motion (D-036, D-045):** Hovers, statuses and
  progress animate; list/grid and notes content crossfade; row menus, the settings card and
  the interval dropdown enter and exit. The loop wakes only for a pending deadline, reduced
  motion snaps, and shots use settled endpoints. Tested motion goes idle after settling.
- **Window placement (D-037, D-055):** default 860×868 logical px, minimum 520×360. Close-to-tray and
  quit save the normal position, logical client size and maximized state. Restore uses the
  current work areas; an inaccessible saved position falls back to a centered default.
  `--size` and demos bypass saved placement. The caption shows Restore when maximized.
- **Activation (D-038):** ordinary controls arm on press and activate on release over the
  same still-available target. Focus loss cancels, and lets go of a press on the settings
  card (its scrollbar thumb) off every control. App actions use catalog ID and action,
  and an offer is scoped to owner, version and issuance; a replacement cannot take its
  consent. Drag, resize and notes scrollbar gestures still start on press.
- **Notes and filtering (D-039):** notes has its own keys and scroll; Tab/Shift+Tab reaches
  Back, Try again when available, and View on GitHub. Opening notes clears filter focus but
  keeps the query and selection. Search opens from the compact toolbar or Ctrl+F, with
  Clear, a no-match message, and Esc clearing before blurring. Update all counts the whole
  eligible catalog; grid counts follow visible results.
- **Chrome and offer (D-040):** app-close offers are warning-tinted and state the consequence
  before asking. Hub restart offers retain their usual appearance. The list drops both
  version columns to preserve 110 px for names; the footer drops privacy text before
  shortening the notice and does not let it run under the globe or version.
- **Grid and pointer (D-041):** compact tiles have a left-aligned overflow menu with app
  actions and no duplicate Open. Release checks current enablement; Update still asks
  before closing an app. Small-tile status stays readable with a dimmed icon; failure and
  done badge glyphs use theme-specific ink. Large tiles elide both versions inside a padded
  line. Keyboard selection, view switches and edits to the filter reveal rows or tiles;
  unrelated commands do not snap back after manual scrolling. One pointer resolver handles
  overlays, resize edges and
  painted hits for move, redraw, press and release. Leaving clears hover. The filter uses
  a text cursor, the notes link a hand, and the notes thumb sits inside the resize band.
- **Copy and notes links:** settings/tray wording agrees where they share actions (including
  Start with Windows and Notify about updates). Settings is a single card with a “Manually
  only” check option. Markdown link labels are plain text; View on GitHub opens the
  release. Notes fetches at most one asset per attempt (64 KiB, 10 s) and caches by app/version.
- The D-033 backdrop is Off by default. Mica and Acrylic affect focused Windows 11 chrome
  only; the content stays opaque. Backdrop demos use a stand-in, not the Windows compositor.
- Purge's per-machine Inno release has `hub.txt` and two helpers in the wait list. mdmail is per-user.
  Hub requires Claude Switch to exit before starting Setup. Consent covers one install, and rollback
  of an open app is refused (D-025/D-026). Claude Workers' Inno setup bundles and registers its
  Claude Code bridge and is uninstalled through Windows. mdcap and mdfan leave shutdown to Setup
  (D-054, D-055). mdfan's machine-wide Setup owns the elevated engine. The app requires PawnIO
  and supports only the MSI MPG Z790 Carbon WiFi in v0.1.0.

## Windows verification

- mdfan (D-055): fmt and both Clippy checks passed. Workspace tests passed (459 passed, four
  existing ignores). Reviewed the list and both grids in both themes and sizes. Seven
  interleaved `--behind` launches per test-hooks build measured a
  first-frame median of 382.1 → 430.4 ms (both above the 100 ms budget), private memory at open
  of 13.9 → 14.4 MiB (budget 30 MiB), and 0 ms CPU in every 1.5-second idle sample. The exe grew
  by 5,632 bytes. Scratch runs did not exercise the real installer, UAC or the fan hardware.

- mdcap (D-053): fmt, both CI Clippy commands and 451 release tests passed, with four existing
  ignores. Both 512-shot renders matched byte for byte. Reviewed the mdcap list and grids in both
  themes. First-frame medians went from 141.4 to 229.6 ms, then from 130.9 to 143.2 ms in a repeat
  of seven interleaved scratch launches. Both builds exceeded 100 ms. Private memory medians were
  13.6 and 14.0 MiB. Each build had five 0 ms open-to-exit CPU samples and two about 16 ms.

- D-052 (pin `7804f59` and toolkit pieces): fmt, workspace Clippy and 450 release tests passed.
  Reviewed 500 shots across both themes. First-frame median was 58.1 ms (v0.1.8: 57.2 ms),
  private memory was 10.9–11.0 MiB (v0.1.8: 10.6–10.7 MiB), and both builds used 0 ms CPU from
  open to exit in six of seven runs. Filter editing, tooltips and track repeat were tested
  through the shared models without real Windows input.

- D-056 and D-057 (pin `72704f5`, sorting): fmt, both clippy runs with warnings denied, release
  tests 233 Hub + 221 core + 2 sample passed. The default-order, click-cycle and column-key tests
  failed with the grouping, and with the accent folding, reverted. `tests/shots.sh` made 512 PNGs;
  reviewed sort-app, sort-released-desc, hover-sort-head, claude-switch and narrow-columns. Seven
  interleaved `--trace` runs against v0.1.9 (test hooks): first frame median 68.8 ms (66.6),
  private memory 10.9-11.1 MiB in both; three 15 s runs each used at most one 15.6 ms clock tick
  after the window opened, as over 5 s, so nothing runs at rest. Test-hooks exe 5,227,008 bytes
  (+121,344). The heads were not clicked with a real mouse.

- `a_record_whose_exe_vanished_falls_through` once failed in an earlier full run and passed in
  seven repeats. The cause was not found.
- A live `--behind` scratch run (HUB_DATA, fake github root, the exe copied outside the target
  folder) took Hub's own update end to end: check, download, `hub.exe.download` written, Restart
  now, the shared swap (`.old` kept), relaunch with `--restarted`, `.old` cleared by the new
  process. The owner's real uninstall entry was not touched.
- Live `--behind` scratch runs with posted Windows input: caption activates on release,
  not on press, drag-away or focus loss. At 520×360 the small overflow opens on release;
  Install starts only on the same-target release and copies a verified inert payload to
  the fake programs folder. Notes retries from keyboard focus and reopens from cache.
  Caption/menu and small-menu/row motion both settled at 0 ms CPU over two seconds.

## Not verified or still at risk

- Hub's own update through `updater::install` has run only in a scratch (fake github, a copy of
  the exe), never on the owner's installed Hub; `record_version` was not run against a real
  entry (the owner's shows 0.1.0), only its guards (running installed exe, entry's
  `InstallLocation`, `HUB_DATA`, not on quit: D-049) are tested. The install lock (CS19) is
  tested with a held lock file in a scratch folder only. The lock covers Hub's own exe, not
  Hub's placing of another app's files.
- No owner approval of the final UI in a real window. Real install/update/rollback, focused
  Mica/Acrylic, native tray/balloon usability and Explorer restarts were not exercised by
  this merge. Physical monitor changes and mixed DPI have not been tested on hardware.
- The offer's automatic window-open when only the tray is showing still lacks a wiring test.
- No real confirmation of D-029 on this PC for an open Inbound or Sprawl. A helper running
  without its main app can still receive `WM_CLOSE` without an offer. Inbound's `latest` is
  fragile and its wait list lacks `DownloadManager.Server.exe` and `inbound-torrent.exe`.
- Quit waits up to eight seconds for an install before ending Hub. Setup can run from the
  user-writable cache even when elevated. `HUB_UPDATE_MANIFEST` can override the pin on Hub's
  own downloads. Some setup destinations can be reported as unchanged if redetection misses.
- Whole-body downloads can exceed the idle memory budget while installing. No resume,
  space check, zip installs, in-Hub uninstall, setup rollback or prerelease channel.
- `.min`, `.uninstall` and `.updates` are parsed but not used. Hub's managed marker and the
  mdedit/mdview close request are still proposals (`APP-CHANGES.md`). The window is
  Windows-only; shots can render without a window.

## Next

1. Keep first-frame, open/idle memory and CPU checks; watch the exe size shared adds.
2. Get owner review of the polished window and a real tray/backdrop pass outside agent tests.
3. Verify published release manifests and add samples for the apps listed in `NO_SAMPLE` as they ship them.
