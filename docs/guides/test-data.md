# Test data

Tests fail loudly when data is missing. `cargo xtask testdata` restores what is not in the repository; CI runs it
too.

| Data | Source | Restore |
|---|---|---|
| `vendor/ewf/referenz/` | public download `https://www.macschema.ch/Downloads/MacSchema_Data.zip` and `MacSchema_Package.zip` | `cargo xtask testdata`: downloads into `vendor/ewf/downloads/`, unpacks the Mac ZIPs with readable names |
| `macschema-rs/testdata/Schema_A3.ewf` | sample project from `MacSchema_Package` | `cargo xtask testdata` copies it from `01_Schemas/01_Elektrotechnik/` of the package |
| Mehrzweckhalle Nord | own project, in the repository | `git checkout` |

`vendor/` and `Schema_A3` are third-party data and never go into the repository. Worktrees only link them; remove a
worktree with `cargo xtask worktree remove <name>`, never with `git worktree remove` (it deletes the linked data in
the main folder).
