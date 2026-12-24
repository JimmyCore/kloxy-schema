# SDK implementation checks · 2026-12-24

Code revision `7ce9e792` on `1d94ff39`. Later changes extend tests and the external
process sampler. Local test distributions and synthetic fixtures only. The five rows
stay active until the remaining checks and joint review.

| Build | Independently recorded package ID |
|---|---|
| [0.1.0](2026-12-24_schema-recovery.md) | `28cde5a2bb985e0d023b39dcf4e6397ae2f817215e703b49f9a59f6a484ca70f` |
| 0.1.1 | `b96fa9acc08221ea98a6c8152270de861b8296120c20d0e0f2e4b2f10585f7d1` |

## Reproduction and limits

- SCHEMA-42. The [CLI contract](../reference/engineering-sdk.md) selects one private
  page by revision and image hash. The installed example returned 22 rows, 26 regions
  and zero print warnings. The visual and CLI tests cover clipping, rotation, missing
  font, masked neighbours, stale images and a pin rename with identical ink. A second pin
  test renames one native pin on a copy of sheet 102 and compares every register row. No drawing was issued.
- SCHEMA-52 and SCHEMA-45. Follow the [installed workflow](../guides/testing.md#installed-scripted-replay).
  The isolated upgrade passed ten installation steps and 103 SDK steps. Studio reopened
  four pages. The replay also checked migration preview, interrupted activation, rollback,
  reinstallation and preservation of the prior job. Negative tests rejected incomplete
  and reordered evidence. A clean Windows standard account is still required. The
  isolated profile cannot establish the state of the underlying account.
- SCHEMA-51. Run `cargo test -p kxcli --test it -- script_free_handover_matches`.
  Both H01 presets passed for the manual command, built-in planning tool and SDK job.
  The handoff drops the authoring directory and reopens KXP/KXS. It checks a terminal
  move and a wire, undo and redo, save, reopen, pins, roles, connectivity, four lists,
  SVG and PDF. SCHEMA-35 and SCHEMA-50 remain on hold. The planning tool test cannot
  establish conversation parity. Repeat the [visible Windows checks](2026-12-24_schema-recovery.md)
  for this build on a dedicated desktop.
- SCHEMA-28 consumed the two local reports in the release comparison. All 120 development
  cases passed with zero partial, failed or unrun cases. Neither replay earns independent
  review credit. The release is open.

## SCHEMA-53 · desktop replay

Windows, Core Ultra 7 255U, 12 cores, 14 logical processors, 32 GiB, integrated Intel
graphics and balanced power. This is a development proxy with concurrent work. Run
`tools/desktop-profile.ps1` with both fixtures and one run for each size. Each row
covers 100 text edits, 100 undo steps, cancellation and ten cycles. The agent column
indicates ten additional offline reads. Times use nearest ranks 50 and 95 in milliseconds.

| Sheets | Format | Agent | Edit p50 | Edit p95 | Open |
|---:|---|---|---:|---:|---:|
| 53 | KXS | off | 3.34 | 4.54 | 443 |
| 53 | KXS | on | 3.23 | 4.45 | 359 |
| 53 | EWF | off | 2.95 | 4.16 | 2643 |
| 53 | EWF | on | 3.11 | 4.13 | 2794 |
| 500 | KXS | off | 21.82 | 25.44 | 1283 |
| 500 | KXS | on | 22.59 | 29.47 | 871 |
| 500 | EWF | off | 20.02 | 23.14 | 13915 |
| 500 | EWF | on | 22.76 | 29.03 | 14090 |

The earlier 500-sheet KXS run on `790729fed7fd52c2` took 1165 ms at rank 50 without
agent reads. The samples describe this local workload only. Linked conversion remains
visible in cold startup. All eight runs sampled eight processes. Peak private memory
on 500 sheets was below 516 MiB for KXS and 708 MiB for EWF. A separate 15.12 s idle
sample on 53 sheets used 0.266 CPU seconds (0.125% of machine capacity). Exclude earlier
process counts from comparisons because Windows can reuse parent process IDs.
`tools/desktop-processes.test.ps1` covers this case.

Run `cargo test -p kxcore --test it -- --ignored tief_office_book_reuses_unchanged_models`.
Both 500-page copies matched on restart, retained 16 drawings and reused warmed models.
The model cache limit is 512. The neighbour, title and worker tests cover local edits,
undo and redo. Keep [final command budgets](../guides/testing.md#performance-budget)
and the independent office hardware run separate.
