//! Hub updates itself, on top of the shared updater (`mdshared_app::updater`), unchanged in its
//! format, its checks and its swap: Hub's own release carries `hub-update.txt` (format 1), one
//! executable, no engine, an Inno uninstall entry.
//!
//! The shared updater downloads and swaps in one call ([`updater::install`]). What this module
//! adds is the order Hub needs (plan section 7): Hub swaps itself LAST, when no install of an app
//! is running, and only when the owner asks (Restart now, or quit). So the download is split from
//! the swap: [`stage`] downloads, checks the size and the SHA-256 and leaves the file beside the
//! running exe as `hub.exe.download` (nothing replaced, nothing written to `.new`), and
//! [`apply_when_idle`] hands that file to [`updater::install`] only when `busy` is false. The
//! stage, the swap, the put-back on a failure and the removal of leftovers are the shared
//! updater's, so a fix there (a lock around the install, a swap that survives a crash) reaches
//! Hub. Then [`restart`] starts the new Hub with `relaunch`'s flag.
//!
//! Nothing here runs at start or at idle: the engine calls [`check`] on its schedule, after the
//! apps (Hub checks itself first, so its own update shows at the top), on a worker thread.
use crate::detect;
use crate::transport::Transport;
use mdshared_app::relaunch;
use mdshared_app::selfupdate as swap;
use mdshared_app::update::{self, Download, Version};
use mdshared_app::updater::{self, App, Files};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Hub's own manifest: the one place that names Hub's repository (a working name until the
/// owner names it). The pin on every download URL ([`releases_prefix`]) is cut from it.
pub const MANIFEST_URL: &str =
    "https://github.com/Kaan88/mdhub/releases/latest/download/hub-update.txt";
/// Names another manifest, to try a release before it is the latest (the shared rule).
pub const MANIFEST_ENV: &str = "HUB_UPDATE_MANIFEST";
/// Hub's entry in Windows' list of installed apps: the `AppId` of `packaging/windows/hub.iss`
/// (per user), so the version Settings shows follows a self-update ([`updater::record_version`]).
pub const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{A3D5E8C1-7B42-4F96-8E1D-5C0B2F7A9D64}_is1";

const FILE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// Hub is a few MiB; a file larger than this is not Hub.
const MAX_EXE_BYTES: usize = 64 * 1024 * 1024;

/// This build as the shared updater knows it.
pub fn app() -> App {
    App {
        name: "hub",
        version: env!("CARGO_PKG_VERSION"),
        manifest_url: MANIFEST_URL,
        manifest_env: MANIFEST_ENV,
        engine: None,
        extras: &[],
        uninstall_key: Some(UNINSTALL_KEY),
    }
}

/// The uninstaller of the installed Hub, when `exe` is that Hub: a portable or scratch copy never
/// gets the uninstaller of another one.
pub fn uninstaller(exe: &Path) -> Option<PathBuf> {
    let key = UNINSTALL_KEY.strip_prefix("HKCU\\")?;
    let folder = detect::install_location(detect::Hive::CurrentUser, key)?;
    let command = detect::uninstall_string(detect::Hive::CurrentUser, key)?;
    uninstaller_in(exe, &folder, &command)
}

/// [`uninstaller`] with the entry's values given: Inno's `unins*.exe`, in the folder of `exe`.
fn uninstaller_in(exe: &Path, folder: &Path, command: &str) -> Option<PathBuf> {
    let path = PathBuf::from(command.trim().trim_matches('"'));
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    (detect::same_path(exe.parent()?, folder)
        && detect::same_path(path.parent()?, folder)
        && name.starts_with("unins")
        && name.ends_with(".exe")
        && path.is_file())
    .then_some(path)
}

/// `https://github.com/<owner>/<repo>/releases/`: where every download of a manifest read from
/// [`MANIFEST_URL`] must lie.
pub fn releases_prefix() -> &'static str {
    const MARK: &str = "/releases/";
    match MANIFEST_URL.find(MARK) {
        Some(i) => &MANIFEST_URL[..i + MARK.len()],
        None => MANIFEST_URL,
    }
}

/// A newer Hub that can be installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub version: Version,
    pub notes: Option<String>,
    /// What the manifest says the file's length is (`windows-x86_64.size`, which the shared
    /// updater reads); `None` when it states none, as every Hub manifest so far.
    pub size: Option<u64>,
    pub download: Download,
}

/// A newer Hub, downloaded and verified, waiting beside the running exe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staged {
    pub version: Version,
    /// The exe that will be replaced; [`downloaded`] names the file that holds the new one.
    pub exe: PathBuf,
    /// The file as the manifest named it: where it came from, its hash (and size, if stated).
    pub download: Download,
    /// Its length in bytes, as written.
    pub size: u64,
}

/// What the swap came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Apply {
    /// An install is running (or the caller said so): nothing was touched, ask again later.
    Deferred,
    /// Another updater holds the installation's lock (a second Hub, or the installer's): nothing
    /// was touched, and the download is kept for the next try.
    Busy,
    /// The new Hub is in place; the running process is still the old one. Call [`restart`].
    Swapped,
    /// Nothing changed (the old exe is in place); why.
    Failed(String),
}

/// Where Hub's own update stands, for the window and the tray. The engine holds one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    None,
    Available(Offer),
    Downloading(Version),
    Ready(Staged),
    Failed(String),
}

impl Status {
    pub fn label(&self) -> String {
        match self {
            Status::None => String::new(),
            Status::Available(o) => format!("Hub {} is available", o.version),
            Status::Downloading(v) => format!("Downloading Hub {v}..."),
            Status::Ready(s) => format!("Hub {} is ready: restart to finish", s.version),
            Status::Failed(e) => format!("Hub could not update itself: {e}"),
        }
    }
}

/// Looks at Hub's manifest. A manifest named by `app.manifest_env` is read as it is (the shared
/// trial rule); otherwise every download must lie under [`releases_prefix`].
pub fn check(app: &App, t: &dyn Transport) -> Result<Option<Offer>, String> {
    let pin = std::env::var_os(app.manifest_env)
        .is_none()
        .then(releases_prefix);
    check_pinned(app, t, pin)
}

/// Is `url` really under `prefix`? A plain `starts_with` is not enough: GitHub resolves dot
/// segments (`.../releases/../../Other/repo/...`), so a URL that begins with the prefix could name
/// another repository. Anything that could climb out, or hide that it does (a `.` or `..` segment,
/// an encoded dot or slash, a backslash), is refused.
pub fn under(url: &str, prefix: &str) -> bool {
    let Some(tail) = url.strip_prefix(prefix) else {
        return false;
    };
    let path = tail.split(['?', '#']).next().unwrap_or("");
    let lower = tail.to_ascii_lowercase();
    !tail.contains('\\')
        && !lower.contains("%2e")
        && !lower.contains("%2f")
        && !lower.contains("%5c")
        && !path.split('/').any(|seg| seg == "." || seg == "..")
}

/// [`check`] with the prefix given (`None` = no pin). The look itself is the shared updater's;
/// the pin on where the download lies is Hub's (the shared one does not know a repository).
pub fn check_pinned(
    app: &App,
    t: &dyn Transport,
    prefix: Option<&str>,
) -> Result<Option<Offer>, String> {
    let fetch = |url: &str, max: usize, timeout: Duration| t.get(url, max, timeout);
    let Some(o) = updater::check(app, &fetch)? else {
        return Ok(None);
    };
    if let Some(prefix) = prefix
        && !under(&o.app.url, prefix)
    {
        return Err("the update is not from Hub's own releases".to_string());
    }
    Ok(Some(Offer {
        version: o.version,
        notes: o.notes,
        size: o.app.size(),
        download: o.app,
    }))
}

/// The file the verified download of `exe`'s update waits in until it is applied. Not `.new`:
/// that is where the shared updater stages what it is about to swap in.
pub fn downloaded(exe: &Path) -> PathBuf {
    let mut name = exe.as_os_str().to_os_string();
    name.push(".download");
    PathBuf::from(name)
}

/// This download's length and hash against what the manifest says: the size first, where one is
/// stated, as the shared updater does.
fn verified(bytes: &[u8], download: &Download) -> Result<(), String> {
    if let Some(size) = download.size()
        && bytes.len() as u64 != size
    {
        return Err(format!(
            "the download is {} bytes long, not the {size} the manifest says",
            bytes.len()
        ));
    }
    if !update::verify_sha256(bytes, &download.sha256) {
        return Err("the download does not match its SHA-256".to_string());
    }
    Ok(())
}

/// Downloads `offer`, checks its size (if stated) and SHA-256, and writes it beside `exe` as
/// [`downloaded`], synced to the disk. `exe` is not touched. On any failure nothing is left
/// behind.
pub fn stage(offer: &Offer, exe: &Path, t: &dyn Transport) -> Result<Staged, String> {
    let bytes = t.get(&offer.download.url, MAX_EXE_BYTES, FILE_TIMEOUT)?;
    verified(&bytes, &offer.download)?;
    let file = downloaded(exe);
    if let Err(e) = write_synced(&file, &bytes) {
        let _ = swap::remove_any(&file);
        return Err(format!("could not write the download: {e}"));
    }
    Ok(Staged {
        version: offer.version.clone(),
        exe: exe.to_path_buf(),
        download: offer.download.clone(),
        size: bytes.len() as u64,
    })
}

fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// What the shared updater replaces for Hub's update: the one exe.
fn files_of(exe: &Path) -> Files {
    Files {
        app: exe.to_path_buf(),
        engine: None,
        extras: Vec::new(),
    }
}

/// The shared updater's guarded sessions, one per exe this process updates (in a run, the one
/// Hub runs from; in tests, each scratch exe). A session holds the exe's identity from when it
/// was made, and its install and clean up take the installation's lock, so a second Hub, or a
/// Hub beside the installer, cannot stage over the same `hub.exe`.
static SESSIONS: std::sync::Mutex<Vec<(PathBuf, updater::Guarded)>> =
    std::sync::Mutex::new(Vec::new());

/// The shared updater as Hub's guarded install calls it: the installed-apps entry is not named,
/// because Hub records it itself and only where that is true ([`record_after_swap`]; never on a
/// quit, D-049).
fn guarded_app() -> App {
    App {
        uninstall_key: None,
        ..app()
    }
}

/// Begins the guarded session of `exe`, capturing its identity now: call it once at launch,
/// before any check. A session already begun is kept. Fails when `exe` is not a file the shared
/// updater can guard.
pub fn begin(exe: &Path) -> Result<(), String> {
    session(exe).map(|_| ())
}

/// The session of `exe`, begun now if it was not.
fn session(exe: &Path) -> Result<updater::Guarded, String> {
    let mut all = SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, s)) = all.iter().find(|(p, _)| p == exe) {
        return Ok(s.clone());
    }
    let s = updater::Guarded::new(guarded_app(), files_of(exe)).map_err(|e| e.to_string())?;
    all.push((exe.to_path_buf(), s.clone()));
    Ok(s)
}

/// After this process swapped `exe` itself, its session follows the new file: the change is
/// ours, not another updater's.
fn renew(exe: &Path) {
    let mut all = SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|(p, _)| p != exe);
    if let Ok(s) = updater::Guarded::new(guarded_app(), files_of(exe)) {
        all.push((exe.to_path_buf(), s));
    }
}

/// Swaps the staged Hub in, but only when `busy` is false (no install of an app is running: an
/// install must not lose its Hub halfway, and Hub swaps itself last). The swap is the shared
/// updater's guarded install ([`updater::Guarded::install`], under the installation's lock, after
/// checking the exe is the one the session began with), handed the downloaded file instead of a
/// network: it checks the file
/// against its hash once more, stages it as `.new`, swaps it in all or none, and puts the old exe
/// back on a failure. A failure leaves the old exe in place and discards the downloaded copy.
/// After the swap the new version is recorded in the installed-apps entry
/// ([`record_after_swap`] says when); that is for Restart now, where Hub is not ending.
pub fn apply_when_idle(staged: &Staged, busy: bool) -> Apply {
    apply_with(staged, busy, &|s| {
        let installed = installed_exe();
        // The registry is read only for a copy that is installed at all (never in a test run).
        let location = installed.as_ref().and_then(|_| entry_location());
        record_after_swap(
            &s.exe,
            installed.as_deref(),
            location.as_deref(),
            &|name| std::env::var_os(name),
            &|| updater::record_version(&app(), &s.version),
        )
    })
}

/// [`apply_when_idle`] for a Hub that is ending: the same swap, but the installed-apps entry is
/// left alone. A quit can come from the uninstaller (`hub --quit`), and writing the entry then
/// would recreate the key Inno is about to delete.
pub fn apply_on_quit(staged: &Staged, busy: bool) -> Apply {
    apply_with(staged, busy, &|_| {})
}

/// The swap, then `after` once, only when it succeeded.
fn apply_with(staged: &Staged, busy: bool, after: &dyn Fn(&Staged)) -> Apply {
    if busy {
        return Apply::Deferred;
    }
    let file = downloaded(&staged.exe);
    let bytes = match read_bounded(&file) {
        Ok(b) => b,
        Err(e) => return Apply::Failed(format!("the staged update is gone: {e}")),
    };
    if verified(&bytes, &staged.download).is_err() {
        let _ = swap::remove_any(&file);
        return Apply::Failed("the staged update changed on the disk".to_string());
    }
    let offer = updater::Offer {
        version: staged.version.clone(),
        notes: None,
        app: staged.download.clone(),
        engine: None,
        extras: Vec::new(),
    };
    // The one file it asks for is the one already on the disk.
    let held = Cell::new(Some(bytes));
    let fetch = |url: &str, max: usize, _t: Duration| match held.take() {
        Some(b) if url == staged.download.url && b.len() <= max => Ok(b),
        _ => Err("the staged update is not what was asked for".to_string()),
    };
    let result = session(&staged.exe)
        .map_err(updater::InstallError::Failed)
        .and_then(|s| s.install(&offer, &fetch));
    // Another updater holds the lock: nothing was touched, and the same download can be swapped
    // in once it lets go.
    if result == Err(updater::InstallError::Busy) {
        return Apply::Busy;
    }
    // Applied or not, the downloaded copy is spent: a failure would fail the same way again.
    let _ = swap::remove_any(&file);
    match result {
        Ok(()) => {
            renew(&staged.exe);
            after(staged);
            Apply::Swapped
        }
        Err(e) => Apply::Failed(e.to_string()),
    }
}

/// Where the installed-apps entry says Hub is installed (its `InstallLocation`, which Inno
/// writes); `None` when there is no entry. Read only.
fn entry_location() -> Option<PathBuf> {
    let path = UNINSTALL_KEY.strip_prefix(r"HKCU\")?;
    detect::install_location(detect::Hive::CurrentUser, path)
}

/// Whether a swapped exe's version goes into the installed-apps entry. All three must hold:
/// - the exe is the one this process runs from (`installed`);
/// - its folder is the entry's `InstallLocation` (`location`), compared as Windows compares
///   paths. A portable `hub.exe` elsewhere is not the installed Hub, and must not write that
///   Hub's entry;
/// - this is no sandboxed run. `HUB_DATA` names a scratch folder in every test run (CLAUDE.md
///   rule 4), and the entry is the owner's real install's.
fn records_version(
    exe: &Path,
    installed: Option<&Path>,
    location: Option<&Path>,
    sandboxed: bool,
) -> bool {
    !sandboxed
        && installed == Some(exe)
        && matches!((exe.parent(), location), (Some(dir), Some(loc)) if detect::same_path(dir, loc))
}

/// Calls `record` when [`records_version`] says so. `env` reads the environment (`HUB_DATA`), so
/// a test can say what it holds without changing this process's.
fn record_after_swap(
    exe: &Path,
    installed: Option<&Path>,
    location: Option<&Path>,
    env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    record: &dyn Fn(),
) {
    if records_version(exe, installed, location, env("HUB_DATA").is_some()) {
        record();
    }
}

/// The downloaded file, if it is a file no longer than any Hub is.
fn read_bounded(file: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let f = std::fs::File::open(file)?;
    let m = f.metadata()?;
    if !m.is_file() || m.len() > MAX_EXE_BYTES as u64 {
        return Err(std::io::Error::other("it is not a file of a size Hub is"));
    }
    let mut bytes = Vec::with_capacity(m.len() as usize);
    f.take(MAX_EXE_BYTES as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// What to start for the restart: the exe, if it is there and is not a `.new` or `.old` copy.
pub fn restart_target(exe: &Path) -> Option<PathBuf> {
    relaunch::target(Some(&files_of(exe)))
}

/// Starts the new Hub with `--restarted`. Call it last: the window closed, the tray icon removed.
/// The new process waits for this one to go (`relaunch::wait_for_predecessor`).
pub fn restart(exe: &Path) -> std::io::Result<()> {
    match restart_target(exe) {
        Some(t) => relaunch::spawn(&t),
        None => Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "there is no Hub to start",
        )),
    }
}

/// This process's exe when this copy may update itself (not a cargo build's output folder).
pub fn installed_exe() -> Option<PathBuf> {
    updater::installed_files(&app()).map(|f| f.app)
}

/// Removes what an earlier update left beside `exe`: what the shared updater leaves (`.old`,
/// `.new`, under the installation's lock: [`updater::Guarded::clean_up`], which skips an
/// installation another updater is working on) and a downloaded update that was never applied
/// (it is fetched again). At start, before anything is staged: it would remove a pending download
/// too. It begins `exe`'s guarded session ([`begin`]), so the identity is the one at launch.
pub fn clean_up(exe: &Path) {
    match session(exe) {
        Ok(s) => s.clean_up(),
        Err(_) => updater::clean_up(&files_of(exe)),
    }
    let _ = swap::remove_any(&downloaded(exe));
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, Ordering};

    const BASE: &str = "https://github.com/Kaan88/mdhub/releases/";
    const MURL: &str = "https://github.com/Kaan88/mdhub/releases/latest/download/hub-update.txt";

    struct Fake {
        files: Mutex<HashMap<String, Vec<u8>>>,
        log: Mutex<Vec<String>>,
    }
    impl Fake {
        fn new() -> Fake {
            Fake {
                files: Mutex::new(HashMap::new()),
                log: Mutex::new(Vec::new()),
            }
        }
        fn put(&self, url: &str, bytes: &[u8]) {
            self.files
                .lock()
                .unwrap()
                .insert(url.to_string(), bytes.to_vec());
        }
        fn asked(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }
    }
    impl Transport for Fake {
        fn get(&self, url: &str, max: usize, _t: Duration) -> Result<Vec<u8>, String> {
            self.log.lock().unwrap().push(url.to_string());
            let b = self
                .files
                .lock()
                .unwrap()
                .get(url)
                .cloned()
                .ok_or_else(|| "Status(404)".to_string())?;
            if b.len() > max {
                return Err("TooLarge".into());
            }
            Ok(b)
        }
    }

    fn manifest(version: &str, url: &str, sha: &str) -> String {
        format!(
            "manifest: 1\nversion: {version}\nnotes: Faster tray.\nwindows-x86_64.asset: hub.exe\nwindows-x86_64.url: {url}\nwindows-x86_64.sha256: {sha}\n"
        )
    }

    fn test_app(version: &'static str) -> App {
        App {
            name: "hub",
            version,
            manifest_url: MURL,
            // A name nothing sets: the default URL is read.
            manifest_env: "HUB_TEST_SELFUPDATE_NEVER_SET",
            engine: None,
            extras: &[],
            // Never the real entry: a test must not write this PC's installed-apps list.
            uninstall_key: None,
        }
    }

    fn scratch(name: &str) -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!(
            "hubtest-selfupdate-{}-{}-{name}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A fake release 0.2.0 on the fake github, and a scratch folder with the "installed" exe.
    fn world(name: &str, new_bytes: &[u8]) -> (Fake, PathBuf, PathBuf, Offer) {
        let dir = scratch(name);
        let exe = dir.join("hub.exe");
        std::fs::write(&exe, b"old hub").unwrap();
        let url = format!("{BASE}download/v0.2.0/hub.exe");
        let fake = Fake::new();
        fake.put(&url, new_bytes);
        fake.put(
            MURL,
            manifest("0.2.0", &url, &update::sha256_hex(new_bytes)).as_bytes(),
        );
        let offer = check_pinned(&test_app("0.1.0"), &fake, Some(BASE))
            .unwrap()
            .unwrap();
        (fake, dir, exe, offer)
    }

    fn read(p: &Path) -> Vec<u8> {
        std::fs::read(p).unwrap()
    }

    #[test]
    fn the_app_is_hub_with_one_exe_and_the_one_manifest_constant() {
        let a = app();
        assert_eq!(a.name, "hub");
        assert_eq!(a.manifest_url, MANIFEST_URL);
        assert_eq!(a.manifest_env, "HUB_UPDATE_MANIFEST");
        assert!(a.engine.is_none() && a.extras.is_empty());
        assert_eq!(
            releases_prefix(),
            "https://github.com/Kaan88/mdhub/releases/"
        );
        assert!(a.current_version() >= Version::parse("0.1.0").unwrap());
    }

    #[test]
    fn the_uninstall_entry_is_the_installers() {
        // Inno writes `<AppId>_is1`; the setup script's AppId is the one place the id is spelled.
        let iss = include_str!("../../../packaging/windows/hub.iss");
        let id = app()
            .uninstall_key
            .unwrap()
            .rsplit('\\')
            .next()
            .unwrap()
            .trim_end_matches("_is1");
        assert!(id.starts_with('{') && id.ends_with('}'), "{id}");
        assert!(
            iss.contains(&format!("AppId={{{id}")),
            "hub.iss has no AppId {id}"
        );
        assert!(iss.contains("PrivilegesRequired=lowest"), "per user: HKCU");
        assert!(
            app()
                .uninstall_key
                .unwrap()
                .starts_with(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\")
        );
    }

    #[test]
    fn a_newer_version_is_offered_with_its_notes() {
        let (fake, dir, _exe, offer) = world("newer", b"new hub");
        assert_eq!(offer.version, Version::parse("0.2.0").unwrap());
        assert_eq!(offer.notes.as_deref(), Some("Faster tray."));
        assert_eq!(offer.size, None, "the manifest states none");
        assert_eq!(fake.asked(), vec![MURL.to_string()]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_size_the_manifest_states_is_carried_and_checked() {
        let (fake, dir, exe, _offer) = world("sized", b"new hub");
        let url = format!("{BASE}download/v0.2.0/hub.exe");
        let sized = |n: u64| {
            format!(
                "{}windows-x86_64.size: {n}\n",
                manifest("0.2.0", &url, &update::sha256_hex(b"new hub"))
            )
        };
        fake.put(MURL, sized(7).as_bytes());
        let offer = check_pinned(&test_app("0.1.0"), &fake, Some(BASE))
            .unwrap()
            .unwrap();
        assert_eq!(offer.size, Some(7));
        assert_eq!(stage(&offer, &exe, &fake).unwrap().size, 7);
        std::fs::remove_file(downloaded(&exe)).unwrap();
        // A file of another length is refused before its hash is looked at.
        fake.put(MURL, sized(8).as_bytes());
        let offer = check_pinned(&test_app("0.1.0"), &fake, Some(BASE))
            .unwrap()
            .unwrap();
        let e = stage(&offer, &exe, &fake).unwrap_err();
        assert!(e.contains("7 bytes long, not the 8"), "{e}");
        assert!(!downloaded(&exe).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_download_that_climbs_out_of_hubs_releases_is_refused() {
        let sha = "a".repeat(64);
        for bad in [
            "download/../../Other/repo/releases/download/v9/hub.exe",
            "download/./v9/hub.exe",
            "download/%2e%2e/%2E%2e/Other/hub.exe",
            "download/v9%2fhub.exe",
            "download\\..\\hub.exe",
            "../../Other/repo/releases/download/v9/hub.exe?x=1",
        ] {
            let fake = Fake::new();
            let url = format!("{BASE}{bad}");
            fake.put(MURL, manifest("9.0.0", &url, &sha).as_bytes());
            assert_eq!(
                check_pinned(&test_app("0.1.0"), &fake, Some(BASE)),
                Err("the update is not from Hub's own releases".to_string()),
                "{bad}"
            );
        }
        // The ordinary URL, and one with a query, still pass.
        assert!(under(&format!("{BASE}download/v0.2.0/hub.exe"), BASE));
        assert!(under(&format!("{BASE}download/v0.2.0/hub.exe?a=b"), BASE));
        assert!(!under("https://github.com/Kaan88/other/releases/x", BASE));
    }

    #[test]
    fn the_same_or_an_older_version_is_not_offered() {
        let fake = Fake::new();
        let url = format!("{BASE}download/v0.2.0/hub.exe");
        fake.put(MURL, manifest("0.2.0", &url, &"a".repeat(64)).as_bytes());
        assert_eq!(
            check_pinned(&test_app("0.2.0"), &fake, Some(BASE)),
            Ok(None)
        );
        assert_eq!(
            check_pinned(&test_app("0.3.0"), &fake, Some(BASE)),
            Ok(None)
        );
    }

    #[test]
    fn pre_releases_order_as_the_shared_version_does() {
        let fake = Fake::new();
        let url = format!("{BASE}download/v0.2.0-rc.1/hub.exe");
        let sha = "a".repeat(64);
        // A release candidate is newer than the release before it ...
        fake.put(MURL, manifest("0.2.0-rc.1", &url, &sha).as_bytes());
        let o = check_pinned(&test_app("0.1.0"), &fake, Some(BASE))
            .unwrap()
            .unwrap();
        assert_eq!(o.version.to_string(), "0.2.0-rc.1");
        // ... older than its own release, and newer than an older candidate.
        assert_eq!(
            check_pinned(&test_app("0.2.0"), &fake, Some(BASE)),
            Ok(None)
        );
        assert!(
            check_pinned(&test_app("0.2.0-beta.1"), &fake, Some(BASE))
                .unwrap()
                .is_some()
        );
        // The release is offered over its candidate.
        fake.put(MURL, manifest("0.2.0", &url, &sha).as_bytes());
        assert!(
            check_pinned(&test_app("0.2.0-rc.1"), &fake, Some(BASE))
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn a_download_outside_hubs_releases_is_refused_unless_the_trial_variable_names_the_manifest() {
        let fake = Fake::new();
        let foreign = "https://example.com/hub.exe";
        fake.put(MURL, manifest("0.2.0", foreign, &"a".repeat(64)).as_bytes());
        let e = check_pinned(&test_app("0.1.0"), &fake, Some(BASE)).unwrap_err();
        assert!(e.contains("own releases"), "{e}");
        // No pin (what `check` does when the variable is set): read as it is.
        assert!(
            check_pinned(&test_app("0.1.0"), &fake, None)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn the_manifest_variable_is_honoured_and_the_default_is_then_not_asked() {
        static APP: App = App {
            name: "hub",
            version: "0.1.0",
            manifest_url: MURL,
            manifest_env: "HUB_TEST_SELFUPDATE_MANIFEST_X7",
            engine: None,
            extras: &[],
            uninstall_key: None,
        };
        let trial = "https://github.com/Kaan88/mdhub/releases/download/v0.2.0-trial/hub-update.txt";
        let url = format!("{BASE}download/v0.2.0-trial/hub.exe");
        // A release build ignores the variable unless the program allows it, as main does.
        updater::allow_manifest_env();
        let fake = Fake::new();
        fake.put(trial, manifest("0.2.0", &url, &"b".repeat(64)).as_bytes());
        // SAFETY: a variable only this test reads or writes.
        unsafe { std::env::set_var("HUB_TEST_SELFUPDATE_MANIFEST_X7", trial) };
        let got = check(&APP, &fake);
        // SAFETY: as above.
        unsafe { std::env::remove_var("HUB_TEST_SELFUPDATE_MANIFEST_X7") };
        assert_eq!(got.unwrap().unwrap().version.to_string(), "0.2.0");
        assert_eq!(fake.asked(), vec![trial.to_string()]);
    }

    #[test]
    fn a_manifest_that_is_not_there_or_not_a_manifest_is_an_error_not_a_panic() {
        let fake = Fake::new();
        assert!(check_pinned(&test_app("0.1.0"), &fake, Some(BASE)).is_err());
        fake.put(MURL, b"\xff\xfe not a manifest \0");
        assert!(check_pinned(&test_app("0.1.0"), &fake, Some(BASE)).is_err());
        fake.put(MURL, b"manifest: 1\nversion: 0.2.0\n");
        assert!(check_pinned(&test_app("0.1.0"), &fake, Some(BASE)).is_err());
    }

    #[test]
    fn stage_writes_the_verified_download_beside_the_exe_and_replaces_nothing() {
        let (fake, dir, exe, offer) = world("stage", b"new hub");
        let st = stage(&offer, &exe, &fake).unwrap();
        assert_eq!(st.version, offer.version);
        assert_eq!(st.size, 7);
        assert_eq!(st.download, offer.download);
        assert_eq!(read(&exe), b"old hub");
        assert_eq!(read(&downloaded(&exe)), b"new hub");
        // `.new` is the shared updater's, written only when it swaps.
        assert!(!swap::staged(&exe).exists());
        assert!(!swap::retired(&exe).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_hash_mismatch_is_refused_and_nothing_is_swapped_or_left() {
        let (fake, dir, exe, mut offer) = world("mismatch", b"new hub");
        offer.download = Download::new(
            offer.download.url.clone(),
            update::sha256_hex(b"something else"),
        );
        let e = stage(&offer, &exe, &fake).unwrap_err();
        assert!(e.contains("SHA-256"), "{e}");
        assert_eq!(read(&exe), b"old hub");
        assert!(!downloaded(&exe).exists());
        assert!(!swap::staged(&exe).exists());
        assert!(!swap::retired(&exe).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_download_leaves_nothing() {
        let (fake, dir, exe, mut offer) = world("nodl", b"new hub");
        offer.download = Download::new(format!("{BASE}download/v9/missing.exe"), "a".repeat(64));
        assert!(stage(&offer, &exe, &fake).is_err());
        assert!(!downloaded(&exe).exists());
        assert!(!swap::staged(&exe).exists());
        assert_eq!(read(&exe), b"old hub");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_busy_install_defers_the_swap_and_an_idle_hub_swaps() {
        let (fake, dir, exe, offer) = world("busy", b"new hub");
        let st = stage(&offer, &exe, &fake).unwrap();
        assert_eq!(apply_when_idle(&st, true), Apply::Deferred);
        assert_eq!(apply_when_idle(&st, true), Apply::Deferred);
        // Nothing moved while the install ran, and the download waits.
        assert_eq!(read(&exe), b"old hub");
        assert_eq!(read(&downloaded(&exe)), b"new hub");
        assert!(!swap::retired(&exe).exists());
        assert_eq!(apply_when_idle(&st, false), Apply::Swapped);
        assert_eq!(read(&exe), b"new hub");
        assert_eq!(read(&swap::retired(&exe)), b"old hub");
        assert!(!swap::staged(&exe).exists());
        assert!(!downloaded(&exe).exists());
        // The next start tidies the old copy away.
        clean_up(&exe);
        assert!(!swap::retired(&exe).exists());
        assert_eq!(read(&exe), b"new hub");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_swap_that_cannot_clear_the_way_leaves_the_old_exe_and_no_staged_file() {
        let (fake, dir, exe, offer) = world("swapfail", b"new hub");
        let st = stage(&offer, &exe, &fake).unwrap();
        // A folder with something in it where the retired copy goes: the swap cannot clear the
        // way, so it fails before the exe is touched, and must leave no staged file behind.
        // (The put-back after the exe was moved aside is the next test.)
        let in_the_way = swap::retired(&exe);
        std::fs::create_dir_all(in_the_way.join("in-the-way")).unwrap();
        let r = apply_when_idle(&st, false);
        assert!(matches!(r, Apply::Failed(_)), "{r:?}");
        assert_eq!(read(&exe), b"old hub", "the old exe is back");
        assert!(!swap::staged(&exe).exists(), "no .new left");
        assert!(!downloaded(&exe).exists(), "the spent download is gone");
        assert!(
            in_the_way.join("in-the-way").exists(),
            "nothing else touched"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_version_is_recorded_only_for_the_installed_exe_in_the_entrys_folder_and_never_in_a_sandbox()
     {
        let exe = Path::new(r"C:\Users\x\AppData\Local\Programs\Hub\hub.exe");
        let home = Path::new(r"C:\Users\x\AppData\Local\Programs\Hub");
        assert!(records_version(exe, Some(exe), Some(home), false));
        // Windows compares paths without case, with either slash, and without a trailing one.
        for loc in [
            r"c:\users\X\appdata\local\programs\HUB",
            r"C:/Users/x/AppData/Local/Programs/Hub/",
            r"\\?\C:\Users\x\AppData\Local\Programs\Hub",
        ] {
            assert!(
                records_version(exe, Some(exe), Some(Path::new(loc)), false),
                "{loc}"
            );
        }
        // A cargo build or another copy (no installed exe, or another path).
        assert!(!records_version(exe, None, Some(home), false));
        assert!(!records_version(
            exe,
            Some(Path::new(r"D:\other\hub.exe")),
            Some(home),
            false
        ));
        // No entry: nothing to record into.
        assert!(!records_version(exe, Some(exe), None, false));
        // A scratch run, which must never write this PC's real entry.
        assert!(!records_version(exe, Some(exe), Some(home), true));
    }

    #[test]
    fn a_portable_hub_does_not_write_the_installed_hubs_entry() {
        // The portable `hub.exe` updates itself (it is not a cargo build), but the entry's
        // InstallLocation is the setup's folder, which is not where this copy lives.
        let portable = Path::new(r"D:\tools\hub.exe");
        let setup = Path::new(r"C:\Users\x\AppData\Local\Programs\Hub");
        assert!(!records_version(
            portable,
            Some(portable),
            Some(setup),
            false
        ));
        // A sibling folder that only starts the same is not the same folder either.
        let exe = Path::new(r"C:\Users\x\AppData\Local\Programs\Hub2\hub.exe");
        assert!(!records_version(exe, Some(exe), Some(setup), false));
        let called = Cell::new(false);
        record_after_swap(portable, Some(portable), Some(setup), &|_| None, &|| {
            called.set(true)
        });
        assert!(!called.get());
    }

    #[test]
    fn the_hub_data_variable_stops_the_recording() {
        let exe = Path::new(r"C:\Users\x\AppData\Local\Programs\Hub\hub.exe");
        let home = Path::new(r"C:\Users\x\AppData\Local\Programs\Hub");
        let calls = Cell::new(0);
        let record = || calls.set(calls.get() + 1);
        // No variable: recorded. The variable set (to anything): not.
        record_after_swap(exe, Some(exe), Some(home), &|_| None, &record);
        assert_eq!(calls.get(), 1);
        let seen = Cell::new(false);
        let env = |name: &str| {
            seen.set(seen.get() || name == "HUB_DATA");
            (name == "HUB_DATA").then(|| std::ffi::OsString::from(r"C:\scratch"))
        };
        record_after_swap(exe, Some(exe), Some(home), &env, &record);
        assert!(seen.get(), "HUB_DATA is the variable asked for");
        assert_eq!(calls.get(), 1, "a sandboxed run records nothing");
        // Another variable does not stop it.
        record_after_swap(
            exe,
            Some(exe),
            Some(home),
            &|n| (n == "OTHER").then(|| "x".into()),
            &record,
        );
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn the_after_step_runs_once_for_a_swap_and_never_for_a_deferral_or_a_failure() {
        let (fake, dir, exe, offer) = world("after", b"new hub");
        let st = stage(&offer, &exe, &fake).unwrap();
        let calls = Cell::new(0);
        let after = |s: &Staged| {
            assert_eq!(s.version, offer.version);
            calls.set(calls.get() + 1)
        };
        assert_eq!(apply_with(&st, true, &after), Apply::Deferred);
        assert_eq!(calls.get(), 0);
        // A failed swap (a folder in the way of the retired copy).
        let in_the_way = swap::retired(&exe);
        std::fs::create_dir_all(in_the_way.join("x")).unwrap();
        assert!(matches!(apply_with(&st, false, &after), Apply::Failed(_)));
        assert_eq!(calls.get(), 0);
        std::fs::remove_dir_all(&in_the_way).unwrap();
        let st = stage(&offer, &exe, &fake).unwrap();
        assert_eq!(apply_with(&st, false, &after), Apply::Swapped);
        assert_eq!(calls.get(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_quit_swaps_the_same_way_and_defers_while_an_install_runs() {
        let (fake, dir, exe, offer) = world("quit", b"new hub");
        let st = stage(&offer, &exe, &fake).unwrap();
        assert_eq!(apply_on_quit(&st, true), Apply::Deferred);
        assert_eq!(read(&exe), b"old hub");
        assert_eq!(apply_on_quit(&st, false), Apply::Swapped);
        assert_eq!(read(&exe), b"new hub");
        assert_eq!(read(&swap::retired(&exe)), b"old hub");
        assert!(!downloaded(&exe).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_swap_that_fails_leaves_the_old_exe_in_its_place() {
        use std::os::windows::fs::OpenOptionsExt;
        let (fake, dir, exe, offer) = world("putback", b"new hub");
        let st = stage(&offer, &exe, &fake).unwrap();
        // Hold `.new` open, sharing read and write but not delete, so the shared install cannot
        // put the new Hub in place. Since the guarded install (one-step replace, CS20) the exe is
        // never moved aside first, so there is no half-way state: the old exe stays.
        let new = swap::staged(&exe);
        std::fs::write(&new, b"").unwrap();
        let hold = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1 | 2)
            .open(&new)
            .unwrap();
        let r = apply_when_idle(&st, false);
        drop(hold);
        assert!(matches!(r, Apply::Failed(_)), "{r:?}");
        assert_eq!(read(&exe), b"old hub", "the old exe is in its place");
        assert!(!swap::retired(&exe).exists(), "and not left aside");
        assert!(!downloaded(&exe).exists(), "the spent download is gone");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn another_updater_holding_the_lock_leaves_the_exe_and_keeps_the_download() {
        let (fake, dir, exe, offer) = world("locked", b"new hub");
        begin(&exe).unwrap();
        let st = stage(&offer, &exe, &fake).unwrap();
        // Another updater (a second Hub, or the shared updater of the installer) holds the lock.
        let mut lock = exe.clone().into_os_string();
        lock.push(".lck");
        let held = std::fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock)
            .unwrap();
        held.try_lock().unwrap();
        assert_eq!(apply_when_idle(&st, false), Apply::Busy);
        assert_eq!(read(&exe), b"old hub", "nothing was touched");
        assert!(downloaded(&exe).exists(), "the download waits for the lock");
        drop(held);
        assert_eq!(apply_when_idle(&st, false), Apply::Swapped);
        assert_eq!(read(&exe), b"new hub");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_guarded_install_never_writes_the_installed_apps_entry_itself() {
        // Hub records the entry itself, only where that is true and never on a quit (D-049).
        assert_eq!(guarded_app().uninstall_key, None);
        assert_eq!(app().uninstall_key, Some(UNINSTALL_KEY));
    }

    #[test]
    fn a_staged_file_that_changed_on_the_disk_is_not_swapped_in() {
        let (fake, dir, exe, offer) = world("tamper", b"new hub");
        let st = stage(&offer, &exe, &fake).unwrap();
        std::fs::write(downloaded(&exe), b"evil hub").unwrap();
        let r = apply_when_idle(&st, false);
        assert_eq!(
            r,
            Apply::Failed("the staged update changed on the disk".to_string())
        );
        assert_eq!(read(&exe), b"old hub");
        assert!(!swap::staged(&exe).exists());
        assert!(!downloaded(&exe).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_staged_file_that_vanished_is_a_failure_not_a_panic() {
        let (fake, dir, exe, offer) = world("vanish", b"new hub");
        let st = stage(&offer, &exe, &fake).unwrap();
        std::fs::remove_file(downloaded(&exe)).unwrap();
        assert!(matches!(apply_when_idle(&st, false), Apply::Failed(_)));
        assert_eq!(read(&exe), b"old hub");
        assert!(!swap::staged(&exe).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_folder_where_the_download_should_be_is_a_failure_not_a_read() {
        let (fake, dir, exe, offer) = world("notfile", b"new hub");
        let st = stage(&offer, &exe, &fake).unwrap();
        std::fs::remove_file(downloaded(&exe)).unwrap();
        std::fs::create_dir(downloaded(&exe)).unwrap();
        assert!(matches!(apply_when_idle(&st, false), Apply::Failed(_)));
        assert_eq!(read(&exe), b"old hub");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn clean_up_removes_what_an_update_left_and_a_download_never_applied() {
        let dir = scratch("cleanup");
        let exe = dir.join("hub.exe");
        std::fs::write(&exe, b"hub").unwrap();
        for p in [swap::retired(&exe), swap::staged(&exe), downloaded(&exe)] {
            std::fs::write(p, b"left over").unwrap();
        }
        clean_up(&exe);
        assert_eq!(read(&exe), b"hub", "the exe stays");
        for p in [swap::retired(&exe), swap::staged(&exe), downloaded(&exe)] {
            assert!(!p.exists(), "{}", p.display());
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_restart_target_is_the_installed_exe_never_a_leftover() {
        let dir = scratch("target");
        let exe = dir.join("hub.exe");
        assert_eq!(restart_target(&exe), None, "no exe, nothing to start");
        std::fs::write(&exe, b"x").unwrap();
        assert_eq!(restart_target(&exe), Some(exe.clone()));
        std::fs::write(swap::staged(&exe), b"x").unwrap();
        assert_eq!(restart_target(&swap::staged(&exe)), None);
        std::fs::write(swap::retired(&exe), b"x").unwrap();
        assert_eq!(restart_target(&swap::retired(&exe)), None);
        assert!(restart(&dir.join("absent.exe")).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_status_says_what_the_window_shows() {
        let (_f, dir, exe, offer) = world("status", b"new hub");
        assert_eq!(Status::None.label(), "");
        assert_eq!(
            Status::Available(offer.clone()).label(),
            "Hub 0.2.0 is available"
        );
        assert_eq!(
            Status::Downloading(offer.version.clone()).label(),
            "Downloading Hub 0.2.0..."
        );
        let st = Staged {
            version: offer.version.clone(),
            exe,
            download: offer.download.clone(),
            size: 7,
        };
        assert_eq!(
            Status::Ready(st).label(),
            "Hub 0.2.0 is ready: restart to finish"
        );
        assert!(
            Status::Failed("x".into())
                .label()
                .contains("could not update")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_the_installed_hub_finds_its_uninstaller() {
        let root = std::env::temp_dir().join(format!("hubtest-uninstaller-{}", std::process::id()));
        let (home, other) = (root.join("Hub"), root.join("other"));
        for d in [&home, &other] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("unins000.exe"), b"x").unwrap();
            std::fs::write(d.join("tool.exe"), b"x").unwrap();
        }
        let quoted = |p: PathBuf| format!("\"{}\"", p.display());
        let exe = home.join("hub.exe");
        let un = home.join("unins000.exe");
        assert_eq!(
            uninstaller_in(&exe, &home, &quoted(un.clone())),
            Some(un.clone())
        );
        // Another copy, another folder's uninstaller, another program, a missing file, garbage.
        let elsewhere = other.join("hub.exe");
        assert_eq!(uninstaller_in(&elsewhere, &home, &quoted(un)), None);
        for command in [
            quoted(other.join("unins000.exe")),
            quoted(home.join("tool.exe")),
            quoted(home.join("unins001.exe")),
            String::new(),
            "\"".into(),
        ] {
            assert_eq!(uninstaller_in(&exe, &home, &command), None, "{command}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
