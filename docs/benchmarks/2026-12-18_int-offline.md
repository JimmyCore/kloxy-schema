# Schematic intelligence offline evaluation

Run `cargo xtask check --crate kxagents,kxcore` in `kloxy`. The original AI benchmark and its
development drawings remain separate from the [contract fixtures](../../kloxy/crates/kxcore/tests/it/ki/held_out.json).
Only the integration test includes those fixtures. The offline run used no provider.
The synthetic v1 data is unreviewed. Its SHA-256 over UTF-8 with LF endings is
`3fc603524759be005a7d5d017dea0e326fac98cc09f54881c73ce5fca230a0d1`.

| Family | Independent contract | Valid passed | Fault blocked | Live pairs |
|---|---|---:|---:|---:|
| heat-recovery | Return endpoint on another sheet | 1/1 | 1/1 | 0 |
| smoke-retrofit | Preserve a manual position | 1/1 | 1/1 | 0 |
| glycol-loop | Channel after clarification | 1/1 | 1/1 | 0 |

These checks compare structured observations with the production expectation evaluator. The separate
drawing tests exercise GEN, proposal checks, saving and reopening. There are zero reviewed live
completions. Calls, retries, latency, input tokens, cached tokens, review edits and cost per verified
live completion remain unmeasured. No model improvement is established.

## Development replays

- `resumed_reads_keep_the_new_revision_and_the_local_record` submits twelve point reads to the
  outgoing request builder. Nine repeated successful payloads are replaced, retaining the latest
  full read, an error and a changed revision. The test requires over 50% fewer estimated input
  bytes including instructions and history. The estimate uses four bytes per token and excludes
  provider framing. Provider cache accounting remains separate in `Outcome.tokens_cached`.
- The table trace in `ki/engineering.rs` previously read a plant table, changed a name and reread
  the table. With `read_back` the same result takes two calls instead of three, with zero retries
  on the successful path. The returned verification fields are smaller than a full table.
  The test still makes the independent read as an oracle. The H01 test also checks permissions,
  stale state, undo and the reopened channel. No editor timing or provider latency is inferred.
- Comparable search runs on development sheet 104. It scores local pin-to-pin paths and reports
  missing paths separately. In two synthetic four-candidate rankings with changed tag, sheet and
  position, the matching return entered the top three in 2/2 cases against 0/2 with the previous
  extra-pin and free-pin ordering. Both variants exercise the same topology. Search stays within the open project. Imported examples and reviewed
  corrections are never added to the retrieval corpus.

## H01 table verification

The development trace in `ki/engineering.rs` reads a table, changes one name and reads the
whole table again. The paired [H01 replay](../../kloxy/crates/kxcore/tests/it/sps/project_points.rs)
uses the same pattern for an alarm bound to station 1, slot 0, channel E2. Both runs start with
fresh copies, read the data point table, change PU001 to PU002 and verify the resulting field.
The baseline reads the table again. The candidate requests `read_back` in the edit.

| Path | Verified | Calls | Retries | Cumulative tool input | Local tool latency |
|---|---:|---:|---:|---:|---:|
| Full table | 1/1 | 3 | 0 | 8,810 bytes | 74.386 ms |
| Inline | 1/1 | 2 | 0 | 4,498 bytes | 65.194 ms |

Both paths passed a single undo, redo, save and reopen. The channel target, text, device
and displayed data point row matched. Separate negative tests deny a writer without table
access, reject a stale edit and check schematic isolation.

Each following turn includes the accumulated UTF-8 JSON of tool names, inputs and results.
The replay excludes static instructions, provider framing and token caching. The local figures
sum the dispatch times of the successful calls within one functional run on 2026-12-19.
They exclude setup, assertions and saving. A single sample cannot establish a speedup.
Provider latency and billed input remain unknown. No timing threshold applies here.

To reproduce from `kloxy`, set `KLOXY_H01_TRACE` to a new absolute JSON file path in a
temporary folder and run `cargo xtask check --crate kxcore --filter h01_read_back`.
The optional output contains aggregate counts, bytes and microseconds only. The test never
overwrites an existing file. Clear the variable after the run.

## Live acceptance

Use `kxagents::scorecard::paired` with the complete task-to-family manifest and reviewed trials.
Use distinct task IDs for valid and seeded cases. The existing comparison requires matching model,
fixture, fault class and question allowance. Each task needs equal repetition counts of at least two.
The scorecard includes totals, review edits, per-family regressions and cost per verified completion.
A family with no verified result, any accepted seeded fault or a lower overall completion rate fails.
Leave live acceptance open until the references have been independently reviewed and trials authorised.
