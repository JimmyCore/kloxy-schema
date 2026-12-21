# Checked draft offline comparison

Both revisions ran the seven tests selected by `ki::messlatte` with no provider. The baseline used
`cargo xtask check --crate kxcore --filter ki::messlatte` and the candidate included kxagents and
kxdesk in the crate list. The two additional binaries contributed zero matching tests.

| Input | Git object |
|---|---|
| Baseline | `a2f5c250112e8b7f82b3690ce6f574dba4cd0464` |
| Candidate | `5860df982de87d2ed1b52c33ac51a50b0f5264fb` |
| [Common tasks](../../kloxy/crates/kxcore/examples/messlatte/aufgaben.rs) | `7084e8b2010a2639ed38ef289e07f2783f64997e` |
| [Common contracts](../../kloxy/crates/kxcore/tests/it/ki/held_out.json) | `d8d889368b7f7d138e1ba7d182348987c3a9664f` |
| [Additional pilot specification](../../kloxy/crates/kxcore/tests/it/ki/checked-draft.json) | `cb18fc5b7a1b4cee669f96f2908b0bda5dcfaf4d` |

## Matched observations

| Check | Baseline | Candidate |
|---|---|---|
| Common tests | 7 passed | 7 passed |
| Heat recovery return, valid and swapped | valid passed, fault detected | same |
| Smoke retrofit, preserved and displaced position | valid passed, fault detected | same |
| Glycol loop, correct and wrong channel | valid passed, fault detected | same |
| Scripted agent conversations, two rounds of three valid and three faulty cases | 6 accepted, 6 refused | 6 accepted, 6 refused |
| Capture, reopen and repeat | no added sheets or parts | same |
| First submission and first display in the conflicting capture case | unavailable | failed submission, one retry, passing display |
| Independent review | unavailable | unavailable |

The scripted conversations check annotations and refusals. Their synthetic review flags only exercise
scorecard validation. They supply no independent engineering verdict. A missing reading stays unknown.
Neither run yielded a matched per-case delta for bytes, tool calls, sheets read, correction time or peak
memory. Test process times include different build configurations and concurrent work.

## Candidate-only observations

The [H01 tests](../../kloxy/crates/kxcore/tests/it/listen/engineering_sheets.rs) use the desktop command
handler, registered comparison and generation preview, review and bus correction. Both the school
and retrofit starts run on native and linked private copies. The school preview affects 23 rooms and
preserves one exclusion. The feedback example excludes the command output. Undo, redo, reopening and a
repeat check the address and zero further changes. These operations were unavailable together at baseline.

[Drawing tests](../../kloxy/crates/kxcore/tests/it/ki/engineering.rs) separately cover real pin continuity,
a covered tag, protected neighbouring geometry, task recovery and stale or substituted choices.
The [large fixture](../../kloxy/crates/kxcore/tests/it/tempo/equipment.rs) compared paged results before
and after a cold reopen on 500 sheets and 81 plants. The orders and values matched.

## Decision

Keep the full pilot comparison open. The H01 run uses a bus address. The direct wire and label corrections
use separate drawings. A continuous replay still needs to trace the same pump through hydraulic and
electrical endpoints, the assigned channel, moved terminal and linked external conflict. No live trial,
field check, EWF fidelity claim or independent first-pass success follows from these results.
