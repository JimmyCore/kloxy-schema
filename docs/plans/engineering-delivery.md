---
id: DELIVERY
title: Engineering delivery from client profile to as-built handover
status: ready
---

## Goal

Use one project from a client profile change through workshop issue to commissioning. The delivery lead
coordinates the pilots. Domain plans own implementation. Record the revision, expected and actual result,
reviewer and outstanding differences for each pilot. A passing repository test alone cannot close a pilot.

## Scope and ownership

| Lead | Owns | Handoff |
|---|---|---|
| Platform and data | Typed settings, profile versions, migration, rights and stable object references | Provides effective value, origin, lock, profile version and validation to UI, drawing commands and checks. |
| Desktop and drawing | Settings navigation, search, preview, drawing changes, undo and EWF exchange | Returns affected object IDs and before/after values from the same drawing operation used to apply the proposal. |
| Electrical and GA engineering | Rule catalogue, equipment and data-point model, typicals, generator and GA outputs | Supplies versioned rule definitions, expected plant data and deterministic generation results. |
| Project and integrations | Workshop lists, forms, issue records, external imports and field returns | Binds every output and returned record to the object and project revision. |
| QA and trade reviewers | Reference projects, format parity, usability, performance and release evidence | Electrical planner accepts designation and drawings, panel builder accepts the workshop pack, integrator and commissioning lead accept point mapping and field returns. |

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| DELIVERY-0 | Approve the pilot baseline | A planner signs the expected changes on sheets 100, 102 and 104, protected edits and exceptions for Mehrzweckhalle Nord, a legacy copy and two contrasting profiles. A second planner repeats the baseline and records time, corrections and export differences. | open (review) |
| DELIVERY-1 | Resolve company and client profile precedence | Migration preserves effective values. Overrides, locks, missing versions and repeated migration are covered. Adopting a newer version is explicit. | done |
| DELIVERY-2 | Run the profile pilot in the desktop app | After DELIVERY-0 the planner finds a rule and its source, previews exact objects, resolves a locked value, applies, undoes and reopens. Compare the drawing and settings with the approved baseline. | open (review) |
| DELIVERY-3 | Approve workshop output and MacSchema exchange | With an agreed rule set, confirm the faulty case blocks issue and the authorised exception is recorded. A panel builder compares lists, sheets and revision report. Reopen the native project and verify the exchange copy in MacSchema. Record losses. | open (review) |
| DELIVERY-4 | Accept the company ventilation typical | With GEN-13, add a sensor, move a terminal and regenerate twice. Check both views, I/O, cables, terminals, the preserved hand edit and deliberate conflict. Repeat gives zero edits. Check the bus variant and workshop release. | open (review) |
| DELIVERY-5 | Configure and test company automation | A rule can create a sheet from the editor or script with the same report, one undo step, no duplicate on repeat and no partial result on failure. | done |
| DELIVERY-6 | Verify target import, commissioning and as-built revision | After workshop and plant review, the integrator imports EDE and follows a field point through terminals, channel, BACnet, function description, HMI binding and test. Correct and retest on site. Approve the new issue and reopen both revisions. | open (review) |
| DELIVERY-7 | Repeat setup with a second company | Time setup against the 15-minute limit. Reproduce the reference issue, interrupt a save and reconcile an offline change after reopen. Compare effort and corrections with DELIVERY-0. | open (review) |

## Notes

Use the [Mehrzweckhalle Nord example](../../marketing/demo-aufnahmen/README.md) and the
[shared integration scenario](../reference/schematic-integration.md). Follow the decisions on
[profile precedence](../decisions/2026-12-10-standard-and-client-profiles.md) and
[manual edits](../decisions/2026-12-09-generated-schematic-and-hand-changes.md).
[NORM](norm.md) owns source verification and [GEN](generation.md) owns equipment and wiring comparisons.
Keep [release performance](performance-acceptance.md) separate.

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
