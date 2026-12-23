# Drawing and recovery review · 2026-12-24

Workstream B on the [consolidation plan](../README.md#consolidation-before-new-work).
Starting revision `1c6d8afa`. Public, offline CH examples only.

## Print and native ownership

| Row | Reproduction and impact | Correction and retest |
|---|---|---|
| 12, 21 | The H01 field symbol put both pin names at the same printed origin. On 103 the pump S and R were both at (225, 204). The tag also encroached on the terminal numbers. | [Symbol definitions](../../kloxy/crates/kxcore/src/plant/jobs/starter/symbols.rs) place lettering in symbol coordinates and provide separate rows for device fields and terminal numbers. |
| 21 | Copying a populated cover put the index and instructions on principle and field sheets in other families. | [Assembly creation](../../kloxy/crates/kxcore/src/plant/jobs/starter/examples.rs) fills the cover after creating the sheets. |
| 12 | On 102 the unconnected L+ rail crossed the return conductor. The input card has L and minus terminals. Joining the crossing would change the circuit. | [Card drawing](../../kloxy/crates/kxplant/src/plc/draw.rs) omits floating rails without continuation markers. The four PLC drawing tests passed. |
| 13 | The PDF text bounds on 102 put seated channel labels inside their own module. The verifier treated them as unrelated symbols. | [Readability](../../kloxy/crates/kxcore/src/check/readability.rs) consults the registered placement and card link for each channel row. Foreign labels at the same position and duplicate text still fail. All five readability tests passed. |

The [profile regression](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating_job.rs)
opened all ten saved copies again. The production print check went from 22 failed sheets out
of 36 to zero. This uses the PDF renderer’s text bounds. Physical prints and independent
acceptance remain outstanding. The clause check still lacks evidence in each copy.
The 88 missing observations at baseline remain a separate issue for SCHEMA-25.

## Project and editor recovery

The project owns decisions and equipment bindings. The schematic owns terminal positions and
conductors. The [planning preview](../../kloxy/crates/kxcore/src/docs/planning.rs) includes the
drawing generation in its token. The desktop reads the sheet mapping from this preview.

- The 14 heating job tests passed. The extended H01 test also passed for both numbering schemes.
  The proposal for 1.5 kW linked the same pump to the principle and field sheets. Moving its
  feedback terminal invalidated the open proposal. Rejection left the sheet bytes unchanged.
  After saving, the old job preview also failed. Repeating the operation preserved the terminal
  move and the feedback path. The command contact failed as a substitute for feedback.
- 18 tests covering engineering sheets, stale inspector actions and history passed. These
  include school and retrofit copies, preservation of manual positions, rejection of stale
  edits, rollback and regeneration.
- The authored drawing manifest passed. The offline manifest replay encountered a Windows
  sharing violation at [native handoff](../../kloxy/crates/kxcli/tests/it/native.rs) while
  deleting the temporary authoring directory. The isolated rerun passed, including editing
  and reopening the native copy after removing that directory. The process holding the handle
  was unidentified. A should retain this failure for the combined CLI retest.

## SCHEMA-27 · Windows packaged build

The [external driver](../../kloxy/tools/desktop-access.ps1) ran the release binary produced
by the MSI build in isolated profiles with a fresh training copy. The first attempts exposed
a list item being read as plain text and fixed delays that raced sheet activation, focus and
inspection. The driver now reads the list rows, invokes controls through UI Automation and
waits for observable state transitions.

| Preset | Requested WebView | Observed WebView | Compared sheets | Steps | Report SHA-256 |
|---|---|---|---|---|---|
| h01-ch | de-CH, 100% | de, 100% | 101, 103 | 28 passed | `4826018A87A4E7562FE980F9D31E50845F40E50D3278C43A7D97B5B591010940` |
| h01-compact | en-US, 125% | en-US, 125% | 501, 503 | 28 passed | `EEBF5C61ECB4200B02901F608F659B67621EF397567E5DB37E909458D4DDCF66` |

Both runs read the proposed pump power and its previous empty value on each affected sheet,
discarded the change, deferred a separate decision and verified it after reopening. The
incomplete plant had a disabled release action. Invoking the obsolete delete action after
changing selection failed. The KXP and all files under the KXS folder remained byte-identical
across both negative checks. The German WebView returned only the primary language.
Installation and translation coverage are outside this result.

| Artifact | SHA-256 |
|---|---|
| MSI | `FDF85F0C457880855908BB6608AEF7931ECFBA239FC0A51F61A10D874FB759F5` |
| Desktop | `928DD865F53E1FA2156742ABA4201AB75DB7670ED139F35AEDE3B1EA8E3FD660` |
| CLI | `BE7452B1F09EDEC2D728C82EAF6E34E107ADF74DD54E0FC50E3004316B084621` |

The fast checks passed for formatting, Clippy, documentation, dependency direction, SDK
types and TypeScript. Keep the integrated comparison and release decision pending until the
two workstreams have reviewed and tested the same revision.
