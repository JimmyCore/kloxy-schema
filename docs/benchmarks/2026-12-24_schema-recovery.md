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

## Review follow-up · isolated test installation

The packaged training runs above did not cover the scripted delivery. Review found
that this path skipped approval and both sheet comparisons. It also exposed a UI defect.
On conflicting power inputs the preview showed the old value and a conflict status
without showing the proposed alternative. The [decision display](../../kloxy/desktop/src/project/planning.ts)
now includes each alternative with its unit and distinguishes deferred decisions.
The driver reads back text inputs and expands the decision list based on its current state.

Built with `cargo xtask package`, then previewed, installed and verified using
[desktop-install.ps1](../../kloxy/tools/desktop-install.ps1) in a fresh local test root.
All three runs used package
`e4c41c768e9ab9e52b2d9f7a787476b8459141bb78184957e8cf384a5aadfb3b`.

| Input | Effective WebView | Sheet assertions | Steps | Access report SHA-256 |
|---|---|---|---|---|
| h01-ch | de, 100% | 101 and 103, empty to 1.5 kW | 28 passed | `81B64761FFFBDFE42DCA73961DC8C38E480199CE09C4FFBFB336EFB6BE6B7BEF` |
| h01-compact | en-US, 125% | 501 and 503, empty to 1.5 kW | 28 passed | `ACE3B845E7C07F773C087ECA6851A2E3A066AF5490F976F559A0E27E80FE299C` |
| Scripted native delivery | de, 100% | 101 and 103, 450 W retained, 1.5 kW alternative | 28 passed | `34757226AF439696F2830B2D28028922A32D6F6E3875E622D2A834BB0971039C` |

The scripted delivery passed 97 CLI steps before opening Studio. Replay SHA-256
`42834D0C5522A343246CC69B9555E39ADDBDAAD1B6F9140936B60BFCC74D7588`.
All three runs exercised the blocked release and invalidated delete action and reopened
the saved decision. The 46 desktop tests and 11 inspector and PLC tests passed.

The native handoff test keeps its executable outside the authoring tree to avoid
a Windows image lock during teardown. It still requires immediate successful removal of
the entire authoring tree before opening the native document. The original lock holder
remains unknown. The installed zoom check invokes the visible zoom command and requires
a lower percentage with the same selection. Simulated Ctrl-minus input was intermittent
at 125% display scaling. The command passed twice at 125% and once at 100%.

The test installation is local. This evidence does not establish a customer installation,
an upgrade, independent engineering approval or a successful integrated verification.

## Undo and redo · local office replay

The packaged desktop rebuilt 5,454 sheet models during 100 edits and 100 undo steps on
a single sheet in the generated 53-sheet project. The [regression](../../kloxy/crates/kxcore/tests/it/zeichnen/texts.rs)
failed at the first undo. [History](../../kloxy/crates/kxkxp/src/history.rs) now invalidates only
the changed sheet files for a local step. Shared data changes still invalidate the whole model
cache. The test checks both drawing bytes and the unchanged neighbour on undo and redo.
All 37 focused tests passed. The 500-sheet cache replay retained 16 drawings per format and
reproduced the original drawing after eviction, before and after the change.

The [desktop sampler](../../kloxy/tools/desktop-profile.ps1) ran once per format and agent mode
using isolated copies. The first package is the frozen baseline and the second contains
the history change. Values are baseline → corrected. Warm open averages ten reopen cycles.
Peak private memory includes WebView processes.

| Format | Offline reads | Cold open ms | Warm open ms | Save ms | Peak MiB | Sheet models built |
|---|---:|---:|---:|---:|---:|---:|
| KXS | 0 | 504 → 198 | 339 → 208 | 217 → 160 | 368 → 365 | 5454 → 202 |
| KXS | 10 | 574 → 258 | 322 → 214 | 312 → 204 | 368 → 363 | 5454 → 202 |
| EWF | 0 | 2557 → 2107 | 304 → 218 | 651 → 511 | 360 → 371 | 5454 → 202 |
| EWF | 10 | 2357 → 2106 | 303 → 262 | 663 → 571 | 377 → 364 | 5454 → 202 |

All burst samples ended with zero pending work. Each close released worker and cache entries.
The separate 15-second idle samples measured 0.129% → 0.155% machine CPU. Concurrent development
load varied. Only the model rebuild counts and state checks are deterministic. These debug
distributions on a development machine provide local diagnostics, with no hardware sign-off.

- Baseline package `504d3706a5abe0ad3c9950375244e20a836ff67f549af17443478e2a704ab46f`
- Corrected package `28cde5a2bb985e0d023b39dcf4e6397ae2f817215e703b49f9a59f6a484ca70f`

The corrected package also passed the three installed 28-step replays, including 97 CLI steps
for scripted delivery. Save now waits for the save control to become disabled before closing.
One standard launch did not observe Tab moving to the second sheet. The unchanged rerun passed.
The trace recorded a focused button but could not establish the cause. Keep the original
failure as an intermittent Windows input observation.

| Input | Corrected package access report SHA-256 |
|---|---|
| Standard | `9FD259B88B28585E8BF2AA8474CA6A6F39F45C4BE1572D23ADC27CB98ECF037B` |
| Compact | `61690B1D8875AEA53458AF0DAF894492A68CF15AA45D919F2B9E98A18437FC66` |
| Scripted delivery | `85FF3350278FC5A8BB5D0CCA9470EBFF2E28B0D4392DA73618BE72E9C48312BE` |
