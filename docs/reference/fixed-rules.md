# Fixed rules

Constants of the code that a company could in principle do differently, and that stay fixed on purpose. Everything else
a company does differently is a setting or master data ([plan](../archive/settings.md)). A constant is listed here with
the reason; `kloxy/crates/kxcore/tests/it/projekt/fixed_rules.rs` checks that every entry is still in the code and that
the list and the inventory in the test agree. A new constant of this kind is first a setting; it comes here only with a
decision.

| Constant | Where | Why it is fixed |
|---|---|---|
| `core_types` | `kxmodel/src/cable_type.rs` | The core colours of a power cable by core count are the colour sequences of HD 308 S2; a cable article states its own cores when it differs. |
| `COLOR_NAMES` | `kxmodel/src/wirelist.rs` | The names of the colours behind the IEC 60757 codes. |
| `CORE_COLORS` | `kxproject/src/fields/model.rs` | The colours a core can have: the IEC 60757 colours, the set the codes name. |
| `RAIL_STEP` | `kxsdk/src/wiring/rails.rs` | The distance of two rails is two grid steps; the packages and the terminal strips are drawn at that pitch. |
| `SLOT_ADDRESSES` | `kxplc/src/layout.rs` | A fact of the Saia PCD bus: the addresses of a slot. |
| `WATCHDOG_ADDRESS` | `kxplc/src/layout.rs` | A fact of the Saia PCD: the address of the watchdog. |
| `WATCHDOG_BASE` | `kxplc/src/layout.rs` | A fact of the Saia PCD: where the watchdog addresses start. |
| `TEXT_KINDS` | `kxsdk/src/standard/drawing/config.rs` | The text kinds of a device are the kinds of the EWF format; the standard sets values per kind. |
| `OPTION_WORDS` | `kxdocs/src/project/settings.rs` | The view options of EWF in the project header are the words EWF knows. |
| `MAX_COPIES` | `kxsdk/src/editing/array.rs` | A safety limit of the array tool, not a company rule. |

Fixed without a constant of their own:

- The title block fields every sheet must show (sheet title and project name) are the minimum of the document check; a
  company adds more through the setting `norm.free_title_fields`.
- The kinds of documents (cover, contents, circuit, principle, parts list, connections, layout, blank) follow IEC 61355-1;
  a company sets their order and which are required.
- A path grid is not a constant: the paths of a sheet come from the form's columns and the layout setting
  `standard.layout`.
