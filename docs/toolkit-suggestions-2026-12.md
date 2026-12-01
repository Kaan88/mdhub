# Toolkit suggestions, 2026-12

Toolkit main f70174e of 2026-12-01; pieces read from docs/features/*.md and CATALOGUE. Hub pins markdown-shared-rs at 7613c96 (2026-11-29, `Cargo.toml:12-15`, same in `Cargo.lock`), which is older than the piece below, so using one needs a bump to at least the merge commit of its PR (37d33b5, or any later main such as f70174e). The earlier survey did not cover this app; propgrid (#135), NumberField (#136) and datepicker (#137) have no place here: Hub has no numeric or date input (the check interval is a fixed choice list, `settings.rs`). Nothing was built; the toolkit kept its changes opt-in, so a bump should be source compatible, but that is not verified.

| Where | Piece | What it replaces or fills | Effort |
|---|---|---|---|
| `bins/hub/src/view.rs:508-541` (filter box of the toolbar) | `FramedField::with_underline_edge` (#140, merge commit 37d33b5) | The filter box hand-draws its frame (`p.frame`), the 2 px accent underline on focus (`view.rs:509-514`), the placeholder, the caret and the text. A `FramedField` with the underline edge draws the same look, caret and editing; the hand code and the `Hit::Filter` geometry shrink. The filter text and focus would move into the field's model (today `vm.filter`, `vm.filter_focus`). | M |
