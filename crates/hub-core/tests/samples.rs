//! Every catalog app that has a release has a sample `hub.txt` (`tools/samples/<id>/hub.txt`,
//! carrying that release's real sizes and hashes) that Hub's parser accepts and that round-trips
//! through its writer. mdfan has a provisional sample made from a local build (D-055).
//! Apps awaiting a sample are named in [`NO_SAMPLE`]. The list is checked both ways (D-031).
use hub_core::catalog::{CATALOG, find};
use hub_core::manifest::{parse, write};
use hub_core::model::{Kind, Scope};

const SAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/samples/");

/// Catalog apps awaiting a release sample. Remove an id when its sample is added.
const NO_SAMPLE: &[&str] = &["mdmail", "claude-switch", "claude-workers"];

#[test]
fn every_catalog_apps_sample_parses_and_round_trips() {
    for app in CATALOG.iter() {
        let path = format!("{SAMPLES}{}/hub.txt", app.id);
        if NO_SAMPLE.contains(&app.id) {
            assert!(
                !std::path::Path::new(&path).exists(),
                "{} is listed in NO_SAMPLE but {path} exists: take it out of the list",
                app.id
            );
            continue;
        }
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let m = parse(&bytes, app).unwrap_or_else(|e| panic!("{}: {e}", app.id));
        assert_eq!(m.app, app.id);
        assert_eq!(parse(write(&m).as_bytes(), app), Ok(m), "{}", app.id);
    }
}

#[test]
fn mdfan_sample_describes_its_silent_machine_setup() {
    let app = find("mdfan").unwrap();
    let manifest = parse(include_bytes!("../../../tools/samples/mdfan/hub.txt"), app).unwrap();
    let entry = manifest.entry().unwrap();
    assert_eq!(entry.kind, Kind::Setup);
    assert_eq!(entry.exe.as_deref(), Some(app.exe));
    assert_eq!(
        entry.uninstall.as_deref(),
        app.uninstall_keys.first().copied()
    );
    assert_eq!(entry.wait, ["mdfan.exe"]);
    let setup = entry.setup.as_ref().unwrap();
    assert_eq!(setup.scope, Scope::Machine);
    assert_eq!(setup.silent, "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART");
    assert_eq!(setup.file.name, "mdfan-setup-0.1.0.exe");
    assert_eq!(
        setup.file.url,
        "https://github.com/Kaan88/mdfan/releases/download/v0.1.0/mdfan-setup-0.1.0.exe"
    );
}

/// The list names only catalog apps: a renamed or removed app must not leave a stale exemption
/// behind.
#[test]
fn every_app_with_no_sample_is_a_catalog_app() {
    for &id in NO_SAMPLE {
        assert!(
            CATALOG.iter().any(|a| a.id == id),
            "{id} is in NO_SAMPLE but is not in the catalog"
        );
    }
}
