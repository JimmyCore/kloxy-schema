---
id: DELIVERY
title: Engineering delivery from client profile to as-built handover
status: active
branch: delivery
---

## Goal

A planner changes the client profile of an existing project, sees the affected equipment, accepts the change, and issues drawings and lists that agree. The same project then carries a plant change from design through panel building to commissioning. The first release ends at the profile change. Each later release has its own user and acceptance case.

**Accountable owner:** engineering delivery lead. Assign a person to each role at kickoff. The leads below own integration and acceptance across workstreams. Implementation tickets belong to the linked domain plans. A release can use a subset of a domain stage while the remaining work stays open there.

## Scope and ownership

| Lead | Owns | Handoff |
|---|---|---|
| Platform and data | Typed settings, profile versions, migration, rights and stable object references | Provides effective value, origin, lock, profile version and validation to UI, drawing commands and checks. |
| Desktop and drawing | Settings navigation, search, preview, drawing changes, undo and EWF exchange | Returns affected object IDs and before/after values from the same drawing operation used to apply the proposal. |
| Electrical and GA engineering | Rule catalogue, equipment and data-point model, typicals, generator and GA outputs | Supplies versioned rule definitions, expected plant data and deterministic generation results. |
| Project and integrations | Workshop lists, forms, issue records, external imports and field returns | Binds every output and returned record to the object and project revision. |
| QA and trade reviewers | Reference projects, format parity, usability, performance and release evidence | Electrical planner accepts designation and drawings, panel builder accepts the workshop pack, integrator and commissioning lead accept point mapping and field returns. |

Roles can be combined according to capacity. Plan in two-week iterations. Use the first iteration to size the profile pilot from actual migration and drawing work. Schedule later releases against their entry and exit criteria.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| DELIVERY-0 | **Pilot baseline.** Delivery lead and QA start together. Take the owned Mehrzweckhalle Nord example, a legacy project copy, two contrasting profiles and a manually approved change list. Record current drawing time, manual corrections and export differences. | A second planner can repeat the baseline from the supplied files. Each expected change, protected hand edit and deliberately faulty case identifies an object and expected result. Scope and sign-off roles are agreed. | active (planner sign-off pending) |
| DELIVERY-1 | **Profile engine.** Platform owns the first slice of SET-1/2/3/6/8 after the profile precedence decision. Start with device tags, inserted terminal numbering and sheet order. Migrate the existing project and company values and pin the chosen profile version. | Old projects open with identical effective values. Applying a newer profile is explicit. Tests cover a project override, a company lock in conflict with a client requirement, a missing profile version and a repeated migration. Personal preferences never alter the drawing. | done |
| DELIVERY-2 | **Profile pilot in the desktop app.** Desktop starts with the agreed settings interface while Platform implements DELIVERY-1. Use the impact preview, search and undo from SET-4/5. Apply changes through the existing proposal mechanism. | From the normal settings window a planner finds a rule, sees its source, previews the exact affected objects, resolves a conflict and applies the profile. Undo restores the original drawing and settings together. Saving and reopening retains the result. QA compares preview, actual changes and DELIVERY-0 expectations. **First pilot release.** | active (desktop pilot pending) |
| DELIVERY-3 | **Checked workshop issue.** Electrical and QA begin the rule catalogue and fault examples during the profile pilot. Project and Desktop integrate NORM-1 through NORM-9 in slices, LIST-5c/5d/7, FORM-1/2/4/5, KXA-3e and the required ADP-8/9 work. Start with duplicate tags, duplicate channel assignments and required title fields. | A seeded error is found on the correct object and stops workshop issue. The clean project yields a matching terminal plan, cable list and sheet set with a revision-bound report. An authorised exception is visible in the released record. A reviewer reopens the native project and checks an EWF exchange copy in MacSchema. **Workshop release.** | active (exchange acceptance pending) |
| DELIVERY-4 | **Generate and revise one plant.** GA owns a conventional plant first (GEN-1 through GEN-7), then one bus variant (GEN-8) and regeneration (GEN-9). Start modelling as soon as the stable IDs and profile interface are agreed. Reuse the existing feeder, typical and channel assignment paths. | Add a sensor to the reference ventilation plant and move a terminal by hand. Generation updates principle and electrical sheets, cables, terminals and I/O. A second identical run proposes zero edits. The terminal keeps its position and a deliberate conflict is reported. The workshop release checks pass. **Plant engineering pilot.** | active (company typical acceptance pending) |
| DELIVERY-5 | **Company automation.** Platform owns the shared command interface, Desktop the event/condition/action editor. Build on SDK-1/2/4 and SET-7. Use NORM-6 for check blocks and NORM-10 when scripts can participate. Pilot one sheet-creation workflow before generalising. | A standard manager configures a workflow without code. A trial on the pilot project shows affected objects. Applying it is one undo step. Repeating the event produces no duplicate sheet, and a failing action leaves no partial changes. UI and script produce the same report. | done |
| DELIVERY-6 | **GA handover and as-built.** Project and GA extend DELIVERY-3/4 using FUNC-1 through FUNC-6, GA-6/8/9 and PRJ-16/17. Deliver a point list and EDE import first, then the function description, HMI bindings, point test and return of field changes. | The integrator imports the agreed data in the target system. A reviewer follows one point from field device through terminal, channel and BACnet object to HMI and test result. A field correction and retest produce an approved as-built revision with the issued version still available. **Handover pilot.** | active (target import pending) |
| DELIVERY-7 | **Rollout to another company.** Platform and QA run the SET-6 setup acceptance, DATA repository and offline work needed for the pilot, DAY-1 and TEMPO-P0/P6. Extend profiles to the remaining settings areas in the order supported by real projects. | A second company configures the agreed standard in under 15 minutes and reproduces its reference output. An interrupted save and an offline edit survive reopen and reconciliation. Compare planning time and corrections with DELIVERY-0 and defer the 173- and 500-sheet budgets to [final verification](performance-acceptance.md). | active (second company acceptance pending) |

## Notes

**First iteration backlog.** Each result is small enough to review independently.

| Ticket | Lead | Result for the first review |
|---|---|---|
| 1. Reference issue | QA with a planner | Copy of the example with expected changes on sheets 100, 102 and 104, one protected hand edit, and one exception. Obtain a second company profile and a reviewer with MacSchema access for exchange acceptance. |
| 2. Profile precedence | Product and Platform | Resolve the existing profile decision using one actual company lock versus client rule. Name who may approve the exception and where the project records it. |
| 3. Settings inventory | Platform | Trace the three pilot settings from storage through every reader and writer. Agree the effective-value interface and migration examples with Desktop and QA. |
| 4. Settings prototype | Desktop | In the normal settings flow a planner searches for terminal numbering, reads its origin and sees a before/after example using the agreed interface. |
| 5. First drawing operation | Drawing | Produce a preview for one tag-pattern change. Compare its stable IDs and before/after values with one applied and undone change on a project copy. |
| 6. First check | Electrical engineering | Prepare one duplicate-tag case and one valid multi-view device. Confirm expected findings with the planner. Attach the applicable company rule or verified source and edition. |
| 7. First workshop comparison | Project and integrations | Freeze the expected terminal, cable and title-block output for the example. Record any format-specific loss and agree the comparison with the panel builder. |

**Critical dependencies.** DELIVERY-0/1/2 lead to the profile pilot. QA fixtures, the settings prototype and rule inventory can start in parallel. The workshop release needs validated rules and issue evidence. Model and generator work can start independently, with workshop checks required for the integrated plant pilot. Company automation needs a stable command contract. Commissioning needs stable data-point IDs and the target system's import sample. Revisit the release order at the first demo with measured effort and available staff.

**Source and model decisions.** Before shipping a norm profile, the trade owner records its applicable edition, scope, checking method and reviewed examples. Include the DCC-to-ICC transition in the edition review and keep legacy document classifications on their agreed version. Before cross-sheet regeneration, resolve ownership between generator and agents and the treatment of hand edits. Use one stable object ID for the reference in drawings, lists, exports and test records. See [profile precedence](../decisions/2026-12-10-standard-and-client-profiles.md), [generator ownership](../decisions/2026-12-09-generation-scope.md) and [regeneration and hand edits](../decisions/2026-12-09-generated-schematic-and-hand-changes.md).

**Follow-on work.** After the handover pilot, size cross-trade change impact with PRJ, repeatable room types with GEN, cabinet capacity and reserve calculations with Electrical, and return of marked-up drawings with GA-9. Select the first of these by measuring rework on a live project. The existing GA scope gives Saia hardware priority and defers PLC code generation. [GA scope](../decisions/2026-11-19-ga-engineering-scope.md)

**Domain plans.** [Settings](../archive/settings.md), [checks](norm.md), [drawing workflows](../archive/everyday.md), [native drawing](../archive/kloxy-app.md), [EWF adapter](../archive/ewf-adapter.md), [builders](../archive/builders.md), [equipment](../archive/devices.md), [generation](generation.md), [agent tools](../archive/ai-schema-builder.md), [lists](../archive/lists.md), [forms](../archive/forms.md), [SDK](../archive/sdk.md), [GA](../archive/ga-engineering.md), [function descriptions](../archive/function-descriptions.md), [projects](../archive/project.md), [master data](../archive/master-data.md), [testing](../archive/testing.md) and [performance](tempo.md). Reference drawings and project stages are described in the [Mehrzweckhalle Nord example](../../marketing/demo-aufnahmen/README.md).

## Verified engineering paths

The test catalog and isolated company directories provide repeatable technical checks. Customer approvals remain with the named reviewers in the table below.

- **Profiles and transfer.** The IEC preview compares every proposed tag with its applied value by device or cable ID. A manual article on 102Q4 survives reopen. The company test transfers a locked AKS rule to an independent directory, confirms the Bern exception, saves a change offline and requires fresh consent after adopting a changed company rule. Reapplying an unchanged standard adds no undo step. The registry test reads the legacy terminal lock repeatedly without rewriting its source.
- **Workshop.** A duplicate K99 on sheets 102 and 105 at the same location blocks release and identifies the offending object. Correcting the location allows release. New revisions record a checksum separately from the ZIP. It detects accidental damage and replacement. Older releases without a checksum remain readable. A missing archive with a recorded checksum still prevents reopening that revision. Keep the complete companion folder with the drawing.
- **Ventilation.** The L30 fixture uses a PT100 feeder and FHP039 principle symbol with an explicitly selected PLC and analogue module. Add TF002 after moving a terminal of TF001. Verify both views, cable, terminals, one new input, unchanged undo history on repeat and the workshop gate for duplicate tags. Changing the article in the company typical must report a conflict on TF001 and preserve its terminal position. This gate covers the duplicate rule only.
- **Recovery.** The interrupted workshop test stops after swapping the snapshot but before committing the revision record. Recovery must restore the previous drawing bytes, remove the unpublished package and allow another release.

## Repeatable delivery review

Use disposable copies of Mehrzweckhalle Nord. Keep the original EWF file, its converted KXS copy and the company directory together. Record the source revision, company version, profile IDs and versions, reviewer, expected object IDs, actual changes and unresolved findings. Preserve the signed reference separately from generated output.

| Stage | Repository exercise | Acceptance outside the test suite |
|---|---|---|
| 0–2 | In settings compare the original letters with IEC 81346-2009. Record the page, element ID and old and new tag for each proposed edit on sheets 100, 102 and 104. Compare all changed tags with the preview, undo, redo, save and reopen. Switch insertion between existing terminals and next free number. Check that the order rule leaves sheet numbers intact. | Have a planner mark one protected edit and approve the expected differences before applying them. Check the client exception against a real locked company value using the [precedence decision](../decisions/2026-12-10-standard-and-client-profiles.md). |
| 3 | In revisions select the workshop option. Run once without a release pipeline, once with a loose device reported as an error, and once clean. Check the reviewed exception with and without the standard role. Compare the sheet IDs, SVGs, lists and report in Werkstatt.zip with the released state. Make a new revision and compare the exported bytes again. | Verify duplicate tags, valid multiple views, channels and required fields against the agreed catalogue. Open the EWF exchange copy in MacSchema and record differences. |
| 4 | Generate H30, manually move the F1 protection device, change the power to 2 kW and regenerate twice. Expect F2 at the manual position and no additional drawing on repeat. A deleted field feeder stays deleted. H31 requires a bus segment and address. | Repeat with the company ventilation typical, an added sensor, a moved terminal and a deliberate conflict. Review cables, terminals, I/O and both sheet types before release. |
| 5 | In Studio choose the missing-sheet rule, number 9876 and title Prüfung. Select an event and test as a proposal. Compare with the generated script. Accept once, retrigger, try a different title and undo. The script regression also injects a failure after creation. | Use an unused sheet number on a copy when trying the workflow with a company standard. |
| 6 | Bind H01.PU001.A01 to station 1, slot 0, E2. Reject the earlier protocol. Match the point ID in Datenpunkte.csv to bindings.json and the test ID in pruefprotokoll.json. Resolve EDE-offen.csv before target import. Change the connection, verify the affected tests require fresh measurements, retest and issue again. Compare both archived copies. | Verify the actual field and module terminals, import EDE into the agreed target and have the integrator confirm the corrected as-built version. |
| 7 | Import the standard into an isolated company folder. Open a local project offline, edit, save, reopen and reconcile. Use the revision recovery tests for interrupted release. | A second company reproduces its reference issue and records setup and correction effort. Run the [performance acceptance](performance-acceptance.md) separately. |

### As-built archive

An As-built export stores the completed package next to the KXP file in `<project>.as-built/<plant ID>/<content digest>/As-built.zip` before writing the selected copy. Include this directory in project backups and transfers. The digest identifies the bytes. It provides no signature. Inspect `Ausgabe.json` for the project, plant, author, date and protocol digest. Identical packages share one entry. An unreadable or mismatched entry blocks reuse. If writing the selected copy fails, the archived package remains available. HMI drafts and standalone protocols are outside this archive.

The regression `delivery_field_correction_requires_retest_and_preserves_both_issues` changes a point definition, rejects the stale return, records a fresh result and exports to the original destination. It verifies both archived versions and checks the response to archive damage. Integrator approval and physical field verification remain outstanding.

Run `cargo xtask check --crate kxcore,kxdocs,kxproject,kxdesk` from `kloxy`. The focused `delivery_` filter covers the pilot paths. The full selection also runs company standard, generation, commissioning, PLC, recovery and desktop command tests. A green run does not certify external exchange or engineering compliance.
