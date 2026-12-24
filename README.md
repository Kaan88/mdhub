# Hub

**Hub is retired. 0.1.11 is its last version, and you can uninstall it: your apps stay installed.**
Most of them update themselves; for Purge, Claude Workers and mdcap see the
[0.1.11 notes](docs/release-notes/0.1.11.md).

A launcher and updater for eleven apps: **mdedit**, **mdview**, **Sprawl**, **Inbound**, **Purge**,
**mdmail**, **Claude Switch**, **Sözlük**, **Claude Workers**, **mdcap** and **mdfan**. One
window shows which are installed, which has an update, what the update brings, and installs,
updates, rolls back and opens them. Windows only. Released on
`Kaan88/mdhub`, each version from a pushed tag.

```
crates/hub-core   headless and tested: catalog, hub.txt parser, detection, checking,
                  downloading, installing, Hub's own files
bins/hub          the window (winit + softbuffer, every control drawn) and `hub --shot`
tools/            write-hub-txt.ps1 (what each app's release workflow calls), samples/
tests/            shots.sh, shots-check.sh
docs/             STATE, DECISIONS, DESIGN, CODE, COMPLIANCE, APP-CHANGES, INTERFACES, RELEASE
```

How it works, in four lines: each app's release carries one `hub.txt`; Hub reads
`github.com/Kaan88/<repo>/releases/latest/download/hub.txt`, nothing else (no API, no token);
every download is checked against the SHA-256 in that file before anything is placed or run.
Hub asks running apps to close or delegates shutdown to their installer, as for mdcap and mdfan.

Build and try it with the four scratch `HUB_*` paths from `docs/CODE.md`:

```
cargo build --release -p hub --features test-hooks
target/release/hub.exe --behind --shot target/out.png --demo main --dark
bash tests/shots.sh target/shots             # every state x view x theme x two sizes
cargo test --release --workspace
```

Start here: `CLAUDE.md`, then `docs/STATE.md`.

**Working on another app for Hub?** Read [docs/COMPLIANCE.md](docs/COMPLIANCE.md): what a release, the
installer and the exe must do so Hub can detect, check and update it.
