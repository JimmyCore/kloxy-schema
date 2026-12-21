# Schematic integration and acceptance

Use these cases with the [work plan](../plans/checked-draft.md). Keep synthetic development
fixtures separate from independently reviewed inputs and unseen families. Use private copies
and preserve the originals. Report the source revision, expected and actual result, reviewer and
unresolved findings. A successful automated replay does not establish engineering acceptance.

Use the [Swiss public baseline](schema-norms.md) in disposable configurations. The public
briefs seed development. Independently specify the expected diagrams and protected edits.
Apply real company profiles only for a requested deployment.

## Reference jobs

Use the following release matrix.
Extend it for every additional advertised family or supported output. Pin required cases before
the run. A missing assembly must remain visible. It cannot be reclassified after a failed test.

| Job | Required change | Independent counterexample |
|---|---|---|
| Heating | Extend the [H01 retrofit](#shared-acceptance-scenario) with feedback and a documented alarm. Repeat the H30 rating change and H31 bus variant from the [delivery review](#repeatable-delivery-review). | Same-code neighbour, bypassed contact or changed rating with a manually substituted article. |
| Ventilation | Extend the existing L30 company example with a fan, damper and measured air temperature. Add the second sensor while preserving a moved terminal. | The sensor sits on the wrong air branch or uses the command as feedback. |
| Cooling | Add a mixed water circuit with a separate return sensor and a shared upstream connection. Change a valve variant and confirm the affected branch, points and lists. | Cross two equal-type returns or provide conflicting ratings. Equipment counts remain plausible. |
| Rooms | Extend the [school pilot](#school-and-heating-group-pilot) from 20 named rooms and four IFC matches to heating, cooling, ventilation and CO₂ measurement. Renumber one room and retain its exclusion. | Duplicate IFC membership, one excess assignment or a cooling demand on the excluded room. |
| Combined project | Connect the families across sheets, cabinets and stations. Start once from a partial brief and once from an independently drawn installation. Reissue after a field correction. | A valid-looking cross-plant link uses the wrong destination, a stale export or a changed client profile. |

For every family include a normal case, an incomplete but usable brief, one contradiction and an
unfamiliar feasible combination without a matching whole template. Verify the manual editor and
the same supported operations through agent tools. Run native KXP with KXS, standalone KXS where
applicable and linked EWF. Specify the expected export loss for unsupported foreign fields. A loss
report is useful evidence of refusal. It never proves successful interchange of those fields.

## School and heating group pilot

1. Start a KXP without a sheet. Enter **24 classrooms** with heating, cooling, ventilation and CO₂
   measurement. Keep the valve signal open. Enter H01 with one pump and a mixing valve, no rating and no
   final article. Save and reopen. The draft contains only the supplied requirements. No room IDs, I/O assignments or articles are invented.
2. Match 20 named rooms to the planned quantity. Show 20 assigned and four remaining. Match the remaining
   four through an [IFC import](../../kloxy/crates/kxproject/src/ifc.rs). Reimport by GlobalId. Show 24,
   including a renamed room, and flag an extra or ambiguous match for review. Membership in two zones
   does not count a room twice. Do not assume that every service has one device per room.
3. Exclude cooling explicitly in one room. Change a shared cooling setting. Preview 23 affected rooms and
   the preserved exception. Ask one grouped question. Reject, retry, accept, undo and reopen.
4. Introduce conflicting pump communication data. Continue unrelated room work. Resolve the source,
   confirm the remaining required inputs and review the I/O impact. Then use the [H01 pilot](#plant-pilot). Keep the moved
   terminal. A repeated generation yields zero additional changes.

## Plant pilot

Extend [H01](#shared-acceptance-scenario) to a mixed heating group
with pump, mixing valve and temperature sensors. Use two separate starts.

1. **New design.** Start with a blank KXS in a KXP, the reviewed public catalogue, a plant list, a short functional
   brief and a data sheet. Use GEN capture and preview to reconcile the sources. Generate the principle
   and electrical sheets, I/O and terminal lists. Compare with the signed reference by role and endpoint.
2. **Retrofit.** Start with an independent hand-drawn copy and a moved terminal. Ask for pump feedback
   and documentation of a missing-feedback alarm. The timeout comes from an approved source or stays
   unresolved. Check what can be derived before asking the planner.

Use separate working copies for the following checks.

- Show the correct branch, actual pump device, feedback point and binding. A similarly named neighbour
  cannot supply the observation. A command alone cannot prove feedback.
- Change the feedback source. Update affected connections, point lists and documentation. Preserve the
  hydraulic path. Change only the documented delay and verify electrical and hydraulic geometry stay intact.
- Put a sensor on the wrong branch, exchange two equal-type returns and omit a required point in separate
  variants. Each case fails independently. Preserve intended open ends and unrelated hand edits.
- Distinguish verified wiring, documented control intent and tests still due on a future controller.
  Keep field verification and release with the responsible engineer.

## How a request becomes a drawing

1. Accept natural language, a selection or a source document. Resolve the plant, device role and relevant
   company rules. Keep a citation or a user decision for each material assumption.
2. Query typed objects and their electrical connections. A small rendered region can clarify overlapping labels.
   The source of connectivity is the model. The agent never edits EWF records or KXS JSON lines directly.
3. Before generating anything, record what must exist, which connections are required or forbidden, what may
   stay open, which manual edits must survive and which facts remain unknown. Resolve blocking conflicts.
4. Use existing engineering operations to select or compose compatible assemblies. The generator handles
   placement, routing and numbering. Return an inspectable proposal with affected objects and reasons.
5. Compare the result to the original expectations and applicable rules. A generator reporting success cannot
   certify its own output. Repair within the approved scope or show the outstanding issue. Keep the engineer
   in charge of acceptance.

## Shared acceptance scenario

For a new design, first use the [school pilot](#school-and-heating-group-pilot)
to prepare the approved H01 inputs. For a retrofit, start directly from the existing drawing.
Use a small synthetic H01 fixture for integration. Keep blind evaluation families separate. No live provider
is needed for the deterministic run.

> Add run feedback to pump PU001 in H01 like the neighbouring group. Keep the terminal I moved by hand.

| Step | Evidence to keep |
|---|---|
| Create | With an empty profile and no EWF installation, create a KXP and KXS. Also open the KXS alone. Record accessed source files and format choice. |
| Understand | Supply two similar pumps and a conflicting signal in a source document. Show the candidate IDs, relevant circuit path, conflicting evidence and one focused question. No edit before resolution. |
| Propose | Resolve the signal from a reviewed fixture. Show the new point, physical endpoints, channel, affected sheets and retained terminal position. Reject a plausible but incompatible copy. |
| Interrupt | Edit an unrelated label, then change a proposed channel while the agent works. Reject the stale binding, keep the manual changes and test cancellation. |
| Verify | Recompute a fresh proposal. Inject a swapped destination with unchanged counts and separately hide a label. Each faulty variant fails the appropriate independent check. A valid variant passes. |
| Persist | Accept as one local step, undo and redo. Save and reopen. Resolve the same object identities and endpoints. Repeating the request produces zero additional changes. |
| EWF compatibility | With the shipping registry, create and reopen EWF, edit a linked sheet, save back and re-read an external change. Verify untouched bytes, conflict handling and loss reports. A native-only pass cannot clear this check. |
| Adapter extension | Register the test adapter alongside EWF. Exercise the same application import and export entry points for both. Verify that each reports its own capabilities and that native KXS still works with an empty test registry. |
| Measure | Repeat editing on the large fixtures during offline agent replay. Report input latency, CPU time, memory and queue bounds. Separate deterministic checks, real model trials and human review. |

The integration evidence belongs in the existing test and benchmark reports. Record unavailable checks as
unverified. Offline replay proves the tool path. A judgement about model quality requires separate unseen
tasks, reviewed answers and repeated runs with the same model.

## Acceptance cases

- **New work.** Start with 24 classrooms and one cooling exclusion. A change affects 23. A conflicting
  pump signal holds the dependent work. After clarification, trace the observed feedback separately from
  the command through the principle view, actual electrical endpoints and point assignment.
- **Existing drawing.** Distinguish two similar pumps by scoped identity. Keep the moved terminal and
  an unrelated label edit. A concurrent channel change invalidates the proposal. Cancel and retry from
  current evidence. Preserve the hydraulic path. Report any missing alarm delay as unresolved.
- **Faults.** Inject each defect independently alongside a valid counterpart. Inspect the first result
  before repairing it. Check the original obligations again afterwards. Keep repairs within the proposal and authorised scope.
  An ambiguous fault must stay visible. Prove that replaying an accepted result yields zero additional changes.
- **Persistence.** Verify one local undo and redo, discard and recovery after interruption. Check linked
  write-back on private copies, untouched sheets, external conflicts and explicit EWF losses. Keep native
  requirements in Kloxy. Never count an unsupported export or a deferred field check as verified.

### Agent verification

Use the [paired H01 replay](../benchmarks/2026-12-18_int-offline.md#h01-table-verification) to check
channel E2, labels and point identity after reopening. Follow the L01 sensor through terminals and
cable cores. Reject partial point keys. A match from `engineering_comparable` provides local
evidence for one revision. Verify the destination across sheets and repeat the lookup after a change.

| Risk | Existing regression |
|---|---|
| A visually similar example has the wrong return path | `top_three_prefers_the_return_path_over_a_visual_match` |
| A missing role is silently filled or a repeated request adds a second pump | `company_roles_generate_without_a_whole_pump_typical` |
| A reviewed correction leaks into a different document | `reviewed_channel_replay_stays_local` |

## Repeatable delivery review

Use disposable copies of Mehrzweckhalle Nord. Keep the original EWF file, its converted KXS copy and the company directory together. Record the source revision, company version, profile IDs and versions, reviewer, expected object IDs, actual changes and unresolved findings. Preserve the signed reference separately from generated output.

| Case | Repository exercise | Acceptance outside the test suite |
|---|---|---|
| Tags and ordering | In settings compare the original letters with IEC 81346-2009. Record the page, element ID and old and new tag for each proposed edit on sheets 100, 102 and 104. Compare all changed tags with the preview, undo, redo, save and reopen. Switch insertion between existing terminals and next free number. Check that the order rule leaves sheet numbers intact. | Have a planner mark one protected edit and approve the expected differences before applying them. Check the client exception against a real locked company value using the [precedence decision](../decisions/2026-12-10-standard-and-client-profiles.md). |
| Workshop issue | In revisions select the workshop option. Run once without a release pipeline, once with a loose device reported as an error, and once clean. Check the reviewed exception with and without the standard role. Compare the sheet IDs, SVGs, lists and report in Werkstatt.zip with the released state. Make a new revision and compare the exported bytes again. | Verify duplicate tags, valid multiple views, channels and required fields against the agreed catalogue. Open the EWF exchange copy in MacSchema and record differences. |
| Regeneration | Generate H30, manually move the F1 protection device, change the power to 2 kW and regenerate twice. Expect F2 at the manual position and no additional drawing on repeat. A deleted field feeder stays deleted. H31 requires a bus segment and address. | Repeat with the company ventilation typical, an added sensor, a moved terminal and a deliberate conflict. Review cables, terminals, I/O and both sheet types before release. |
| Automation | In Studio choose the missing-sheet rule, number 9876 and title Prüfung. Select an event and test as a proposal. Compare with the generated script. Accept once, retrigger, try a different title and undo. The script regression also injects a failure after creation. | Use an unused sheet number on a copy when trying the workflow with a company standard. |
| Field correction | Bind H01.PU001.A01 to station 1, slot 0, E2. Reject the earlier protocol. Match the point ID in Datenpunkte.csv to bindings.json and the test ID in pruefprotokoll.json. Resolve EDE-offen.csv before target import. Change the connection, verify the affected tests require fresh measurements, retest and issue again. Compare both archived copies. | Verify the actual field and module terminals, import EDE into the agreed target and have the integrator confirm the corrected as-built version. |
| Profile transfer | Import the standard into an isolated company folder. Open a local project offline, edit, save, reopen and reconcile. Use the revision recovery tests for interrupted release. | Use the compact preset in a second isolated office configuration. Reproduce the reference issue and record setup and correction effort. Run the [performance acceptance](#office-measurements) separately. |

### Company checks

The release, Bern and UZH profiles provide triggers for release, PDF, print and write-back.
A client pipeline can check addresses without applying settings to the project. Validate the
installation separately before approval.

For a company check, enter the stem of a TypeScript file in the company folder `Automationen`.
Use the read-only SDK to return findings with a sheet number, message and optional severity.
A missing script, invalid result or execution failure blocks the gate.

```ts
return kx.list_pages().filter(p => !p.title.trim())
  .map(p => ({page: p.page, text: "Blatttitel fehlt", severity: "error"}))
```

### As-built archive

An As-built export stores the completed package next to the KXP file in `<project>.as-built/<plant ID>/<content digest>/As-built.zip` before writing the selected copy. Include this directory in project backups and transfers. The digest identifies the bytes. It provides no signature. Inspect `Ausgabe.json` for the project, plant, author, date and protocol digest. Identical packages share one entry. An unreadable or mismatched entry blocks reuse. If writing the selected copy fails, the archived package remains available. HMI drafts and standalone protocols are outside this archive.

The regression `delivery_field_correction_requires_retest_and_preserves_both_issues` changes a point definition, rejects the stale return, records a fresh result and exports to the original destination. It verifies both archived versions and checks the response to archive damage. Integrator approval and physical field verification remain outstanding.

Run `cargo xtask check --crate kxcore,kxdocs,kxproject,kxdesk` from `kloxy`. The focused `delivery_` filter covers the pilot paths. The full selection also runs company standard, generation, commissioning, PLC, recovery and desktop command tests. A green run does not certify external exchange or engineering compliance.

## Office measurements

Run `tools/desktop-profile.ps1 -Exe <desktop> -Fixture <native.kxs> -LinkedFixture <source.ewf>`
for paired replay. Use matching fixtures. Each run copies each input into fresh profiles with and
without ten offline agent reads. The replay checks idle rebuilds, pans, cancels a save snapshot,
checks each of 100 undo steps, saves and repeats close and warm open ten times. Inspect each
`replay.json` alongside process totals and missing counters in `runs.csv`. Idle CPU is a separate run.

Reuse the bounded drawing and hit-grid caches, hidden-pane suspension and worker cancellation.
The desktop worker replay uses 100 text edits on a private native sheet, ten local agent reads,
a cancelled queue, two saves reopened from disk and 100 undo steps. The command mailbox runs on
the test thread and the worker runs on its own thread. Run the test filter
`edit_burst_with_offline_agent` with output enabled to inspect peak pending jobs, discarded page
jobs and input times. The counts enforce the contract. Timings are descriptive. Negative controls
retain a second job and evict an unchanged drawing to force a redundant rebuild.
Use the [release measurements](../plans/checked-draft.md#release-measurements) to record the result.

Capture the original baseline first, then compare the completed changes. Proposed reference profile is Windows, four CPU
cores, 16 GB RAM, integrated graphics, SSD and balanced power. Record actual hardware and distinguish a proxy
from a real run. Use the 53-sheet replay for quick checks, the 173-sheet reference and 500-sheet fixture for
release measurements. The generated 175-sheet proxy is distinct from the 173-sheet reference. Use a fixed local provider replay to isolate application costs from network wait.
The idle target is provisional. Validate it on the reference profile before making it a release threshold.
Record the command budget result from [final verification](../guides/testing.md#performance-budget)
once. Compare release timings separately. Recheck follow-up, button release, initial conversion and
write-back under matched load before attributing a regression.
