# Test data

Tests fail loudly when data is missing. This is where the data comes from and how to restore it.

| Data | Source | Restore |
|---|---|---|
| `vendor/ewf/referenz/` | public download `https://www.macschema.ch/Downloads/MacSchema_Data.zip` and `MacSchema_Package.zip` | download with `curl -C -` (Invoke-WebRequest aborts) into `vendor/ewf/downloads/`; unpack with UTF-8 names, `:` → `_`, without `Icon\r` and `__MACOSX` (Mac ZIP) |
| `macschema-rs/testdata/Schema_A3.ewf` | sample project from `MacSchema_Package` | copy from `vendor/ewf/referenz/MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/` |
| Mehrzweckhalle Nord | own project, in the repository | `git checkout` |

`vendor/` and `Schema_A3` are third-party data and never go into the repository. Worktrees only link them; remove a
worktree with `tools/worktree.ps1 -Name … -Entfernen`, never with `git worktree remove` (it deletes the linked data in
the main folder).
