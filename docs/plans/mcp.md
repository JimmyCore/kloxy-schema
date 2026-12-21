---
id: MCP
title: Use a planner's own assistant for scoped schematic work over local MCP
status: idea
---

## Goal

A planner signs in to a supported client with their own subscription, connects to a selected Kloxy
workspace and asks why pump PU001 lacks run feedback. The client can obtain a compact explanation,
compare solutions and request a checked draft. The planner sees exactly what leaves Kloxy and decides
what to apply. This works with no provider configured in Kloxy.

## Scope

**On hold.** Resume implementation and client trials only after an explicit decision to restart MCP.

Implement the [local MCP decision](../decisions/2026-12-21-local-mcp-for-schematics.md) and
[tool and security contract](../reference/mcp-contract.md). Deliver a runnable stdio server
with [registration examples and a first tool call](../reference/mcp-contract.md#connect-a-standard-mcp-client).
Start on Windows with interactive
Codex CLI and Claude Code as the first two compatibility targets. Test each independently.
Permit only [documented and authorised uses](../reference/mcp-contract.md#permitted-use).
The external client is independently installed and operated by its user. Direct subscription
inference inside the Kloxy chat is excluded. Use [PLAN](preplanning.md) and
[DRAFT](checked-draft.md) for engineering behaviour. MCP owns integration and boundary tests.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| MCP-1 | Define the external contract and threat tests | Freeze the v1 [tool catalogue](../reference/mcp-contract.md#tool-catalogue), effects, input and output schemas, policy matrix, failure codes and fixtures. Classify every exposed field. A new internal tool, argument or result field cannot become public implicitly. Add a test that fails on unreviewed schema expansion. | idea (code) |
| MCP-2 | Build the local stdio server | After MCP-1 add the standalone `kloxy-mcp.exe`, register its layer and pin reviewed SDK features. Verify `tools/list` and `tools/call` with an independent MCP client and no LLM. Exercise supported MCP lifecycles, list and call, structured results, protocol errors, cancellation, EOF and restart through a real child process with a fake desktop. Test oversized, nested and malformed input before dispatch. No TCP listener, project reader or model client. | idea (code) |
| MCP-3 | Authenticate the connection to the desktop | After MCP-1 implement the [private desktop channel](../reference/mcp-contract.md#private-desktop-channel) and connect MCP-2. Test local logon isolation, false peers, concurrent windows, a second connection, a replayed pairing, revoked access, app restart and version mismatch. No project metadata before approval. | idea (code) |
| MCP-4 | Add local consent and enforce scope | After MCP-3 add the desktop access panel, explicit project and object selection, data preview, read and proposal permissions, expiry, pause and disconnect. Intersect policy with existing [rights](../../kloxy/crates/kxcore/src/ai/rights.rs) on every request. Test scope changes during a queued call, a switch of project and a revoked team role. Never follow the foreground window. | idea (code) |
| MCP-5 | Limit disclosure and record access | After MCP-1 implement allowed output fields, source labels, per-grant handles, redacted errors, safe pagination and local audit retention. Join MCP-4 before real reads. Test forbidden values in nested rows, neighbouring sheets, tool errors, logs, cursors, diagnostics and oversized replies. A malicious document cannot grant rights. | idea (code) |
| MCP-6 | Explain the selected equipment and open decisions | After MCP-4 and MCP-5 expose context and trace using PLAN and PLANT. Trace H01 from either view to the signal and distinguish command from feedback. Show one grouped question for the unresolved signal, keep unknowns open and explain ambiguous matches. Verify an empty project, a standalone drawing, two same-code plants, renamed points and a changed page during pagination. | idea (code) |
| MCP-7 | Compare assemblies and preview a planning change | After MCP-6 and DRAFT-3 expose alternatives and impact. Compare wired and bus choices with actual constraints. Reject the incompatible copy. Report 23 affected classrooms and the protected exception. The pure read path leaves project bytes, revisions, history and proposal state unchanged. Never grant draw access for a mixed internal tool. | idea (code) |
| MCP-8 | Isolate proposed changes from live documents | After MCP-1 build the [isolated proposal path](../reference/mcp-contract.md#proposal-lifecycle) with the existing operations and a private snapshot. Instrument every write sink. Exercise a KXP change that would normally persist immediately, an unsaved drawing, linked EWF, scripts and save triggers. Prove no original file, live state or external effect changes before acceptance, including on failure, cancellation or a crash. | idea (code) |
| MCP-9 | Accept incomplete facts for planner review | After MCP-6, MCP-8 and DRAFT-2 enable planning proposals. Keep citations, contradictory readings and unknowns across the preview. A planner in Kloxy can accept selected inputs, defer or reject. Link the approved requirements to the task. A follow-up answer from chat cannot self-confirm or replace a protected requirement. | idea (code) |
| MCP-10 | Generate a checked draft from approved choices | After MCP-7, MCP-9 and DRAFT-4 and DRAFT-5 expose generation and verification. Use the approved scope and source revision even when the client omits a requirement. Explain affected and skipped work, actual pin paths, medium, channel, layout and missing checks. Compare with the built-in result on identical inputs. | idea (code) |
| MCP-11 | Repair only supported findings | After MCP-10 and DRAFT-6 and DRAFT-7 use a host-issued finding ID for the approved bus, unique feedback endpoint or label repair. Recheck neighbours, original requirements and rendered output. Stop on ambiguity, protected edits, repeated failures and exhausted budgets. Reject arbitrary object replacements and raw coordinates. | idea (code) |
| MCP-12 | Apply an approved revision once from the desktop | Build the shared review step after MCP-8 for MCP-9 inputs, then integrate MCP-10 drafts. Show the local diff, sources, unresolved checks and destination. Recheck rights, dependencies and gate on the single writer. Verify idempotency, concurrent user edits, a lost response, a declined draft, one local undo and redo, save and reopen, recovery after partial failure and EWF loss reporting. No MCP call can accept, force, save or export. | idea (code) |
| MCP-13 | Package and configure the supported clients | After MCP-2 through MCP-6 build the signed distribution path, client-specific setup previews, external account checklist and a provider-free [connection test](../reference/mcp-contract.md#example-requests). Verify a real scoped read and denial after disconnect. Handle paths with spaces, disallowed clients, wrong account, quota, upgrade, rollback and removal without touching unrelated settings. Verify that connecting never selects a Kloxy provider. | idea (code) |
| MCP-14 | Bound resource use and cancellation | After MCP-2 and MCP-6 enforce the [limits](../reference/mcp-contract.md#limits-and-measurement). Add cold and warm read, interrupted generation, ten reconnects and concurrent edit replays to EFF. Assert bounded queues, complete cleanup, stale-result suppression and cold parity. Include the bridge process in resource totals. | idea (code) |
| MCP-15 | Automate security and engineering regression cases | Extend the actual subprocess and desktop tests from MCP-2 onward. Complete after MCP-11 through MCP-14 and DRAFT-8. Run the [acceptance matrix](../reference/mcp-contract.md#acceptance-matrix) through the packaged entry points with synthetic data and no provider. Fail on hidden fallback, over-disclosure, direct mutation or any seeded fault passing as verified. | idea (code) |
| MCP-V | Run the offline release comparison | After the corresponding MCP-15 cases compare the candidate with the same DRAFT-V inputs, release builds and both storage modes. Record protocol and client versions, failures, requests, bytes, cancellation and regressions. Reuse EFF and PERF for office hardware. Keep unavailable evidence explicit. | idea (check) |
| MCP-P | Establish permitted use for each client | Before any real account trial, publishing setup instructions or enabling a client profile, verify current official MCP support, account and plan entitlement, business use, distribution terms, organisation policy and permission to disclose the selected data. Record the evidence and allowed scope under [permitted use](../reference/mcp-contract.md#permitted-use). Missing or changed permission keeps the affected route disabled. Repeat before release. | idea (review) |
| MCP-R | Review the security and installation boundary | Independently review the threat cases, signed package, pairing, disclosure, logs, deletion, upgrade and revocation on a clean restricted Windows account. Repeat for each supported client and capability before enabling it for pilots. Document residual risks and the organisation's approved data classes. | idea (review) |
| MCP-L | Verify subscription operation and useful results | After MCP-P and the relevant MCP-V and MCP-R checks, have the user explicitly initiate an interactive trial in each permitted client with an eligible account, synthetic H01 and no Kloxy provider. Verify billing mode at the client, no automatic API fallback by Kloxy, first draft, repairs and limit handling. Keep automated provider benchmarks separate. Use PLANT-L and INT-6 only under independently authorised evaluation terms. Record unknown spend as unknown. | idea (live) |

## Handoff for parallel work

| Workstream | Start together on MCP-1 | Ownership after the contract |
|---|---|---|
| Protocol and packaging | Pin client fixtures, transport and compatibility tests. | MCP-2, MCP-3 with the desktop owner, MCP-13 and the subprocess harness for MCP-15. |
| Desktop and security | Specify grants, forbidden effects and write-sink probes. | MCP-4, MCP-8 and MCP-12. Own the host writer, revocation and recovery tests. |
| Engineering and evidence | Pin H01 identities, output fields and fault cases. | MCP-5 through MCP-7, MCP-9 through MCP-11. Coordinate MCP-14 and MCP-15 across all three workstreams. |

Use fixtures while waiting on DRAFT. Keep DRAFT's registry, review and repair changes with its owners.
Add external adapters after their corresponding operations land. One owner updates this plan and
regenerates the [index](../STATUS.md#implementation).

## Delivery order

1. **Private prototype.** MCP-1 through MCP-5 with synthetic fixtures. Disabled by default.
2. **Read-only pilot.** MCP-6, MCP-7, MCP-13 and read-side MCP-14/15. Require MCP-P and the read subset of MCP-V, MCP-R and MCP-L.
   Independent of the proposal path. Hide unfinished actions. Test the subscription connection on
   authorised synthetic data before reporting compatibility.
3. **Reviewed proposals.** MCP-8 through MCP-12, completed MCP-14/15 and the full MCP-P, MCP-V, MCP-R and
   MCP-L evidence for the supported combinations. Roll back to reads or disconnect if a check fails.
   Keep manual engineering sign-off separate from tool conformance.
