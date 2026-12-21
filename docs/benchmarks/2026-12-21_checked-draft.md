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

## Integrated pilot

The [wired H01 replay](../../kloxy/crates/kxcore/tests/it/listen/feedback.rs) additionally ran at
`5e8e29aef5b244d632e03ffc7baaf9b918e65390`. It uses private samples, the desktop approval handler and registered agent
tools. The initial channel is E2 on the first input module. The controller binding, the synthetic
relay contacts on sheet 102 and the original principle path are separate obligations of one task.
They are checked together before acceptance and after reopening.

| Case | Successful tool calls | Request bytes | Result bytes | Sheet touches | After reopen |
|---|---:|---:|---:|---:|---|
| Linked retrofit | 16 | 488 | 16,858 | 17 | pass |
| Linked school | 16 | 489 | 16,867 | 17 | pass |
| Native retrofit | 16 | 489 | 16,866 | 17 | pass |
| Native school | 16 | 489 | 16,866 | 17 | pass |

Counts include the three placements used to prepare each sample. Bytes are UTF-8 JSON arguments
and returned values without transport framing. Sheet touches count distinct sheet IDs in graph
and batch reads per successful tool call, summed over calls. Each run also has one deliberately
refused generation preview after moving E2 to E3. Desktop actions are outside those counts.
The valid pair uses the first named K3 pin and the same pin name on K4. The faulty
pair substitutes K2 for K4. The associated point is H01.PU001.R01 on station 1, slot 0.
Baseline equivalents for the combined workflow are unavailable.

- The original principle connection is captured before the proposed edits. Substituting a missing
  peer blocks forced acceptance. A changed controller channel requires fresh approval.
- Discard preserves an unrelated user note. A task file round trip retains the approved connection.
  The wrong return fails on first submission and first display in all four cases. No correction or
  retry precedes display. One repair restores the approved endpoint. The next call after reopen
  changes nothing. The moved terminal and manual note survive.
- Both linked runs introduce an independent external sheet edit after the local save. Saving
  with the conflict unresolved leaves the external files byte-for-byte unchanged.

## Decision

The supported synthetic cases passed. The four initial misses are retained. None of the seeded
faults counted as verified. The comparison concerns the saved drawing and the binding record.
It does not establish end-to-end field continuity, suitability for installation or retention of
native approval records in EWF. Alarm timing and independent review remain unverified.
No provider or release hardware trial was run.
