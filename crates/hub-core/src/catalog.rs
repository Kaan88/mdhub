//! The apps Hub knows: compiled in. Adding one is a new entry and a release of Hub.
//! Scope, by the owner: mdedit, mdview, Sprawl, Inbound, Purge, mdmail, Claude Switch, Sözlük,
//! Claude Workers, mdcap, mdfan.

/// How Hub handles a running app before installing an update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClosePolicy {
    /// Ask the app's top-level windows to close and require it to exit.
    WaitForExit,
    /// Ask the windows to close, then let Setup handle any processes that remain (D-029).
    AskThenSetup,
    /// Leave shutdown entirely to Setup. The specified exit code means it could not close the app.
    SetupOnly { busy_exit_code: u32 },
}

pub struct CatalogApp {
    /// Lower-case id; the `app:` of its hub.txt.
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    /// Repository under `Kaan88`.
    pub repo: &'static str,
    /// Executable Hub starts, relative to the install folder.
    pub exe: &'static str,
    /// Arguments Hub starts it with.
    pub launch_args: &'static [&'static str],
    /// Folder under `%LOCALAPPDATA%\Programs` (per user installs).
    pub folder: &'static str,
    /// Program Files folder name for a machine install (`Sprawl`), if any.
    pub machine_folder: Option<&'static str>,
    /// Inno `AppId` uninstall subkeys (`{GUID}_is1`, `Sprawl_is1`).
    pub uninstall_keys: &'static [&'static str],
    /// Additional executables (relative) to check for before an install.
    pub wait: &'static [&'static str],
    pub close: ClosePolicy,
    /// The format-1/2 manifest file of the release that mdedit and mdview publish; a stopgap
    /// until their release carries hub.txt. None for apps that have no such file.
    pub legacy_manifest: Option<&'static str>,
    /// Tile colour and glyph name for the window.
    pub tile: [u8; 3],
    pub glyph: &'static str,
}

pub const CATALOG: [CatalogApp; 11] = [
    CatalogApp {
        id: "mdedit",
        name: "mdedit",
        blurb: "Light text editor with syntax highlighting",
        repo: "markdown-editor-rs",
        exe: "mdedit.exe",
        launch_args: &[],
        folder: "mdedit",
        machine_folder: None,
        uninstall_keys: &["{C58A9AB1-8337-4056-9953-04E92C05F414}_is1"],
        wait: &["mdedit-ai.exe", "mdview-engine.exe"],
        close: ClosePolicy::WaitForExit,
        legacy_manifest: Some("mdedit-update-2.txt"),
        tile: [0x2f, 0x6f, 0xd6],
        glyph: "edit",
    },
    CatalogApp {
        id: "mdview",
        name: "mdview",
        blurb: "Markdown viewer",
        repo: "markdown-viewer-rs",
        exe: "mdview.exe",
        launch_args: &[],
        folder: "mdview",
        machine_folder: None,
        uninstall_keys: &["{B7E2F4A9-3D1C-4C58-A6E0-91D5C8F27B34}_is1"],
        wait: &["mdview-engine.exe"],
        close: ClosePolicy::WaitForExit,
        legacy_manifest: Some("mdview-update.txt"),
        tile: [0x1d, 0x7d, 0x6b],
        glyph: "view",
    },
    CatalogApp {
        id: "sprawl",
        name: "Sprawl",
        blurb: "Disk space analyzer and cleaner",
        repo: "sprawl",
        exe: "sprawl.exe",
        launch_args: &[],
        folder: "Sprawl",
        machine_folder: Some("Sprawl"),
        uninstall_keys: &["Sprawl_is1"],
        wait: &[],
        close: ClosePolicy::AskThenSetup,
        legacy_manifest: None,
        tile: [0xc0, 0x6a, 0x1a],
        glyph: "folder",
    },
    CatalogApp {
        id: "inbound",
        name: "Inbound",
        blurb: "Download manager: HTTP, torrents, remote files",
        repo: "inbound",
        exe: "app\\DownloadManager.Host.exe",
        launch_args: &["--open"],
        folder: "Inbound Download Manager",
        machine_folder: None,
        uninstall_keys: &["{6F4B7C2E-3D91-4E8A-9B57-2C1D0A8E5F13}_is1"],
        wait: &[
            "app\\DownloadManager.Host.exe",
            "app\\DownloadManager.Desktop.WinUI.exe",
            "app\\DownloadManager.NativeHost.exe",
            "app\\DownloadManager.Server.exe",
        ],
        close: ClosePolicy::AskThenSetup,
        legacy_manifest: None,
        tile: [0x1d, 0x8a, 0x9e],
        glyph: "download",
    },
    CatalogApp {
        id: "purge",
        name: "Purge",
        blurb: "Uninstalls programs and the leftovers they leave behind",
        repo: "purge",
        exe: "Purge.exe",
        launch_args: &[],
        folder: "Purge",
        machine_folder: Some("Purge"),
        uninstall_keys: &["{7C1B9E64-2D58-4F1A-9B03-6E4C5A8D7F21}_is1"],
        // The engine is a windowless child of the window; the broker is an elevated helper with
        // no window. Neither can be asked to close, so the setup closes them (D-029, D-030).
        wait: &["purge-engine.exe", "purge-broker.exe"],
        close: ClosePolicy::AskThenSetup,
        legacy_manifest: None,
        tile: [0x25, 0x63, 0xeb],
        glyph: "delete",
    },
    CatalogApp {
        id: "mdmail",
        name: "mdmail",
        blurb: "Mail, calendar, contacts and files for JMAP servers",
        repo: "mdmail",
        exe: "mdmail.exe",
        launch_args: &[],
        folder: "mdmail",
        machine_folder: None,
        uninstall_keys: &["{ACE04D99-4564-4E70-9A43-FE47A6A0E3B5}_is1"],
        wait: &["mdmail.exe", "barbican.exe"],
        close: ClosePolicy::AskThenSetup,
        legacy_manifest: None,
        tile: [0xa4, 0x51, 0x39],
        glyph: "globe",
    },
    CatalogApp {
        id: "claude-switch",
        name: "Claude Switch",
        blurb: "Claude Code sessions under several accounts",
        repo: "claude-switch",
        exe: "claude-switch.exe",
        launch_args: &[],
        folder: "Claude Switch",
        machine_folder: None,
        uninstall_keys: &["{4F2C369B-84AF-4A46-AE8B-D22103025F78}_is1"],
        wait: &[],
        // Let Switch confirm quitting with live terminal tabs; Setup must not close it (D-035).
        close: ClosePolicy::WaitForExit,
        legacy_manifest: None,
        tile: [0xd9, 0x77, 0x57],
        glyph: "code",
    },
    CatalogApp {
        id: "sozluk",
        name: "Sözlük",
        blurb: "Offline TDK Türkçe Sözlük: look up, check subtitle lines",
        repo: "tdk-sozluk-rs",
        exe: "sozluk.exe",
        launch_args: &[],
        // Per-user Inno setup (installer/sozluk.iss in the app's repository): DefaultDirName
        // `{localappdata}\Programs\Sozluk`, AppId below. The installer sets CloseApplications=yes.
        folder: "Sozluk",
        machine_folder: None,
        uninstall_keys: &["{4FB1F2BC-2BEF-4862-B431-0EE595F96973}_is1"],
        wait: &["sozluk.exe"],
        close: ClosePolicy::AskThenSetup,
        legacy_manifest: None,
        tile: [0xc6, 0x28, 0x28],
        glyph: "view",
    },
    CatalogApp {
        id: "claude-workers",
        name: "Claude Workers",
        blurb: "Hand Claude Code tasks to workers on other models",
        repo: "claude-workers",
        exe: "claude-workers.exe",
        launch_args: &[],
        folder: "Claude Workers",
        machine_folder: None,
        uninstall_keys: &["{a95ad41d-45dc-4d47-a6bc-67ba26bd9cd9}_is1"],
        wait: &["claude-workers.exe"],
        // Inno closes the desktop exe. The bridge runs under Node.js outside the install folder.
        close: ClosePolicy::AskThenSetup,
        legacy_manifest: None,
        tile: [0x35, 0x70, 0x73],
        glyph: "code",
    },
    CatalogApp {
        id: "mdcap",
        name: "mdcap",
        blurb: "Screenshots and screen recordings for Windows 11",
        repo: "mdcap",
        exe: "mdcap.exe",
        launch_args: &[],
        folder: "mdcap",
        machine_folder: None,
        uninstall_keys: &["{F4461865-8F2D-44DD-9603-B7F0EB28112D}_is1"],
        wait: &["mdcap.exe", "mdcap-app.exe"],
        // Setup asks the tray resident to quit and refuses while it is busy.
        close: ClosePolicy::SetupOnly { busy_exit_code: 7 },
        legacy_manifest: None,
        tile: [0x1c, 0x78, 0x8d],
        glyph: "view",
    },
    CatalogApp {
        id: "mdfan",
        name: "mdfan",
        blurb: "PawnIO required · MSI MPG Z790 Carbon WiFi only",
        repo: "mdfan",
        exe: "mdfan.exe",
        launch_args: &[],
        folder: "mdfan",
        machine_folder: Some("mdfan"),
        uninstall_keys: &["{F5D2FACA-CB5A-4FD8-ADC5-22D9113A56CD}_is1"],
        wait: &["mdfan.exe"],
        // Setup stops the elevated engine in PrepareToInstall (Inno exit 7 on refusal).
        close: ClosePolicy::SetupOnly { busy_exit_code: 7 },
        legacy_manifest: None,
        tile: [0x10, 0x16, 0x2e],
        glyph: "gear",
    },
];

pub fn find(id: &str) -> Option<&'static CatalogApp> {
    CATALOG.iter().find(|a| a.id == id)
}

impl CatalogApp {
    /// `https://github.com/Kaan88/<repo>/releases/latest/download/<file>`
    pub fn latest_url(&self, file: &str) -> String {
        format!(
            "https://github.com/Kaan88/{}/releases/latest/download/{file}",
            self.repo
        )
    }
    /// A URL a manifest of this app may name: under its own repository's releases only.
    pub fn url_allowed(&self, url: &str) -> bool {
        url.starts_with(&format!(
            "https://github.com/Kaan88/{}/releases/download/",
            self.repo
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_apps_whose_own_setup_can_finish_shutdown_use_the_brief_wait() {
        let flagged: Vec<&str> = CATALOG
            .iter()
            .filter(|a| a.close == ClosePolicy::AskThenSetup)
            .map(|a| a.id)
            .collect();
        assert_eq!(
            flagged,
            [
                "sprawl",
                "inbound",
                "purge",
                "mdmail",
                "sozluk",
                "claude-workers",
            ]
        );
    }

    #[test]
    fn mdmails_entry_matches_its_installer() {
        let b = find("mdmail").unwrap();
        assert_eq!(b.exe, "mdmail.exe");
        assert_eq!(b.folder, "mdmail");
        assert_eq!(b.machine_folder, None);
        assert_eq!(
            b.uninstall_keys,
            ["{ACE04D99-4564-4E70-9A43-FE47A6A0E3B5}_is1"]
        );
        assert!(b.wait.contains(&"mdmail.exe"));
        assert!(b.wait.contains(&"barbican.exe"));
        assert!(b.url_allowed("https://github.com/Kaan88/mdmail/releases/download/v0.1.0/x"));
        assert!(!b.url_allowed("https://github.com/Kaan88/inbound/releases/download/v0.1.0/x"));
    }

    #[test]
    fn claude_switch_matches_its_per_user_setup_and_waits_for_a_normal_quit() {
        let app = find("claude-switch").unwrap();
        assert_eq!(app.exe, "claude-switch.exe");
        assert_eq!(app.folder, "Claude Switch");
        assert_eq!(app.machine_folder, None);
        assert_eq!(
            app.uninstall_keys,
            ["{4F2C369B-84AF-4A46-AE8B-D22103025F78}_is1"]
        );
        assert!(app.wait.is_empty());
        assert_eq!(app.close, ClosePolicy::WaitForExit);
        assert_eq!(app.legacy_manifest, None);
        assert_eq!(
            app.latest_url("hub.txt"),
            "https://github.com/Kaan88/claude-switch/releases/latest/download/hub.txt"
        );
    }

    #[test]
    fn sozluks_entry_matches_its_installer() {
        let app = find("sozluk").unwrap();
        assert_eq!(app.name, "Sözlük");
        assert_eq!(app.repo, "tdk-sozluk-rs");
        assert_eq!(app.exe, "sozluk.exe");
        assert_eq!(app.folder, "Sozluk");
        assert_eq!(app.machine_folder, None);
        assert_eq!(
            app.uninstall_keys,
            ["{4FB1F2BC-2BEF-4862-B431-0EE595F96973}_is1"]
        );
        assert!(app.wait.contains(&"sozluk.exe"));
        assert_eq!(app.legacy_manifest, None);
        assert_eq!(
            app.latest_url("hub.txt"),
            "https://github.com/Kaan88/tdk-sozluk-rs/releases/latest/download/hub.txt"
        );
    }

    #[test]
    fn claude_workers_matches_its_per_user_setup() {
        let app = find("claude-workers").unwrap();
        assert_eq!(app.name, "Claude Workers");
        assert_eq!(
            app.blurb,
            "Hand Claude Code tasks to workers on other models"
        );
        assert_eq!(app.repo, "claude-workers");
        assert_eq!(app.exe, "claude-workers.exe");
        assert!(app.launch_args.is_empty());
        assert_eq!(app.folder, "Claude Workers");
        assert_eq!(app.machine_folder, None);
        assert_eq!(
            app.uninstall_keys,
            ["{a95ad41d-45dc-4d47-a6bc-67ba26bd9cd9}_is1"]
        );
        assert_eq!(app.wait, ["claude-workers.exe"]);
        assert_eq!(app.close, ClosePolicy::AskThenSetup);
        assert_eq!(app.legacy_manifest, None);
        assert_eq!(
            app.latest_url("hub.txt"),
            "https://github.com/Kaan88/claude-workers/releases/latest/download/hub.txt"
        );
        assert!(app.url_allowed(
            "https://github.com/Kaan88/claude-workers/releases/download/v0.3.1/claude-workers-setup-0.3.1.exe"
        ));
        assert!(!app.url_allowed(
            "https://github.com/Kaan88/claude-switch/releases/download/v0.3.1/claude-workers-setup-0.3.1.exe"
        ));
    }

    #[test]
    fn mdcap_matches_its_per_user_setup() {
        let app = find("mdcap").unwrap();
        assert_eq!(app.exe, "mdcap.exe");
        assert!(app.launch_args.is_empty());
        assert_eq!(app.folder, "mdcap");
        assert_eq!(app.machine_folder, None);
        assert_eq!(
            app.uninstall_keys,
            ["{F4461865-8F2D-44DD-9603-B7F0EB28112D}_is1"]
        );
        assert_eq!(app.wait, ["mdcap.exe", "mdcap-app.exe"]);
        assert_eq!(app.close, ClosePolicy::SetupOnly { busy_exit_code: 7 });
        assert_eq!(app.legacy_manifest, None);
        assert_eq!(
            app.latest_url("hub.txt"),
            "https://github.com/Kaan88/mdcap/releases/latest/download/hub.txt"
        );
    }

    #[test]
    fn mdfan_matches_its_machine_wide_setup() {
        let app = find("mdfan").unwrap();
        assert_eq!(app.exe, "mdfan.exe");
        assert!(app.launch_args.is_empty());
        assert_eq!(app.machine_folder, Some("mdfan"));
        assert_eq!(
            app.uninstall_keys,
            ["{F5D2FACA-CB5A-4FD8-ADC5-22D9113A56CD}_is1"]
        );
        assert_eq!(app.wait, ["mdfan.exe"]);
        assert_eq!(app.close, ClosePolicy::SetupOnly { busy_exit_code: 7 });
        assert_eq!(app.legacy_manifest, None);
        assert_eq!(
            app.latest_url("hub.txt"),
            "https://github.com/Kaan88/mdfan/releases/latest/download/hub.txt"
        );
    }

    #[test]
    fn only_mdcap_and_mdfan_leave_shutdown_entirely_to_setup() {
        let ids: Vec<_> = CATALOG
            .iter()
            .filter(|app| matches!(app.close, ClosePolicy::SetupOnly { .. }))
            .map(|app| app.id)
            .collect();
        assert_eq!(ids, ["mdcap", "mdfan"]);
    }

    #[test]
    fn inbounds_wait_list_has_every_program_its_stop_script_covers_that_hub_can_place() {
        let inbound = find("inbound").unwrap();
        for exe in [
            r"app\DownloadManager.Host.exe",
            r"app\DownloadManager.Desktop.WinUI.exe",
            r"app\DownloadManager.NativeHost.exe",
            r"app\DownloadManager.Server.exe",
        ] {
            assert!(inbound.wait.contains(&exe), "{exe}");
        }
    }

    #[test]
    fn purges_wait_list_has_its_windowless_helpers_and_its_key_is_the_inno_app_id() {
        let purge = find("purge").unwrap();
        assert_eq!(purge.exe, "Purge.exe");
        for exe in ["purge-engine.exe", "purge-broker.exe"] {
            assert!(purge.wait.contains(&exe), "{exe}");
        }
        assert_eq!(
            purge.uninstall_keys,
            ["{7C1B9E64-2D58-4F1A-9B03-6E4C5A8D7F21}_is1"]
        );
        assert_eq!(purge.machine_folder, Some("Purge"));
    }
}
