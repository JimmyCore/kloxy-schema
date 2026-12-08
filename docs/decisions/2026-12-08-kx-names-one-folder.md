---
title: One code folder and kx crate names
status: accepted
---

## Decision
- One code folder `kloxy/` (rename of `macschema-rs/`); the `kloxy-rs` junction goes away.
- Crates are renamed to `kx…` (`msformat` → `kxewf`, `msplc` → `kxplc`, `mscatalog` → `kxcatalog`, `msai` → `kxai`,
  `msproject` → `kxsdk`, `mscore` → `kxcore`, `msdesk` → `kxdesk`); `kxmodel`, `kxscript`, `kxtest` stay.
- Data folder, keychain and sidecar files keep their `schemagpt` names.
- Done in one step after the running branches are merged; everyone branches off again afterwards. The layer cut and
  the order are planned in `plans/architecture.md`.
