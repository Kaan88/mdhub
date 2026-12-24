# Design

How each part is built, one section per part, written from reading the code. First screen:

```
                      catalog (11 apps, compiled in)
                         |
 transport ----> check ----> manifest (hub.txt)         state (Hub's own files)
   (bytes)    what is new?    parse / from_legacy        installed.ini, settings.ini,
      |            |                  |                   checks.ini, latest\<id>.txt, cache\
      v            v                  v                          ^
   install  <------ model (Installed, Latest, Row) ---- detect (what is on this PC)
 (download, verify, place or run setup, launch, roll back)
                         |
 bins/hub:  glue (Engine: owns what Hub knows, runs work on threads, builds the Vm)
            vm -> view / grid / panes / ui (draw a Vm, return a Layout of hit rects)
            app (winit + softbuffer window), shot (--shot), demo (fake Vms), cli, trace
```

`hub-core` has no window and no thread of its own (workers are `bins/hub/src/work.rs`); the
window draws a `Vm` and returns what a pointer can hit; `glue.rs` is the only place that joins
them, so every behaviour is tested without a window.

## catalog.rs
Eleven `CatalogApp` entries (mdedit, mdview, Sprawl, Inbound, Purge, mdmail, Claude Switch,
Sözlük, Claude Workers, mdcap, mdfan):
id, name, blurb, repository under `Kaan88`, exe (relative; Inbound's
is `app\DownloadManager.Host.exe`), launch args (`--open` for Inbound), folder under
`%LOCALAPPDATA%\Programs`, machine folder (Sprawl, Purge, mdfan), Inno uninstall keys, `wait` (executables
checked before an install), `close` (the policy for a running app), the legacy manifest file name
(mdedit, mdview), tile colour and glyph.
`latest_url(file)` and `url_allowed(url)` (a manifest may name only
`https://github.com/Kaan88/<repo>/releases/download/...`). Adding an app is an entry and a
release of Hub. Claude Switch is per-user and has no installed helper exes or legacy manifest.
Its installer does not close the app: the live programs in its terminal tabs end at quit, so
Hub uses the normal wait-for-exit path (D-035). Claude Workers follows the per-user setup path.
Hub launches `claude-workers.exe` and leaves bridge installation and registration to Inno (D-050).
mdcap uses `SetupOnly`. Its per-user setup stops the tray resident with `mdcap.exe --quit --wait`
and returns `7` when busy (D-053, D-054).
mdfan also uses `SetupOnly` and exit code `7` for a shutdown refusal (D-055). Its machine-wide
setup owns shutdown of the elevated engine and window, then starts the engine again. Hub opens
and checks for `mdfan.exe` as its window, and its manifest names only that exe in `wait`.
The details pane uses the catalog's machine folder until a manifest or detected install is available.

## model.rs
The types the others share: `Installed {folder, exe, version, source, kind}` with `Source`
(Hub's record, an uninstall entry, a folder), `Kind` (Setup, Files, Zip), `Scope` (User,
Machine), `FileSpec`, `SetupSpec`, `PlatformEntry`, `HubManifest`, `Latest` (Unknown,
NoManifest(reason), Found), and `Row`, one row's state for the window (NotInstalled, UpToDate,
Update, External, Downloading, Verifying, Waiting, Failed, Done, NoInfo).

## manifest.rs
`parse(bytes, app)`: at most 16 KiB and 128 lines; `key: value` split at the first colon, both
sides trimmed, `#` comments and blank lines ignored; `hub: 1` first; no duplicate keys; no unknown
key (platform-prefixed keys of the six known platforms are kept: `windows-x86_64.kind`, `.exe`,
`.file`..`.file9` with `.url/.sha256/.size`, `.zip`, `.setup` with `.silent/.scope`, `.uninstall`,
`.min`, `.wait`, `.updates`); https only; every URL under the app's own releases, no `..`, `%`,
`?`, `#`, `\`, `@`; lower-case 64-hex SHA-256; plain file names (no device names, no trailing dot);
`exe` and `wait` relative with no `..`; `silent` from `[A-Za-z0-9 /=_.:-]`; the kind's own needs
(a `setup` kind needs a setup, `files` needs a file and an exe); duplicate file names, compared
case-insensitively, refused. Never indexes, unwraps or slices on input (release aborts on a
panic). `from_legacy` (D-003) and `write` (a manifest back to text such that `parse(write(m)) ==
m`; the tests and the samples use it).

## state.rs
`Store {dir}`, `Store::open()` (`$HUB_DATA`, else `%LOCALAPPDATA%\Hub`; created on demand),
`Store::at(dir)` for tests. `installed.ini` (a section per app: folder, exe, version, kind, date),
`settings.ini` (`view`, `interval_hours` default 6, `backdrop` default off, `[skipped]`, `[window]`
placement), `checks.ini` (last attempt, failure count), `latest\<id>.txt` (cached manifest text, so
the window has rows with no network), `cache\<id>-<version>` and a `rollback_dir`. Every
read-modify-write holds `.hub.lock`, a stale lock is broken, temp files are named per process
and write, and writes rename. A file over its limit or damaged reads as empty; nothing panics.

## detect.rs
The plan's 3.2 order: Hub's record (while its exe still exists), then the uninstall entries
(`HKCU` and `HKLM`, native and `WOW6432Node`: `InstallLocation`, `DisplayVersion`), then the
folders installers use (`<programs>\<folder>`, each Program Files `machine_folder`), then the exe's
version resource (`GetFileVersionInfoW`, never by running it); the resource wins over the record
and `DisplayVersion`. `Env` names where to look; `Env::custom` points it at scratch folders and a
test registry path. `running(exe)` and `any_running` read the process list and compare full
paths case-insensitively. `adopt` records a found install without touching the app. Windows
calls are `#[cfg(windows)]` with a harmless stub elsewhere.

## transport.rs
`trait Transport { get(url, max_bytes, timeout) -> Result<Vec<u8>, String> }`. `Net` is
`mdshared_fetch::fetch_file` (https only, redirects followed by hand, only a 200 counts).
`FileRoot` stands in for github.com with a folder (`https://github.com/X/Y` reads `<root>/X/Y`;
`..`, drive letters, device names, backslashes refused). `default_transport()` returns `FileRoot`
when the `test-hooks` feature is on and `HUB_FETCH_ROOT` is set; a release has no such feature.
Whole bodies in memory: D-005.

## check.rs
`check_one(app, t)`: GET `hub.txt` (64 KiB, 10 s); if absent and the app has a legacy manifest,
one more GET and `from_legacy`; the answer is `Found`, or `NoManifest(reason)` (a wrong `app`, a
parse error, a 404). `check_all` asks at most two at a time, caches successes in the store, sets
the last attempt and the failure count, returns the cached row for a failed app. `due` and
`next_due`: the interval (6 h, 0 = never) is measured from the last attempt; after a failed run
retry in 30 minutes, doubling up to the interval; a clock that went backwards is due.
`row_state(installed, latest, skipped)`: NotInstalled, UpToDate, Update (only if latest >
installed; an unknown installed version is an Update), External (found, not recorded by Hub,
until adopted), NoInfo. `age_label` ("Checked 4 minutes ago").

## install.rs
`install(app, manifest, current, store, transport, opts, progress)`. **Files**: every file is
downloaded to `cache_dir` (`.part`), its size and SHA-256 checked, all of them, before anything
is placed; staged beside the targets; `mdshared_app::selfupdate::swap_in`; the retired files kept
in `rollback_dir` with a note. **Setup**: downloaded, verified, run with the manifest's silent
arguments (a user scope as a plain process, a machine scope through `ShellExecuteExW` `runas`),
waited on, the exit code read (0 is success), then re-detected and recorded. **Zip** is refused.
For `WaitForExit`, a `Closer` sends `WM_CLOSE` to matching top-level windows (including hidden
ones) and requires the processes to exit within 30 s. `AskThenSetup` uses a three-second wait
for Setup and lets the installer continue if processes remain. `SetupOnly` runs Setup directly
and maps its busy code to `InstallError::SetupCouldNotClose`. Files installs and rollback refuse
to proceed while a `SetupOnly` app is running and send no close request. Hub never terminates
an app process. The verified installer is retained on `SetupCouldNotClose`. `Cancel` is an
`AtomicBool` read between files. `rollback` puts a Files install's retired files back.
`launch` starts the exe detached, in its folder, with `launch_args`. Tests use small
programs the test builds and a `SetupRunner`, never a real installer.

## bins/hub: vm.rs, view.rs, grid.rs, panes.rs, ui.rs
`Vm` is everything the window shows (apps with their `Row`, versions, date, size, notes, details;
selection; view; offer bar; status text; a busy text); `draw(painter, palette, w, h, vm) ->
Layout` paints the title row, command bar, the list or the grid (large tiles carry versions,
status and one action; small tiles an icon, a name, a status and an overflow menu), the pane
under it ("What's new" and the details of the release) and the status bar, and returns every
hit rect. Drawn with `mdshared-ui` (frameless title, buttons, theme `LIGHT`/`DARK`). The title
uses the live maximized state to choose Maximize or Restore; offscreen demos start unmaximized
unless specified.
The list drops Installed and Latest together when they would leave less than 110 logical px of
name text after the icon and gutters. The column starts determine the heads, cells and action
strip; the list publishes the button rectangles returned by the painter, clipped to the strip
and visible row body. The heads are the shared `table` header (`head_table` in `view.rs`): one
fixed column per shown Hub column at the rows' own starts, the buttons' column untitled and
unsortable; each title is a `Hit::SortBy(col)`, lit and pressed through `Pointer`, the sorted one
with the toolkit's mark. Each head is wide enough for its title beside the mark (Released 96,
Download 98, Status 240; compact Installed 88, Latest 76, Status 184, which keeps the 702 px
step). The engine orders every list it shows with `sort_apps` (D-057): the md apps first, then,
when a head was clicked, a stable sort by that column (name with Turkish letters folded; versions
by their numbers; release date; download bytes; status by `status_rank`), empty cells last both
ways. `Cmd::SortBy` steps `ListSort::clicked` (up, down, default), keeps the selected app selected
and saves it. Demos and `Engine::demo` go through `sort_shown`, which moves the selection, the row
under the pointer and a lit row button with their apps. In the footer the globe and Hub version keep their slots. A privacy line
is drawn only whole; if it will not fit beside the full notice and version, it goes away before
the variable notice is elided.

Large tiles fit the arrow and both versions inside one padded line, shortening the versions
before measuring and centering them. In both grids, failure and done badges use dark ink in dark
mode and white ink in light mode; the small tile's "Not installed" status remains readable with
a dimmed app icon.

`appicon.rs`: each catalog app's own icon (`assets/apps/<id>.png`, 128 px, `include_bytes!`).
`ui::app_tile` calls `appicon::draw`, which decodes the PNG on the first draw that needs it
(`decode_png_rgba`), scales it to the tile's side in device px (area average with alpha
weighting when shrinking, bilinear when growing) into a cache keyed by (app, side), and blends it
pixel by pixel with `Painter::fill_dev`, so the painter's clip holds. `dim` (not installed)
fades it and pulls it to grey. A PNG that does not decode returns `false` and `ui::tile` draws
the catalog's colour and glyph; the title bar's own mark still uses the glyph tile. The badges are
drawn over the icon as before.

Hover and press (D-032, D-036, D-038): `Vm.pointer` holds the hot and pressed `Hit`. Caption and view
buttons use the shared animated chrome; Hub's buttons, row/tile fills and release-notes link use
`document::HOVER`. A held control looks pressed only while the pointer is over it. The offer
bar uses shared `OfferBarState`, blending just the changed button rectangles during fades. For an
app-close question only, Hub passes the shared painter a local palette copy with `bar = warn_bg`
and `muted = warn`; the restart offer uses the ordinary palette.
Per-app tracks use catalog IDs, not filtered row positions. Status labels, dots and badges fade
in when the row changes phase; text, actions and their targets update immediately. Download
extent glides with `fluent::MOVE`; progress reports do not restart the status fade.

`motion.rs` keeps the shared `Animator`, a `PageTransition`, and their next wake per window.
The winit loop takes that deadline alongside its existing check, close and test timers, consumes
it once when due and schedules nothing further when the animator settles. Minimized or destroyed
windows don't animate. Windows' Animation effects setting is read at first draw, on focus/theme
changes and via shared's preference-change wake. No replacement of the tray/window host.
`PageTransition` snapshots the opaque content below the command/offer strip for list/grid and
release-notes changes (including the fetched text arriving); command bars and the notes Back
button stay live. While blending old pixels, Hub withholds hits in the mixed region. A new size,
scale or region cancels the old snapshot. If an overlay covered the outgoing page, Hub redraws
that base once so the overlay is not captured. `popup.rs` keeps the catalog context menu in a
shared presence slot and uses shared menu rendering for placement, hover, entry and exit. The
small tile's 28 px top-left overflow button anchors the menu at its left edge (D-041); its row
actions come first, then the existing secondary commands with no duplicate Open. The engine
checks that a picked row action is still available and dispatches it through the same command
as a row button, including the app-close consent check for Update.

## bins/hub: demo.rs, shot.rs
`hub --shot out.png [--size WxH] [--scale N] [--light|--dark] [--view list|large|small] [--demo
NAME]` renders a `Vm` with no window and no read of this PC. `demo.rs` builds the made-up Vms
(`main, first-run, updating, failed, done, noinfo, running, banner, all, claude-switch, empty`, the notes and
settings states, `row-menu`, `small-install-menu` (Install on a small tile), `long-versions`
(large tiles at the 520×360 minimum), and the pointer states `hover-close hover-min hover-bar hover-primary
pressed-primary hover-open hover-menu close-question close-question-yes close-question-no`,
the three `notes-focus-*` stops, `filter-results`, `filter-edit`, `filter-no-matches`,
`narrow-columns`, `narrow-long-notice`, and `maximized-chrome`). `tests/shots.sh`
renders all of them at their settled endpoints. A shot is limited to 64 million pixels. `backdrop-mica` and
`backdrop-acrylic` are the main window with its chrome keyed out over a stand-in backdrop
(`frost::preview`); every other state is drawn with the backdrop off.

## bins/hub: glue.rs, work.rs, app.rs, cli.rs, trace.rs
Written after the pieces above, by another hand; read here only for their headers, not reviewed
(STATE.md). `glue.rs`: the `Engine` that owns what Hub knows, turns a hit or a key into work, runs
one install at a time on worker threads (`work.rs`) and builds the `Vm`; `HUB_PROGRAMS` /
`HUB_PROGRAM_FILES` stand in for the programs folders and `HUB_FETCH_LOG` records the URLs asked
for, both for tests. `app.rs`: winit and softbuffer, a frameless window, a loop that sleeps (no
CPU at idle). `cli.rs`: `--behind --no-session --exit-after-ms --trace --demo --check-now --size
--light/--dark --view`; `HUB_FIRST_CHECK_MS` sets the first check's delay (default 2 minutes).
`trace.rs`: `--trace` prints stage times, memory and CPU time.

Release activation (D-038): drag/resize and notes scrollbar gestures start on press. Other window
controls arm on press. The release must hit the same semantic target in the last painted layout
and that target must still exist in the engine. App controls use app ID and action rather than
filtered indices. Offers include their owner, release version and issuance serial, so a late
release cannot answer a replacement even before it has been painted. Focus loss or a target
removed by a model/layout change disarms the button. Row-menu choices also require press and
release on the same choice; the settings form keeps its own press/release handling. Losing
focus with the button down on the card releases it off every control (`Card::pointer_lost`):
winit sends no release when the capture goes, and the card's scrollbar thumb would otherwise
follow the next plain move.

Filtering: the wide toolbar always shows the field; under 900 logical px the search button opens
it, as does Ctrl+F. The toolbar shows Clear while a query is active; an empty result says why.
Esc in the field clears the query first, then leaves the field, rather than dismissing an offer.
The field is the shared `FramedField` (underline edge, undo) wired through `FieldInput` in
`app.rs` (D-052): presses, drags, the right-click edit menu, keys with the clipboard, and its
deadline; focus loss cancels it. Its edits go to `Engine::set_filter` (40 characters, no control
characters), and the engine's filter is set back into the field when a clear or Esc changes it.
The view draws the field `Vm.filter_field` carries (a picture draws one holding `Vm.filter`), and
hands it back in `Layout` so its scroll keeps the caret in view. The caret does not blink.
While editing at a narrow width, the field takes priority if the left commands do not fit.
`Vm.updates` and Update all use the same catalog-wide eligibility; the grid summary counts only
visible apps.

Keyboard selection, view switches and changed filter results reveal the selected row or tile,
using the painter's row heights, grid geometry and the body below the fixed header. Closing
notes preserves the underlying scroll. Unrelated commands do not snap back to the selection.
A single pointer resolver supplies hover and the cursor on move and redraw and resolves the
target at both press and release: active overlays block the base controls, then a captured notes
drag or a resize edge takes priority over the painted hits. Leaving the window invalidates the
last position. The filter and notes link
request Text and Pointer; the notes thumb requests Grab or Grabbing, which winit currently
maps to the same Windows system cursor.

Window placement (D-037): `placement.rs` works from the current monitor work areas and DPI.
`[window] placement` stores the normal outer origin in physical desktop pixels (including
negative coordinates), logical client dimensions, and whether the last non-minimized state was
maximized. Move and resize update the in-memory snapshot, not the disk. Teardown (close to tray,
quit or restart) takes one last snapshot and saves if changed. Reopening from the tray uses that
snapshot even if writing failed; the first open reads `settings.ini`. The normal rectangle is
placed while hidden and the logical size is checked at the window's actual DPI before maximizing.
If the draggable title bar is not reachable on any monitor, the default is centered in the
primary work area; the client minimum is 520×360. `--size` opens centered and unmaximized without
reading or writing placement; `--demo` and `--shot` also never touch the saved placement.

The offer bar shows one thing at a time: an app's close question, then Hub's own restart offer, then
the retirement bar (`retired_bar`, D-059), whose one button is `Cmd::UninstallHub`
(`selfupdate::uninstaller`, else Windows' Installed apps page).

Closing an app: an install of an open app waits for the offer bar's yes, which covers that one
install only (D-025); a roll back of an open app is not started (D-026); when the bar asks and
there is no window, `app.rs` makes one (`tray::wants_window`), and closing it answers "Not now".
A check is told which version of Hub is already downloaded; the engine remembers what it told
(`Own::told_ready`) and shows "Downloading" only for a download the check really makes.

## notes.rs (hub-core), changelog.rs (bins/hub): the release notes view
`notes::url(app, version, file)` builds `https://github.com/Kaan88/<repo>/releases/download/v<version>/<file>`
and refuses a file name that is not plain (`manifest::valid_name`), a version with odd characters,
or an address `CatalogApp::url_allowed` does not allow. `notes::fetch` makes the one GET (64 KiB,
10 s) and `notes::clean` turns the bytes into text (lossy UTF-8, no CR, control, bidi or
zero-width characters, at most 64 KiB); a GET error becomes a plain reason ("... (404)", "bigger
than 64 KiB"). `Store::cached_notes/set_cached_notes` keep the raw bytes in `notes\<id>-<version>.md`.
The engine (`glue.rs`) holds `notes: Option<NotesOpen>`: `Cmd::OpenNotes` (pane link, row menu,
key `n`) fills it from the manifest Hub knows and the disk, else starts `work::spawn_notes`, whose
`Event::Notes {id, version, result}` is taken only by a view still waiting for exactly that
version (a closed or moved view drops it; the worker has cached it anyway). `Cmd::NotesRetry`
fetches again from Failed only; `Cmd::NotesPage` opens the release page. Notes clears the filter's
focus on open without clearing its query or selection. Its exclusive key scope keeps Esc and
Backspace for Back, Tab/Shift+Tab cycle Back, Try again (when failed) and View on GitHub,
and Enter acts only on the focused notes control. The focus mark uses that control's painted hit
rectangle; focusing Retry reveals it if the failure text pushed it below the viewport.
`Vm.notes: Option<NotesVm>` makes the view draw the page instead of the command bar, list
and pane. An offer stays above the notes header in its own strip. `Layout` reports
`notes_max_scroll` and `notes_view_h` and the hits `Notes(i)`,
`NotesBack`, `NotesRetry`, `NotesPage`, `NotesTrack`, `NotesThumb` (the thumb front-most), and
`notes_bar` (track, thumb) as drawn. `app.rs` keeps the page's own scroll (the list's is kept
while it is open): wheel, arrows, PageUp/PageDown/Space, Home/End (`changelog::scrolled`, pure).
The scrollbar is the shared `scroll::BarPointer` (D-052): `changelog.rs` gives it the last frame's
bar (`bars`), the text as a `Viewport` (`viewport`, `offset_of`) and a page overlap of 40 px, the
keys' own. A press on the thumb holds it where it was taken; one on the track pages toward it and,
held, repeats after 200 ms and every 50 ms until the thumb reaches the pointer; its deadline wakes
the loop. `app.rs` keeps the pointer (`nbar`), lets it go on release or focus loss, and
sets `NotesVm.bar_active` before each frame while the pointer is on the bar or drags it: the
shared bar eases between narrow and wide (the hit track and drag maths stay fixed). The bar
is inset by the window's resize-band width so its visible thumb is not a resize target.
The page: header (back arrow, "Release notes of X", the version), the scrolling body in a column
at most 740 px wide with the shared overlay scrollbar, a footer with `mdedit 1.2.0 -> 1.2.1`, the
date and "View on GitHub". Markdown link labels are ordinary text with surrounding bold/soft
styling, not clickable controls.
`changelog.rs`: `parse` (headings `#`..`###`, bullet and numbered lists with nesting up to 3 and
continuation lines, paragraphs, fenced code, rules, table rows as mono lines; the rest is text),
`inline` (bold, italic, code, links as their text, escapes; an opener with no closer is text;
`snake_case` is not italic), `layout` (each heading, paragraph and item one shaped
`richtext::block` with weight, italic and mono spans, inline code a span highlight, a word wider
than the column broken by zero-width spaces; D-052) and `laid` (the layout kept for the text,
width, scale and palette), `draw_page`. A scroll frame walks the laid
primitives and draws those in view. Limits: 20,000 lines, 3,000 blocks, 1,500 characters a line,
300 lines a code block, 4,000 characters an item, depth 3. Shots: `notes`, `notes-loading`,
`notes-failed`, `notes-nofile`, `notes-long`, `notes-bar-active` (the long page, its bar under
the pointer), list view only (the view does not depend on it).
Not covered: a track held down repeating its page, an image or a table drawn as a grid, a link
that opens.

## tools/
`write-hub-txt.ps1` writes a `hub.txt` from a version, app, repository, notes and a list of files
(name, role file|setup|zip, optional asset name, silent arguments, scope): SHA-256 and sizes from
the files, URLs `https://github.com/Kaan88/<repo>/releases/download/v<version>/<asset>`, and
refuses (exit 1, nothing written) whatever the parser would refuse. Windows PowerShell 5.1 and
7. A test (`manifest::tests::the_release_script_writes_only_what_this_parser_reads`) runs it under
`powershell.exe` and parses what it wrote. `make-samples.ps1` regenerates `tools/samples/<app>/hub.txt` from GitHub's own sizes and hashes
of each project's latest release.

## autostart.rs (hub-core)
"Start with Windows": value `Hub` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`,
data `"<exe>" --tray`. Every function takes the key path and value name, so tests use
`HKCU\Software\HubTest\<unique>`; only `enable`/`disable`/`is_enabled` name the real key. The
exe path must be absolute with no quote, `%` or control character. `remove_test_key` deletes a
test key tree and its `HubTest` parent when empty, and refuses anything outside
`Software\HubTest\<name>`. `glue.rs` decides which key a build gets (D-020).

## selfupdate.rs (hub-core)
Hub's own update on the shared `mdshared_app::updater` (format 1, one exe, D-022, D-048). `check`
reads `MANIFEST_URL` through `updater::check`; `stage` downloads, checks the size (if the manifest
states one) and the SHA-256, and writes `hub.exe.download`, replacing nothing; `apply_when_idle`
swaps only when `busy` is false, by handing that file to `updater::install` (which stages `.new`,
swaps all or none and puts the old exe back on a failure), then removes the spent download and
records the version (`updater::record_version`, only for the installed exe whose folder is the
uninstall entry's `InstallLocation`, never when `HUB_DATA` is set, and not at all on the quit path:
`apply_on_quit`); the swap and `clean_up` go through one `updater::Guarded` session per exe, begun at launch by
`clean_up` (the installation's lock, the exe's identity checked, one-step replace; its app names
no uninstall key, so only `record_after_swap` writes the entry), and a held lock is `Apply::Busy`,
the download kept (D-052); `clean_up` also removes the download; `restart` starts the new
exe with `relaunch`. `under(url, prefix)` pins downloads (D-022). The engine (`glue.rs`) holds a
`Status` (None, Downloading, Ready, Failed); Ready shows the banner "Hub X is ready: restart to
finish" with `Cmd::HubRestart` / `Cmd::HubLater`, and the status bar "Hub 0.1.0 (0.2.0 ready)".
Quitting also swaps a downloaded Hub in. No new check starts while Hub's own download runs. The
swap runs on the engine's thread: about 30 ms for a 4.8 MB exe (read, two hashes, write and sync).

## notify.rs (hub-core)
Text and the rule, no Windows call. `Pending` (name, version, own), `Memory::decide` (what is
news), `decide_keeping` (what was told about something not seen this time is kept, so a failed
look does not make it news again), the balloon body (at most 4 names, then "+N more"), the
tooltip. Limits follow `NOTIFYICONDATAW` (body 200, tip 120 UTF-16 units).

## tray.rs, icon.rs (bins/hub)
`tray.rs`: pure half (`menu` for a snapshot, `classify` a click, `step` the window's life) and
`os` (Windows): a thread with a hidden top-level window and a `GetMessageW` loop, the icon
(`Shell_NotifyIconW`), the system menu, the balloon (`NIF_INFO`), `TaskbarCreated` re-adds the
icon. A start that times out sets `cancelled` and leaves no thread. A balloon waits for an
icon instead of being dropped. `icon.rs`: the tile and the badge are drawn with the shared
painter twice (over black and over white) and the alpha solved from both, digits from a 3 x 5
pixel font, one `HICON` per change of the count. The mark is a white hub joined to four nodes in
the apps' colours on a dark tile, laid out in whole device pixels and mirrored, so 16 px is
sharp; the badge takes the place of the fourth node. It is the only drawing: `tools/make-icon.ps1`
packs `assets/hub.ico` from this module's output (`-Sheet file.png` for a sheet to look at). Not covered: the real Explorer restart and the
icon seen live (CLAUDE.md rule 6).

## settings.rs (bins/hub)
The rows of the shared `mdshared_ui::settings::Form`: Start with Windows, Keep Hub in the
tray, Notify about updates, Check for updates automatically (Every hour / 6 hours / day / week /
Manually only), About line and "Update Hub" (becomes "Restart now" once ready). The engine applies and
saves a change (`state.rs`); labels do not affect the stored keys or values. The tray menu shares
the Start and Notify labels, changes the same settings, and the form's rows are
updated in place when they differ. Opened by the sliders button (`Hit::Settings`). Shots: `settings-general`,
`settings-updates`, `settings-about` (the last over the banner state). One page (D-034): the
shared form's `single_page()`, headings in the body and no category list; `page` only scrolls to a
heading.
"Card" retains the form only for painting during exit, with input handed back immediately. Its
backdrop and card fade through shared dialog motion; the form draws with `Form::draw_animated`
(switches, segments, hover and scrollbar). `Form`'s own dropdown menu cannot be drawn separately
or kept for exit at this pin. Hub hands non-segmented choice activation off to a shared `Menu`
in a `Transient`, keeping the form's field, focus, value and saved-setting path. The settings
dropdown specimen is `settings-interval-menu`.
"Window backdrop" (Off / Mica / Acrylic, General group, `state.rs` `backdrop`, off by default) is
the shared `mdshared_app::backdrop::Backdrop`; the window follows it (`frost.rs` below).

## frost.rs (bins/hub): the window backdrop
Hub's part of the shared backdrop (D-033); the rest is `mdshared_ui::frost`. `view::draw_full`
lists the chrome it drew in `Layout::chrome`: the title row, the command bar (not in the notes
view) and the status bar. `app.rs` keeps a `Frost` per window and calls `Frost::sync` at the
start of each frame with the setting, the window's focus and the palette (it asks
`backdrop_available` and `set_backdrop` only when the setting or the focus changed; off, one
comparison). While `Frost::key()` is `Some`, `mark_chrome` stamps the chrome's alpha byte after
the view is drawn and before the row menu or the card, and `present` runs `key_out_areas` over the
window's copy of the frame (the bitmap keeps what was drawn). Popup and dialog fades get the
same frost key from their painter; the page blend stays out of frosted chrome. `preview` lays a
keyed-out frame over a made-up stand-in for the
shots `backdrop-mica` and `backdrop-acrylic`; `shot::render_with(.., Backdrop::Off)` is
`render`.
