---
id: SCHEMA
prefixes: DRAFT AI EFF DELIVERY GEN INT NORM PERF PLAN PLANT MCP STUDIO
title: Kloxy Schema work packages
status: active
---

# Kloxy Schema work packages

**Next step** · [Recover a project](../guides/schema-delivery.md#step-1) and start the
[H01 test](../guides/schema-delivery.md#first-project). One engineer can take both columns
through review, tests and merge. The headings Agent 1 and Agent 2 identify workstreams
A and B. Independent reviewers retain release authority.

[Goal](#what-counts-as-complete) · [Counts](../STATUS.md) · [Steps](#next-iteration) · [A](#agent-1) · [B](#agent-2) · [Evidence](#acceptance-packages) ·
[Release criteria](#release-table) · [Offline report](../benchmarks/2026-12-22_schema.md)

## What counts as complete

**Deliver an editable, checked Schema project from a German brief or an existing installation.**
A planner can start by hand, ask the built-in agent or use the installed TypeScript SDK. A desktop
agent works through visible controls. Each path uses the [same model](../reference/architecture.md#native-project-ownership)
and leaves the planner in control of issue. A later engineer can change the plant without the
script, chat, model account or original workstation.

Use the [Swiss jobs](../reference/schema-norms.md#five-original-briefs) for heating, ventilation,
cooling, rooms and a combined plant in Standard and Compact. Cover new work and retrofit.
Keep the principle and electrical sheets distinct. Follow one equipment ID from its requirement
through the control sequence, product and named ports to cabinet, PLC hardware, I/O, wiring,
lists and test record. Change a device, keep manual edits and issue a traceable revision.

**100% means all of the following for one frozen release scope.**

1. Every implementation row is done. The six steps deliver working software including
   installation, recovery and the tools to measure it. A working sample closes only its own case.
2. All [27 areas](#release-table) pass on the same candidate. Run the 120 development cases,
   ten Swiss drawing sets and independent tests separately. Verify every required product,
   rule, output and office budget. Each critical fault must block the affected approval.
3. The [blind trials](#measures) meet the first-pass and time targets. Independent reviewers
   accept the drawings, workshop package, exchange and corrected revision. Complete the
   [evidence](#acceptance-packages) and record the [final decision](#release-decision) last.

This covers the declared jobs, variants and rule editions. Publish gaps outside that set.
[Studio](#after-schema) adds executable controls, simulation and web HMI later. Site commissioning,
a complete manufacturer range and universal standards compliance require their own evidence.

## Current capabilities

The [Windows CLI](../reference/engineering-sdk.md#available-workflows) can run TypeScript
jobs, query a KXP, stage planning edits and recover a retained revision. A native handover
can be edited after the script directory is removed. Default copies exclude earlier revisions.
The ten training drawings use bundled inputs. An authored H01 job still writes five planning objects and an empty starter
sheet. Its next output is an editable principle and electrical pair.

## Next iteration

Follow the rows below in order. Numbers are SCHEMA IDs. A and B identify workstreams.
One owner can finish both. The [task rows](#stages) link to the exact implementation checks.
Start the [H01 regression](../guides/schema-delivery.md#first-project) and reference work on day one.
Keep public examples, hidden answers and customer data separate.

### Implementation packages

| Step | Packages in working order | Demonstration before moving on |
|---|---|---|
| [1 · Project integrity](../guides/schema-delivery.md#step-1) | A 23, 44 → B 37, 46 | Interrupt an approved save, recover the whole revision and exchange a linked drawing without losing the original. |
| [2 · Requirements and parts](../guides/schema-delivery.md#step-2) | A 38, 24 + B 47, 30, 48, 31 | Import a room list and data sheet, resolve a cited choice, leave another open and bind the right pins to a compatible graphic. |
| [3 · Company standard](../guides/schema-delivery.md#step-3) | B 32, 21, 49 → A 26, 18 | Customise a pinned profile. Produce, render and reconcile the two views and all lists for the ten reference sets. |
| [4 · Assisted design](../guides/schema-delivery.md#step-4) | B 40 + A 25 → B 33, 39 → A 41, 50 | Generate from new inputs through script and conversation. Detect false feedback, repair supported faults and ask about missing facts. |
| [5 · Editing and parity](../guides/schema-delivery.md#step-5) | B 34, 35 → A 27, 51, 20 | Edit a handed-over drawing by keyboard and pointer. Compare all authoring paths and run the development matrix. |
| [6 · Installed product](../guides/schema-delivery.md#step-6) | B 42, 43, 52 → A 45, 53, 54, 28 | Upgrade on a clean test machine, regenerate a retrofit, measure resource use and show which evidence is missing. |
| [7 · Acceptance](#acceptance-packages) | Prepare 7B early, run 7A, sign SCHEMA-R last | Reproduce the results on the frozen candidate and approve only at 27/27 with all required evidence. |

Start the comparison runner (20), test packaging (52), profiling (53) and attempt recording (54)
during development. Finish them in the indicated step. Use private copies and public data until
reviewed inputs arrive. Keep dependent checks open and continue independent work.
For product search, reconcile `engineering-jobs` with `main` and check conflicting order codes in both input orders.

**For each change** keep a failing case and a valid counterpart. Implement once in the
[owning module](../reference/architecture.md#ownership-and-boundaries), exercise the supported
callers, check denial and recovery, then compare after a cold reopen. Record the build, case and
result with the owning row's change. When a later test finds a gap, reopen the owning row or
add an explicit implementation task with a regression and release mapping. Retest affected areas.

### Coding agent workflow

Keep unknown power and valve control open. Use reviewed choices for the drawing run.
Verify that changing a script input changes the result. Trace `H01.PU001.R01` to E0,
reject a command echo and preserve a moved terminal. Repeat without duplicates, then
[hand over the native project](../reference/engineering-sdk.md#script-independent-handover).
See [the complete test](../guides/schema-delivery.md#first-project).

### Acceptance packages

- **7B** · Start [engineering inputs](#engineering-inputs) and [independent baselines](#manual-acceptance)
  with step 1. Review DELIVERY-0, AI-10 and INT-6b first. Freeze the product set, both
  profiles and hidden answers before scoring. Coordinate remaining planner and workshop reviews.
- **7A** · Prepare the [office baseline](#release-measurements) early. Run [automated checks](#automated-verification),
  [authorised model trials](#live-model-evaluation) and final measurements on the candidate.
  Keep independent review and live trials separate from offline replay.
- **Order** · Freeze inputs, expected outcomes, supported clients, product list and budgets.
  Run SCHEMA-SDK, SCHEMA-CHECK and SCHEMA-CLI before SCHEMA-V. Reconcile the other offline
  results, planner and trade reviews, authorised trials and office measurements by candidate.
  Fix any miss in its owning step. Keep the failed attempt and recheck the affected scope.
  Require every evidence row except SCHEMA-R before the final decision.

## Release table

This table maps the scope in the repository to the next acceptance check. Each row requires
its implementation and evidence from the same candidate. See the [release calculation](#release-calculation)
for scoring. The target is **27 of 27**. A partial implementation earns no release credit.

| Area | Current scope | Implementation · SCHEMA IDs | Required result and evidence |
|---|---|---|---|
| Architecture | Shared engineering core and format adapters | 1, 19, 22, 23, 37, 38, 43, 44, 46 | Layer and adapter tests pass, one writer, no format or view dependency in engineering logic. SCHEMA-V, SCHEMA-CLI-R. |
| Native KXP and KXS | Standalone KXS, KXP copies, scripted rename and detach | 14, 19, 23, 35, 37, 43, 51, 52 | Open, change, interrupt, recover, undo and reopen without identity drift. PLANT-V, SCHEMA-V, SCHEMA-CLI. |
| EWF and other adapters | MacSchema adapter and linked-file checks | 19, 23, 35, 46 | Standalone and linked round trips, unchanged bytes, losses explained, test adapter parity and MacSchema reopen. GEN-12, DELIVERY-3. |
| CAD editing | Native tools, routing and layout checks | 12, 13, 35, 43, 51 | Both sheet kinds editable at print scale, routing and manual positions survive changes. DELIVERY-4, PERF-6, SCHEMA-UI. |
| Symbols and libraries | Symbol classes, variants and personal folders | 31, 35, 48 | Same motor across graphics, personal tree, authoring and port checks survive reopen. SCHEMA-CHECK, DELIVERY-2. |
| Catalogue software | Variant records, ranked search and partial bindings | 29–32, 48 | Import, technical search, version pin, replacement and rollback. SCHEMA-CHECK. |
| Verified products | Reviewed pack and coverage counts pending | 29–32 | Every required variant on the frozen list has reviewed evidence and bindings. Publish actual verified / required counts by manufacturer. GEN-13, SCHEMA-DATA, GEN-14, SCHEMA-AGENT. |
| PLC hardware and I/O | Station capacity, channel assignments and tracing | 8, 10, 11, 31, 33, 39 | Reconcile slot, channel, reserve, address, conductor and signal. GEN-7, GEN-10, DELIVERY-6. |
| Project and plant model | Partial briefs, equipment and room exceptions | 2–5, 17, 33, 37, 39, 47 | Preserve partial facts, revisions, room exceptions and regulation clauses. PLAN-D, PLAN-V, PLAN-R, GEN-11. |
| Principle and hydraulics | Process paths and sample principle sheets | 6, 21, 25, 33, 39 | Validate flows, ports, bypass and sensor positions independently across sheets. PLANT-D, PLANT-V, DELIVERY-4, SCHEMA-CHECK. |
| Electrical generation | Built-in generation and training drawings | 7, 9–12, 21, 25, 31, 33, 39 | Correct named terminals, switching and continuations, including combinations without an exact typical. GEN-7, GEN-10, GEN-14, SCHEMA-CHECK. |
| Agent context and planning | H01 and native project queries, staged impact | 16, 24, 30, 40, 47, 50 | Retrieve just the authorised evidence, explain decisions, abstain on missing facts. PLAN-V, INT-6, GEN-11. |
| Checks and repairs | Connectivity, readability and selected repairs | 11, 13, 15, 25, 41, 50 | All required defects detected for the right reason. Valid cases pass, unsupported repairs stop. PLANT-V, SCHEMA-V, SCHEMA-CHECK. |
| Swiss starter drawings | Five training cases in two profiles | 21, 32, 33, 39, 49 | Five paired editable sets × two sheet profiles, protected change and repeat. GEN-13, DELIVERY-0, DELIVERY-4, DELIVERY-7, SCHEMA-CHECK. |
| Standards and rule coverage | Public CH baseline with clause review pending | 18, 25, 33, 49 | Each in-scope claim traced to applicable evidence and tests. NORM-1, NORM-1a, NORM-9, DELIVERY-2. |
| Workshop and handover | Output generation and partial comparisons | 18–20, 42, 43, 46 | Every issued sheet and list reconciled, corrected and independently reopened. DELIVERY-3, DELIVERY-6, SCHEMA-V. |
| End-to-end workflow | Offline examples and a separate H01 planning job | 14, 17, 18, 35, 37, 39, 41–43, 47, 50, 51 | Partial brief to reviewed issue and retrofit with no lost or repeated decisions. PLAN-R, PLANT-R, SCHEMA-CLI-R, SCHEMA-V. |
| Office performance | [Drawing replay](../benchmarks/2026-12-19_tempo-office.md) on a proxy machine | 20, 24, 26–28, 35, 38, 40, 43, 53 | Bounded reads, render and edits within frozen budgets on office hardware. EFF-4, PERF-1 through PERF-6, SCHEMA-CLI-P. |
| Real model reliability | [Offline checks](../benchmarks/2026-12-18_int-offline.md) available, live trials pending | 20, 24, 28, 30, 39–41, 45, 47, 50, 54 | Meet the [paired targets](#measures) with independent tasks and recorded misses. AI-10, AI-10a, GEN-11, INT-6b, INT-6, PLANT-L, SCHEMA-L, SCHEMA-AGENT, SCHEMA-CLI-L. |
| Internal SDK | Operation inventory and typed declarations | 22, 23, 36, 39–42 | Every supported action has a typed contract, lifecycle, example and denial case. SCHEMA-SDK. |
| Structured tool calls | Shared host transactions for selected calls | 22–24, 39, 40, 50 | Schema, error, scope, dry run and single commit parity. SCHEMA-SDK. |
| TypeScript automation | Isolated Windows entries and multi-file H01 jobs | 22, 23, 36–39, 41, 43, 44, 51 | Same rights, rollback, bounded runtime and generated types. SCHEMA-SDK, SCHEMA-CLI. |
| Model portability | Provider capability checks pending across models | 24, 26, 50, 54 | Each advertised provider passes its declared capability profile. SCHEMA-SDK, SCHEMA-L, SCHEMA-AGENT. |
| Visual and multimodal checks | Layout checks available, revisioned images pending | 26, 41, 42, 50 | Versioned render evidence catches seeded visual faults, with a tested fallback. SCHEMA-CHECK, SCHEMA-UI, SCHEMA-AGENT. |
| Desktop automation tests | Packaged Windows workflow pending | 27, 34, 35, 51, 52 | Shipping application passes the external interaction suite. SCHEMA-CHECK, SCHEMA-UI, SCHEMA-CLI. |
| Common desktop access for agents | Selected accessible controls and inspector commands | 27, 34, 35, 51 | A second client completes the same scoped Kloxy tasks via the visible UI. SCHEMA-UI, SCHEMA-AGENT. |
| Coding agent SDK and local CLI | Manifest, preview, planning draft and native handover | 22–26, 36–47, 51–54 | A coding agent independently produces, tests and revises an editable project through the installed SDK. SCHEMA-CLI, SCHEMA-CLI-R, SCHEMA-CLI-L, SCHEMA-CLI-P, SCHEMA-D. |

External coding agents use the [local SDK](../reference/engineering-sdk.md) for reproducible jobs.
Desktop agents use the visible Windows application and its accessibility tree. Both paths
keep the Rust SDK internal. Report both separately from built-in tools. Neither requires
a remote service, hidden approval command or general-purpose access to the desktop.
Treat a desktop agent as having the rights of the signed-in user. An accessible confirmation
button alone cannot prove human approval. Use disposable copies and stop before approval. Keep
the reviewed issue in a separate planner session outside the driver's control. A general third-party
programming API remains outside this claim.

## Stages

Open a linked task for its full test. Each ID has one status. Keep passing rows intact
when another package depends on them. Record the test and scope in the merge commit.

### Agent 1

**A · SDK, isolation, checks and delivery**

| Id | Work | Done when | Status |
|---|---|---|---|
| SCHEMA-23 | [1A · Enforce one transaction across SDK, tools and scripts](../guides/schema-delivery.md#schema-23) | One approved batch survives undo, redo and reopen across callers. | active (code) |
| SCHEMA-44 | [1A · Isolate external scripts and their effects](../guides/schema-delivery.md#schema-44) | Denied, interrupted or oversized scripts leave no live writes. | active (code) |
| SCHEMA-38 | [2A · Ship a local command line for project jobs](../guides/schema-delivery.md#schema-38) | Run, interrupt and resume a job on an offline installation. | active (code) |
| SCHEMA-24 | [2A · Bound agent context and verify provider compatibility](../guides/schema-delivery.md#schema-24) | Scoped and cached results agree. Invalid calls make no edits. | active (code) |
| SCHEMA-26 | [3A · Give agents revisioned visual evidence](../guides/schema-delivery.md#schema-26) | Crops match the revision and exclude private neighbours. | active (code) |
| SCHEMA-18 | [3A · Generate and reconcile every workshop output](../guides/schema-delivery.md#schema-18) | Generate the issue from one revision and reconcile each page, list and correction. | active (code) |
| SCHEMA-25 | [4A · Check the company standard and control evidence independently](../guides/schema-delivery.md#schema-25) | Identify the exact rule, source and failing endpoint. | active (code) |
| SCHEMA-41 | [4A · Provide engineering assertions and a repair loop](../guides/schema-delivery.md#schema-41) | Stop on ambiguity. Verify permitted repairs after reopen. | active (code) |
| SCHEMA-50 | [4A · Run a whole project request in the built-in agent](../guides/schema-delivery.md#schema-50) | From German instructions, propose both views, explain gaps and resume safely after review. | open (code) |
| SCHEMA-27 | [5A · Exercise the real Windows application from outside](../guides/schema-delivery.md#schema-27) | Exercise the installed Windows app using visible controls. | open (code) |
| SCHEMA-51 | [5A · Compare native results across authoring paths](../guides/schema-delivery.md#schema-51) | Edit a script-free copy from each path in the same editor and compare reopened results. | open (code) |
| SCHEMA-20 | [5A · Automate the complete release comparison](../guides/schema-delivery.md#schema-20) | Run all 120 development cases and ten CH sets separately. Reject skipped or stale results. | active (code) |
| SCHEMA-45 | [6A · Automate the installed coding agent workflow](../guides/schema-delivery.md#schema-45) | Verify installation, scripted creation, retrofit and upgrade. | active (code) |
| SCHEMA-53 | [6A · Keep large projects responsive on office hardware](../guides/schema-delivery.md#schema-53) | Bound work, release resources and fix measured hot spots across the editor and runner. | open (code) |
| SCHEMA-54 | [6A · Capture and compare independent agent attempts](../guides/schema-delivery.md#schema-54) | Score the first proposal, later fixes, elapsed time and failures separately for each path. | open (code) |
| SCHEMA-28 | [6A · Calculate release coverage and prevent false passes](../guides/schema-delivery.md#schema-28) | Ingest real observations, explain all 27 scores and withhold final release until sign-off. | active (code) |

<details>
<summary>Completed work in A</summary>

| Id | Work | Done when | Status |
|---|---|---|---|
| DRAFT-8 | Join the drawing and persistence cases in one H01 replay | H01 edit, save, reopen and repeat. | done |
| SCHEMA-1 | Define executable coverage for complete plants | Versioned cases and independent fault controls. | done |
| SCHEMA-6 | Verify water and air paths through complete branches | Path and direction checks across sheets. | done |
| SCHEMA-11 | Check physical continuity independently of the generator | Physical endpoints checked separately. | done |
| SCHEMA-12 | Lay out and route complete drawing sets | Deterministic placement and routing. | done |
| SCHEMA-13 | Verify readability in the editor and on issued pages | Display and print geometry checks. | done |
| SCHEMA-15 | Repair related findings without weakening the brief | Scoped repairs respect protected work. | done |
| SCHEMA-19 | Recover interrupted changes and exchange existing projects | Recovery and adapter round trips. | done |
| SCHEMA-22 | Publish the internal SDK operation catalogue | Registry and compatibility checks. | done |
| SCHEMA-36 | Generate the typed engineering SDK | Versioned TypeScript contracts. | done |

</details>

### Agent 2

**B · Projects, catalogue, drawings and editor**

| Id | Work | Done when | Status |
|---|---|---|---|
| SCHEMA-37 | [1B · Manage complete project jobs without a window](../guides/schema-delivery.md#schema-37) | Attach, detach, move and recover native copies without losing IDs. | active (code) |
| SCHEMA-46 | [1B · Exchange standalone and linked projects](../guides/schema-delivery.md#schema-46) | Show losses before export and reconcile external edits without changing the source. | open (code) |
| SCHEMA-47 | [2B · Turn briefs and source documents into project decisions](../guides/schema-delivery.md#schema-47) | Confirm cited facts once and reopen the same room exceptions, unknowns and conflicts. | open (code) |
| SCHEMA-30 | [2B · Search the reviewed catalogue in engineering language](../guides/schema-delivery.md#schema-30) | Both clients return the exact variant or explain ambiguity. | active (code) |
| SCHEMA-48 | [2B · Author company and personal symbol libraries](../guides/schema-delivery.md#schema-48) | Switch motor graphics without rewiring or changing equipment identity. | open (code) |
| SCHEMA-31 | [2B · Bind products to compatible graphics and typicals](../guides/schema-delivery.md#schema-31) | Verify graphics, signal ranges and named pins after reopen. | active (code) |
| SCHEMA-32 | [3B · Deliver the reviewed product pack and manage updates](../guides/schema-delivery.md#schema-32) | Pin, update and roll back a reviewed pack offline. | open (code) |
| SCHEMA-21 | [3B · Ship editable Swiss starter templates](../guides/schema-delivery.md#schema-21) | Reopen all five drawing pairs in both Swiss profiles. | active (code) |
| SCHEMA-49 | [3B · Edit and version company rules and templates](../guides/schema-delivery.md#schema-49) | Preview an override, migrate one project and restore the previous profile. | open (code) |
| SCHEMA-40 | [4B · Expose the engineering context to scripts and CLI](../guides/schema-delivery.md#schema-40) | Explain choices, changes and missing links in the allowed scope. | active (code) |
| SCHEMA-33 | [4B · Ship regulation and control examples with both drawing sets](../guides/schema-delivery.md#schema-33) | Trace control clauses to actual devices, signals and tests. | open (code) |
| SCHEMA-39 | [4B · Expose high-level plant and drawing operations](../guides/schema-delivery.md#schema-39) | Generate editable linked sheets from authored input in all five families. | active (code) |
| SCHEMA-34 | [5B · Expose the planner workflow to desktop agents](../guides/schema-delivery.md#schema-34) | Expose scoped selection, comparison and allowed actions. | active (code) |
| SCHEMA-35 | [5B · Close the manual editing and retrofit workflow](../guides/schema-delivery.md#schema-35) | Recover manual edits and resolve conflicts across formats. | open (code) |
| SCHEMA-42 | [6B · Deliver reviewable visual and engineering artifacts](../guides/schema-delivery.md#schema-42) | Link every reviewed change to the saved object and image. | open (code) |
| SCHEMA-43 | [6B · Regenerate a project across module boundaries](../guides/schema-delivery.md#schema-43) | Regenerate without overwriting hand edits or unrelated modules. | active (code) |
| SCHEMA-52 | [6B · Deliver the Windows installation and upgrade path](../guides/schema-delivery.md#schema-52) | Install and update offline, recover from interruption and preserve user projects. | open (code) |

<details>
<summary>Completed work in B</summary>

| Id | Work | Done when | Status |
|---|---|---|---|
| SCHEMA-2 | Describe reusable equipment and its interfaces | Versioned equipment roles, ports and variants. | done |
| SCHEMA-3 | Carry partial briefs through to every pilot equipment type | Unknowns and contradictions preserved. | done |
| SCHEMA-4 | Derive plant alternatives from room requirements | 24 rooms, 23 cooled, one exception. | done |
| SCHEMA-5 | Trace functional requirements to schematic evidence | Functional clauses linked to signals. | done |
| SCHEMA-7 | Explain and validate engineering selections | Selections retain sources and limits. | done |
| SCHEMA-8 | Plan station, cabinet and network capacity | Capacity, reserves and deficits reported. | done |
| SCHEMA-9 | Compose a complete plant without an exact typical | Stable composition across input orders. | done |
| SCHEMA-10 | Generate conductor and terminal detail across boundaries | Cross-cabinet wires and lists agree. | done |
| SCHEMA-14 | Preserve authored work through plant revisions | Manual changes survive proposal replay. | done |
| SCHEMA-16 | Reuse reviewed corrections with explicit consent | Reviewed corrections require consent. | done |
| SCHEMA-17 | Guide a planner through a whole project change | Proposals use the displayed revision. | done |
| SCHEMA-29 | Capture product variants with source evidence | Versioned evidence for variants. | done |

</details>

### Engineering inputs

Start from the [published sources](../reference/schema-norms.md#public-source-register) and original fixtures.
Run available cases immediately. Freeze an independent reference before scoring that case.
Collect only missing evidence. Company-specific inputs are optional for this baseline.

| Id | Work | Done when | Status |
|---|---|---|---|
| GEN-13 | Build the public catalogue and reference model | Use the five briefs, public data sheets and two isolated profiles. Hand-author a reference drawing and separate model with device roles, variants, ranges, ports and expected pin groups. Identify unknowns and pin source revisions before comparison. Reuse original template bindings. Keep future customer overlays optional. | open (data) |
| PLANT-D | Freeze independent pilot inputs | Reuse GEN-13 and the H01 replay. Add a conflicting source, protected hand edit, permitted scope and expected point and connection lists authored outside the generator. A second reviewer checks the baseline. Split evaluation families before retrieval. | open (data) |
| PLAN-D | Complete the school schedule and expected decisions | Extend the public R01 schedule and H01 group with 20 matched rooms, four imported rooms, an excluded cooling service, two source revisions and unresolved pump and valve choices. Record expected questions, quantities and blocked outputs independently. Keep unseen variants separate. | open (data) |
| NORM-1 | Confirm applicable editions for the declared scope | Start with the [edition register](../reference/schema-norms.md#edition-and-scope-register). Verify the applicable Swiss versions, amendments and contractual scope, including NIV, NIN, cabinet and machinery boundaries. Record access for each normative claim. Continue public checks independently of clause access. | open (data) |
| NORM-1a | Map verified clauses and distinguish Kloxy rules | Extend the [rule evidence](../reference/schema-norms.md#rule-evidence) with reviewed edition, exact clause reference, method, scope and severity for each claimed rule. Check DCC to ICC migration and existing designation profiles. Leave unavailable clauses unverified. Keep licensed text outside the repository. | open (data) |
| SCHEMA-D | Complete the independent reference set | Reuse GEN-13, PLAN-D, PLANT-D and DELIVERY-0. Freeze SDK inputs, query scopes, expected error codes, change sets and protected originals independently from scripts. Supply only missing authorised inputs, expected results, acceptance limits and independent variants for the [reference jobs](../reference/schematic-integration.md#reference-jobs). Pin versions, reviewers, critical faults, sample sizes and manual baselines before comparison. Keep private files out of the repository. | open (data) |
| SCHEMA-DATA | Freeze the required product and search set | Workstream B derives the variant list from GEN-13 before scoring. Include a pump, valve and actuator, fans, dampers, sensors, room equipment, I/O and bus components across the five jobs. Cover every required role and interface, both wired and bus where specified, a near match and a missing option. Pin required order codes, revisions, sources, redistribution scope, approved mappings and expected results for exact, ambiguous and impossible queries. An independent reviewer validates each entry. Count legacy and unreviewed records separately. | open (data) |

### Automated verification

Run existing checks on the agreed data. Keep reference answers outside all generation paths.

| Id | Work | Done when | Status |
|---|---|---|---|
| DRAFT-V | Compare the integrated offline run with the baseline | After DRAFT-8, extend the [matched offline comparison](../benchmarks/2026-12-21_checked-draft.md) with the combined task. Preserve the build and input fingerprints, outcomes by case, missing evidence and resource deltas in the existing benchmark reports. Apply the [exit criteria](#release-decision). Reuse the run for diagnostics in PLAN-V and PLANT-V. Both still require independent engineering inputs. | done |
| EFF-4 | Check cache eviction and repeated undo | Run the [desktop replay](../reference/schematic-integration.md#office-measurements). On a single-sheet label edit verify unrelated revisions remain intact. Compare cold and evicted results and verify the starting state after 100 edits and undo. Use PERF-4 for CPU and memory ceilings. | open (check) |
| PLAN-V | Replay the planning pilot offline | With PLAN-D, run the [pilot](../reference/schematic-integration.md#school-and-heating-group-pilot) from empty and existing projects. Compare expected quantities, unanswered fields, questions, accepted changes and refusals. Use PLANT-V for the connected schematic, EFF and PERF for resource evidence. | open (check) |
| PLANT-V | Replay the integrated change without a provider | With PLANT-D, run the [shared scenario](../reference/schematic-integration.md) and the [plant pilot](../reference/schematic-integration.md#plant-pilot) on native and linked copies. All valid cases pass and all seeded faults block. Compare a cold rebuild, cancelled run, save, reopen, undo and repeat. Feed the same workload to EFF and PERF. | open (check) |
| GEN-7 | Verify one conventionally wired plant | With GEN-13, generate protection, switching, rails, I/O, cables, terminals, cross references and principle sheets from a fixed model. Compare origins, named endpoints, assignments and bytes on repeat. No new findings. | open (check) |
| GEN-10 | Compare the generated project with the reference | After GEN-7 generate the whole project from the model alone. Compare cabinet, network, plant sheets, states, terminal, cable, parts, point, EDE and bus exports with the frozen reference. Keep object IDs and unmatched endpoints for GEN-14. | open (check) |
| GEN-12 | Verify takeover against the independently entered model | After GEN-13 and bus recovery compare plants, aggregates, stations, points, channels and buses with the independently entered reference. Regenerate from a copy, list unmatched objects and compare differences for GEN-14. | open (check) |
| SCHEMA-SDK | Compare all supported callers and models offline | Workstream A runs SCHEMA-22 through SCHEMA-24, SCHEMA-36 and SCHEMA-38 through SCHEMA-44 after contract freeze. Each supported operation × caller has a positive example or a declared denial. Exercise invalid, stale, revoked, cancelled, repeated and oversized cases. Compare typed outcomes, revision, audit, rollback and resource ceilings. Replay every listed provider with fixed synthetic transcripts. Report any untested capability explicitly. | open (check) |
| SCHEMA-CLI | Verify the installed SDK on independent projects | After SCHEMA-45, SCHEMA-52, SCHEMA-SDK and SCHEMA-D run the installed package on a clean machine without a checkout, provider or desktop process. Exercise all five CH families under both presets from blank, plus supported standalone and linked retrofit copies. Run valid, incomplete, conflict and changed-input cases. Compare reopened identities, paths, preserved edits, artifacts, losses, denial cases and exit codes. Verify the CLI results against independent answers and authorised editor parity. No skipped case or unsupported success. | open (check) |
| SCHEMA-CHECK | Compare content, drawings and desktop behaviour | Workstream A runs SCHEMA-25 through SCHEMA-27 and SCHEMA-29 through SCHEMA-35 on SCHEMA-DATA and the [company profile](../reference/schema-norms.md#company-test-standard). Include SCHEMA-46 through SCHEMA-51. Compare all five drawing pairs under both presets, every query, fault, allowed exception and change after reopen. Exercise the packaged UI and image fallback. Count a hidden skip, a wrong automatic match or a silent substitution as failure. Keep this result separate from live model scores. | open (check) |
| SCHEMA-V | Verify the integrated release candidate | After SCHEMA-28, SCHEMA-D, SCHEMA-SDK, SCHEMA-CHECK and SCHEMA-CLI run the extended offline matrix, the [deep local verification](../guides/testing.md#verification) and the existing comparison stages on the release candidate. Check SCHEMA-53 and SCHEMA-54 with controlled runs. Reconcile report and source revisions. Every supported valid case passes and each seeded defect is detected for its intended reason. Keep failures and missing results visible. | open (check) |

### Manual acceptance

An authorised reviewer signs each result. Start with the baseline and references. SCHEMA-R comes last.

| Id | Work | Done when | Status |
|---|---|---|---|
| DELIVERY-0 | Review the public baseline with both profiles | Use disposable sample copies and the two public sheet presets. A planner records expected changes, protected edits and exceptions on the reference sheets. An independent reviewer repeats the baseline and records time, corrections and export differences. No affiliation with a customer is required. | open (review) |
| AI-10 | Review benchmark references | An independent engineer checks the expected result, seeded fault, valid counterpart and allowed questions per task, including the three-plant PDF case. Record reviewer and version before setting any review flag. | open (review) |
| INT-6b | Review the blind cases independently | An engineer reviews the starting files, expected endpoints, protected edits, questions and seeded faults for all three families. Freeze the reviewed versions and fingerprints before any provider comparison. | open (review) |
| PLAN-R | Have a planner validate the workflow | After PLAN-V a planner enters a partial brief, defers a choice, imports the room list and verifies the impact of a late change. Record wrong assumptions, repeated questions, time to first useful draft, correction minutes and time to acceptance against the same manual input. Share the report with PLANT-R. | open (review) |
| PLANT-R | Review the first delivered schematic independently | With PLANT-D and PLANT-V, have a planner review both views and the I/O list against the original sources. Record missed requirements, wrong assumptions, layout corrections and actual minutes before approval. Reuse GEN-14 and DELIVERY evidence where the revision and scope match. | open (review) |
| GEN-14 | Review expected wiring and project differences | An electrical planner compares GEN-7, GEN-10 and GEN-12 with independent reference drawings and published device data, including routes between plants, conductor pins and suitability for the specified scenario. Record discrepancies and send defects to implementation. Reserve physical verification for the actual installation. | open (review) |
| NORM-9 | Review the reference project and release findings | After NORM-1a an experienced electrical planner reviews the drawing, valid exceptions and false positives. Record object IDs, corrections and the clean rerun. Route confirmed rule defects to implementation with a failing example before sign-off. | open (review) |
| DELIVERY-2 | Run the profile pilot in the desktop app | After DELIVERY-0 the planner finds a rule and its source, previews exact objects, resolves a locked value, applies, undoes and reopens. Compare the drawing and settings with the approved baseline. | open (review) |
| DELIVERY-3 | Approve workshop output and MacSchema exchange | With an agreed rule set, confirm the faulty case blocks issue and the authorised exception is recorded. A panel builder compares lists, sheets and revision report. Reopen the native project and verify the exchange copy in MacSchema. Record losses. | open (review) |
| DELIVERY-4 | Review the public ventilation typical | With the L01 example and GEN-13, add a sensor, move a terminal and regenerate twice. Check both views, I/O, cables, terminals, the preserved hand edit and deliberate conflict. Repeat gives zero edits. Check the bus variant and workshop release. | open (review) |
| DELIVERY-6 | Verify target import and the as-built revision on a test system | After workshop and plant review, import EDE into an independent test target and trace the reference point through terminals, channel, BACnet, function description, display binding and test. Introduce a correction, retest and reopen both revisions. Identify simulated links. On-site commissioning requires separate field evidence for each actual deployment. | open (review) |
| DELIVERY-7 | Repeat setup with the second office profile | Use a fresh isolated configuration and compact preset. Time setup against the 15-minute limit. Reproduce the reference issue, interrupt a save and reconcile an offline change after reopen. Compare effort and corrections with DELIVERY-0. Report a profile comparison without claiming two real company deployments. | open (review) |
| SCHEMA-UI | Review desktop access and visual evidence independently | After SCHEMA-CHECK a planner and a second accessibility client repeat the tasks on a clean Windows profile. Compare keyboard and pointer work, accessible object identity, redacted crops, actual page and printed result. Check that a desktop agent can stop before acceptance, a changed project cancels pending work and no additional privileges are granted. Record the scope of OS-level access and residual risks. | open (review) |
| SCHEMA-CLI-R | Review one project transfer and the local permission boundary | After SCHEMA-CLI an independent planner reopens the H01 and L01 drafts in Studio. Trace the fault and compare original, generated and protected changes. Review refusal, normal approval, undo and recovery. A separate reviewer examines the installer, worker limits, local storage, permission revocation and original file integrity on a restricted Windows account. Retain findings and reviewed scope. | open (review) |
| SCHEMA-R | Decide schematic release against all evidence | After SCHEMA-V, SCHEMA-L, SCHEMA-AGENT, SCHEMA-CLI-L and SCHEMA-CLI-P reconcile all rows in the [release decision](#release-decision). A planner and the relevant trade reviewers inspect outstanding differences, verify corrections and record the signed scope against the exact candidate. Any missing mandatory evidence or unresolved blocker keeps this row open. | open (review) |

### Live model evaluation

Prepare paired runs and exercise offline references now. For live runs use authorised providers and
reviewed tasks. No company account is required. Keep public development runs, independent blind
comparisons and real field evidence distinct. No subscription automation.

| Id | Work | Done when | Status |
|---|---|---|---|
| AI-10a | Repeat the reviewed baseline and candidate | After AI-10, use matching fixture fingerprints, provider and model with at least two runs per task on each build. Report completions, false accepts and blocks, unnecessary questions, rounds, tool errors, cached and uncached tokens, latency and cost per verified result. Allow zero accepted seeded faults. Reuse the same capture runs for GEN-11. | open (live) |
| GEN-11 | Measure document capture on the three-plant PDF task | Reuse AI-10a. The model extracts the rated power from the attached data sheet, captures exactly three plants and generates their sheets in fewer than ten tool calls. Reopen and compare actual values and origins. Report wrong values and missing sources. | open (live) |
| INT-6 | Compare reviewed blind tasks by family | After INT-6b, run the [paired protocol](#measures) on the blind cases. Publish sample sizes, regressions, verified completions, false accepts and blocks, questions, edits after review, latency, calls, tokens and cost per verified completion. Keep failed runs in the totals. | open (live) |
| PLANT-L | Compare unseen projects with the baseline | After PLANT-V and independent review of the hidden references, reuse AI-10a and INT-6 where comparable. Run only on explicit request. Report results by family with paired trials, review effort and exceptions. A missing review stays unverified. | open (live) |
| SCHEMA-AGENT | Measure products, images and desktop use | After SCHEMA-SDK, SCHEMA-CHECK and SCHEMA-UI use approved models on synthetic copies. Compare structured tools, tools with permitted page crops and an external desktop agent on matched tasks. Include uncertain products, one hidden visual fault and a changed selection. Stop the external agent at the review boundary. Measure correct choices, abstentions, errors, time, calls, bytes, cost and planner intervention by path. No accepted critical faults. Run only with explicit authorisation. | open (live) |
| SCHEMA-CLI-L | Measure an external coding agent from brief to editable project | After SCHEMA-CLI-R and SCHEMA-V use an explicitly authorised coding agent with only the installed SDK, requested brief and approved inputs. The agent writes and repairs its own scripts. Exclude solution scripts, UI automation, repository access and hidden answers. Apply the [paired targets](#measures) to this path separately. Compare first proposals, verified completion, false approvals, questions, retries, commands, tokens, context bytes, elapsed time and cost against the same model with built-in tools where available. Record unsupported comparisons. | open (live) |
| SCHEMA-L | Measure first drafts on additional unseen families | After SCHEMA-V and independent reference review, reuse the [paired protocol](#measures) and prior authorised results where identical. Run only missing comparisons with explicit authorisation and eligible providers. Report per-family evidence for new work and retrofit separately. No automated subscription trials. | open (live) |

### Release measurements

Use the same builds and inputs for the [office measurements](../reference/schematic-integration.md#office-measurements).

| Id | Work | Done when | Status |
|---|---|---|---|
| PERF-1 | Profile the full app and establish the baseline | Record CPU model, cores, RAM, graphics, power mode, build and fixture. Measure at least three quiet runs of cold and warm open, idle, pan, edit, undo, agent replay, cancellation and save. Report median, tail latency with sample count, CPU seconds, peak private memory, bytes read and written and any available GPU or energy counters. Mark unavailable counters. | open (hardware) |
| PERF-2 | Measure idle CPU and repeated open and close | During 60 seconds after settling, a stationary view without active jobs has no repeating render or model rebuild and averages below 1% total machine CPU for the app tree on the reference profile. After ten open and close cycles, worker and cache counts return to their expected bounds. | open (hardware) |
| PERF-3 | Measure the offline agent burst | During a scripted burst of 100 edits with an agent replay, report queue high-water mark, stale jobs dropped and input latency. The queue stays within its declared limit. A cancelled or old job publishes nothing. Save, undo and accepted edits are never dropped. | open (hardware) |
| PERF-4 | Compare memory and CPU with fixed ceilings | Set explicit per-fixture memory and CPU-time ceilings from PERF-1 before evaluating the candidate. Show before and after for the same build profile and data. Editing a label on one sheet leaves unrelated sheet revisions intact. Eviction and a cold rebuild preserve results. A loop of 100 repeated edits and undo stays within the agreed ceiling. | open (hardware) |
| PERF-5 | Compare KXS and linked EWF with and without an agent | Attach the rebuild and queue overflow negative controls. Publish paired native KXS and linked EWF results for the same work, with and without an offline agent. Verify the existing TEMPO latency budgets, report remaining misses and separate initial conversion from everyday work. | open (hardware) |
| PERF-6 | Verify open, save, lists and kit placement on large projects | Report cold and warm time to usable input (under 1 s), responsiveness during save, changed-sheet counts for lists and EWF, kit placement (under 100 ms on the reference) and follow-up against TEMPO targets. | open (hardware) |
| SCHEMA-CLI-P | Measure the whole coding workflow on office hardware | After PERF-1 and SCHEMA-CLI measure cold start, warm inspect, strict checking, batch generation, render, cancellation, resume and repeat on the same machine. Include all child processes, CPU time, peak memory and I/O. Freeze numeric budgets before the candidate run using PERF-4. Require bounded reads on 500 sheets, zero unaffected sheet rewrites and no retained workers. Enforce the [batch and incremental budgets](../reference/engineering-sdk.md#efficiency-acceptance) against per-object calls and a cold rebuild. | open (hardware) |

### Deferred

MCP needs an explicit decision to resume. Controller code, simulation and web HMI follow
Schema acceptance. The [MCP contract](../reference/mcp-contract.md) and
[Studio design](../reference/studio.md) define the boundaries. Neither counts towards release.

<details>
<summary>Deferred work</summary>

| Id | Work | Done when | Status |
|---|---|---|---|
| MCP-1 | Define the external contract and threat tests | Review every field and deny undeclared expansion. | idea (code) |
| MCP-2 | Build the local stdio server | Test stdio lifecycle without a provider or listener. | idea (code) |
| MCP-3 | Authenticate the connection to the desktop | Reject wrong peers and sessions before project disclosure. | idea (code) |
| MCP-4 | Add local consent and enforce scope | Enforce explicit scoping, expiry and revocation. | idea (code) |
| MCP-5 | Limit disclosure and record access | Check nested fields, pagination, redaction and retention. | idea (code) |
| MCP-6 | Explain the selected equipment and open decisions | Trace H01 and distinguish command from feedback. | idea (code) |
| MCP-7 | Compare assemblies and preview a planning change | Show impact and conflicts without live changes. | idea (code) |
| MCP-8 | Isolate proposed changes from live documents | Verify every write sink on cancellation and crash. | idea (code) |
| MCP-9 | Accept incomplete facts for planner review | Only local review can confirm facts. | idea (code) |
| MCP-10 | Generate a checked draft from approved choices | Compare scoped results with the built-in path. | idea (code) |
| MCP-11 | Repair only supported findings | Use finding IDs, bounded retries and independent checks. | idea (code) |
| MCP-12 | Apply an approved revision once from the desktop | Only local approval can apply a reviewed diff. | idea (code) |
| MCP-13 | Package and configure the supported clients | Test signed setup without changing providers. | idea (code) |
| MCP-14 | Bound resource use and cancellation | Bound reconnects, resource use and cancellation. | idea (code) |
| MCP-15 | Automate security and engineering regression cases | Exercise the full acceptance matrix. | idea (code) |
| MCP-V | Run the offline release comparison | Compare fixtures, builds, storage modes and failures. | idea (check) |
| MCP-P | Establish permitted use for each client | Unverified access terms keep the client disabled. | idea (review) |
| MCP-R | Review the security and installation boundary | Review installation, rights, privacy and revocation. | idea (review) |
| MCP-L | Verify subscription operation and useful results | Use only explicitly initiated, authorised trials. | idea (live) |
| STUDIO-1 | Translate reviewed intent into executable functions | Preserve source and revision links. | idea |
| STUDIO-2 | Generate and check one controller target | Pin toolchain and verify diagnostics. | idea |
| STUDIO-3 | Generate a web HMI from typed bindings | Test editable bindings, commands and feedback. | idea |
| STUDIO-4 | Verify the complete plant workflow | Verify controller, simulation and HMI on one revision. | idea |

</details>

## After Schema

[Studio](../reference/studio.md#first-end-to-end-example) reuses the approved plant IDs, points,
versions and change transaction. Step 6 tests these boundaries using substitute modules.
After Schema acceptance, carry the same pump and a missing-feedback fault through four separate deliveries.

1. **STUDIO-1** · Convert reviewed language into typed functions with units, timing, interlocks,
   alarms, source links and expected traces. Block generation when the delay or signal is unknown.
2. **STUDIO-2** · Map that behaviour and I/O to one declared controller target. Build and test
   with the pinned toolchain, show diagnostics at the source and preserve reviewed local changes.
3. **STUDIO-3** · Bind an editable web HMI to the same points. Check command rights, measured
   state, stale data and alarm acknowledgement. Steps 2 and 3 can share recorded inputs.
4. **STUDIO-4** · Simulate normal, delayed and missing feedback, compare traces across modules,
   repeat without duplicates and change only the delay. Verify on the target before a site claim.
   Measure the one-day software goal independently of Schema time.

MCP remains deferred by decision. Expanding the catalogue beyond the agreed manifest requires a
new coverage count. Qualify each new format against the adapter tests before advertising support.

## Release calculation

Use the [scoring rules](../reference/schema-verification.md#release-calculation).
For each area, record passed and required cases, missing evidence and the candidate.
Offline development tests, public examples and blind trials have separate denominators.

## Measures

Apply the [paired evaluation](../reference/schema-verification.md#measures). Target 95%
first-pass for repeats, 90% for unfamiliar feasible attempts, a median of at most 30 minutes
to independent acceptance for repeats and zero accepted seeded critical faults. Use at least
20 distinct feasible jobs per group across the five families and two attempts per job per build.
Score the primary and coding paths separately. Keep timeouts and feasible refusals in the denominator.
Require a verified completion in each family and no drop against the paired baseline. See the [offline results](../benchmarks/2026-12-22_schema.md) for measured scope.

## Release decision

Require zero pending implementation rows and a complete evidence set for the same candidate.
The [independent decision](../reference/schema-verification.md#release-decision) follows
27/27 accepted areas. Sign SCHEMA-R last. A missing or stale result stays open.
