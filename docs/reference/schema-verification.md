# Schema verification

Use the [evidence rows](../README.md#engineering-inputs) for the required inputs
and individual checks. Keep the development cases separate from blind jobs. The
[offline example](../benchmarks/2026-12-22_schema.md) shows how to interpret a partial run.

[Scoring](#release-calculation) · [Model and time targets](#measures) ·
[Final decision](#release-decision) · [Test entry points](#verification-handoff) ·
[Catalogue and planning](#catalogue-and-planning-handoff)

## Release calculation

### Independent evidence input

Run the H01 comparison with a fixed KLOXY_CANDIDATE. Save its coverage.baseline before
collecting results. With no KLOXY_EVIDENCE_DIR the comparison reports zero observations.
Point KLOXY_EVIDENCE_DIR at a trusted local directory supplied by the reviewers. Its
observations.json contains an array of records. Each record contains id, baseline, runner,
reviewer, artifact, sha256 and the four booleans executed, waived, passed and within_budget.
For SCHEMA-R also supply a separate trade_reviewer. Keep the signed originals with the
reviewers. The importer checks identity labels and content consistency. Authentication of
reviewers and verification of their signatures remain external.

Set KLOXY_CASES_FILE before recording the baseline. Supply a JSON object keyed
by evidence ID. Each value is an array of expected cases with nonempty case,
path, revision, profile and expected strings. Pin applicable render digests,
product_role, clause and integer budgets by metric. An absent case list earns
no credit. Each observations entry supplies case, file and sha256 for a separate
runner JSON in the same directory. Include reviewed for a clause. Each runner
records the case, candidate, path, revision, profile, actual outcome, executed,
waived, acceptedCritical, metrics and the applicable pinned fields.
KLOXY_REPLAY_FILES accepts a platform path list of local CLI transcripts,
replay.json and delivery.json for diagnostics on the matching package candidate.

Live rows require mode live and a runs array. Freeze study on the expected case
without runs. The scorer joins these two inputs to form the
[paired comparison input](../../kloxy/crates/kxagents/src/trials.rs).
Freeze the two builds, caller path, model, profile, hardware and task references.
Keep the task map outside the agent process. Join the caller observations to
the reference map only after the run. Use opaque revision IDs and digests for
scripts and retrieval. Exclude the held-out fixtures and their near copies from
all retrieval. Route each miss to its owner through a separate public regression.
All seven live packages require paired live attempts on both builds. Engineering studies
use heating, ventilation, cooling, rooms and combined. The legacy labels heat, air and cool
map to their respective families before counting jobs. AI-10a and GEN-11 can use a focused
study with fewer families. For GEN-11 each candidate attempt must complete in one to nine
tool calls. The runner records plants (exactly three) and confirms reopened, ratedPowerMatches,
originsMatch and sheetsGenerated. Keep the original records with the reviewer.
A missing completion contributes infinite time. A null median or tail indicates
an unavailable or infinite measurement. The interval counts a task once and
requires every repetition to pass on first display.

Each artifact is a distinct JSON file in that directory. Copy id, baseline, runner and the
four outcome booleans into the artifact alongside a nonempty observations array. Use the
lowercase SHA-256 of its exact bytes in the index. A changed requirement, input or build
changes the baseline. Editing only a status leaves the baseline stable. Local runs cannot
supply review credit. The report distinguishes readyForReview from eligible and never
issues a release. A paired model report requires contiguous attempts starting at one per
task. Older unnumbered reports remain readable for diagnostics.

### Frozen inputs

Freeze the supported tasks, model and client profiles, product manifest, rule scope and budgets
before running the candidate. Use an evidence key comprising build, input and expectation digests,
company and catalogue versions, family, variant, storage, caller and attempt. Record the initial
candidate, first displayed proposal, repairs, accepted issue and cold reopen separately. Store
links to observations, deviations, reviewer and measured costs. Keep private material local.

- For each row, report passed / required cases and the missing, failed and stale evidence IDs.
  A row reaches 100% only if its implementation is done, every required deterministic case passes,
  applicable reviews are signed and its predeclared measured targets pass. Empty sets and pending
  approvals remain open. A waiver, duplicate or skipped run earns no pass.
- Overall coverage is accepted rows / 27. Show the numerator and denominator without rounding
  up. All evidence stages also gate final SCHEMA-R, including cross-cutting checks. A failed
  critical case blocks release even if the average improves. A scope change requires review,
  a new baseline and an explicit comparison with the old denominator.
- The [development matrix](#verification-handoff) has 120 identities. The CH suite adds five
  pairs under two sheet configurations. Report these sets separately. A configuration repeat,
  public example, scripted replay or simulated provider never adds a blind task.
- Report the absolute catalogue size, verified variants and missing interfaces separately.
  Complete coverage of the frozen Swiss jobs makes no claim about a manufacturer's entire range.
  Keep the larger 500–1,000 product expansion visible as a separate breadth target. Do not
  prefill it with legacy imports or require it to start verification.

## Measures

- Start the clock at the supplied brief. Stop at independent engineering acceptance. Report elapsed time,
  active review and correction minutes, user interventions, clarification waits, retries, calls, model usage,
  cost per accepted job and desktop resource use separately. Include catalogue preparation for a new family.
- First-pass success means the first proposal shown to the planner needs no substantive correction. Count
  feasible refusals, unresolved feasible tasks and timeouts as misses. Track agent repairs before display
  separately. Report necessary questions and false blocks alongside accepted faults and missing evidence.
- Compare with the same inputs, company standard, reusable parts, model and hardware. Report sample sizes,
  medians, tails and regressions by family. Exclude development examples and near copies from blind inputs.
  Review a matched manual baseline before making productivity or competitor claims.
- For this iteration test at least 20 distinct feasible repeat jobs and 20 distinct feasible unfamiliar
  jobs, balanced over the five families, plus incomplete, conflicting and seeded fault cases. Freeze
  the split and the [reference answers](../reference/schema-norms.md#reproducible-evaluation) before the run.
  Report task and attempt counts plus uncertainty. Repeated attempts are correlated.
- Target at least 95% first-pass on repeat attempts and 90% on feasible unfamiliar attempts on the
  declared primary workflow. Require a median time to independent acceptance of at most 30 minutes
  for repeat attempts, assigning uncompleted attempts infinite time. Require zero accepted seeded
  critical faults on every path. Publish raw rates even when all release criteria are met. Preserve
  [interaction budgets](../archive/tempo.md) and use [release measurements](../README.md#release-measurements)
  for hardware acceptance. Apply the paired comparison below as an additional condition.

For the coding path, capture the script and the first draft before correction, the first displayed
result and the accepted result. Count failed script runs and time spent authoring, running and
reviewing. Include at least one feasible verified completion in every family. Measure calls to the
runner separately from the number of engineering operations inside a batch. An offline script replay
cannot substitute for a coding agent authoring that script. A baseline without a CLI has no CLI
rate. Report it as unavailable and use the matched built-in route as a separate comparison.

Use the [blind evaluation protocol](../benchmarks/2026-12-18_int-offline.md#live-acceptance).
Before comparing builds, separate blind families and near copies from development and retrieval.
Use at least two runs per task and build with the same model, inputs and permitted answers.
Require zero accepted seeded faults, at least one verified feasible completion per family and
no drop in the overall verified completion rate against the paired baseline. Keep unavailable
results explicit. Report results for each family separately.

## Release decision

Report the public engineering baseline separately from a client installation. A company pilot
is optional for the product comparison. Source checks, offline regressions, hardware measurements
and authorised model trials can use the public baseline. A named customer, physical field or
commissioning claim needs evidence from that installation and its responsible reviewers.

Require all 27 [release rows](../README.md#release-table) to pass. Close the schematic scope only when both implementation columns and every required evidence row
except SCHEMA-R itself are accepted for the same candidate. SCHEMA-R is the final independent decision.
Keep editor, desktop agent, coding agent and built-in tool results separate. A successful offline run establishes only the
tested operations. Record live evaluation, workshop review and actual field checks separately.

- Every supported valid case passes after reopen. Each seeded fault fails for its intended reason.
  No protected edit is lost. Repeating the request adds nothing. Exchange losses are reported.
- Check the workshop package in MacSchema, the corrected test revision and both office profiles.
  Include rule coverage, resource measurements and first-pass results against the agreed targets.
- Identify the build, fixture, catalogue, rule and profile revisions, expected and actual outcomes,
  reviewer and limitations. Reuse matching evidence. Rerun affected checks after a change.
- Give a new implementation gap its own row and failing case. Keep the original check open until
  verified. A skipped case, a forced approval or a missing result cannot count as a pass.

## Verification handoff

The [public development matrix](../../kloxy/crates/kxcore/tests/it/listen/reference_jobs.json)
pins five families, four scenarios, three storage contexts and two clients. Its
[coverage check](../../kloxy/crates/kxcore/tests/it/listen/reference_jobs.rs) checks the 120
identities before replay. Only a completed replay counts towards acceptance. Keep independent
and blind inputs outside these public fixtures.

Use [process branches](../../kloxy/crates/kxsdk/src/principle/graph/branches.rs) with
`Document::process_network`. Port identity includes the sheet. Supply observed directed
equipment passages and continuation pairs from the reviewed interfaces separately from expected
steps. Replace an edited sheet and rebind affected observations. Without flow evidence or a
known passage the result stays unresolved. A sensor tap checks membership of the specified net.

The [H01 runs](../../kloxy/crates/kxcore/tests/it/listen/feedback.rs) compare the failed proposal,
repair, saved evidence and cold read. The [workshop checks](../../kloxy/crates/kxcore/tests/it/projekt/gates.rs)
cover altered packages, missing and extra outputs, explicit fallback and a recorded exception.
File integrity alone cannot establish independent engineering correctness.

The form check shows current-sheet print warnings. The workshop manifest includes them for
every issued page. The [PDF test](../../kloxy/crates/kxprint/src/pdf.rs) inspects the emitted
page operators for a rotated reference. Typeface metrics are estimates and visual approval
on the target printer remains separate.

The [physical path check](../../kloxy/crates/kxcore/src/ai/evidence/path.rs) reads named pins
from the reopened project. The [two-sheet replay](../../kloxy/crates/kxcore/src/draw/insert/routes.rs)
checks repeated local tags and reciprocal references. The H01 binding also checks the
station and slot while holding module and channel text constant. The H01 comparison emits a single
KLOXY_H01 JSON record with --nocapture and reads the build identifier from
KLOXY_CANDIDATE. Version 10 binds the SVG and PDF evidence to each review and includes [four list previews for each training copy](../../kloxy/crates/kxcore/tests/it/listen/feedback/training.rs),
checks revisions, row counts and CSV contents, keeps the four development runs and adds separate
[checks on both reopened training drawings](../../kloxy/crates/kxcore/tests/it/listen/feedback/views.rs).
The [school replay](../../kloxy/crates/kxcore/tests/it/listen/feedback/school.rs) records
24 scoped room-schedule observations under `development`. It runs desktop planning and
agent tool calls on native, standalone and linked copies. IFC matching on a standalone
copy requires an explicit project handoff after verifying the saved schedule.
R07 keeps its IFC GUID and cooling exclusion through renumbering to R77. The comparison
checks the binding, quantities and duplicate GUID refusal after cold reopen.
The public IFC input supplies a service zone. Compare individual cooling, heating,
sensor and ventilation membership after reopening, including the excluded room.
Keep actual device quantities and independent zone approval outside this comparison.
The [pump replay](../../kloxy/crates/kxcore/tests/it/listen/feedback/rating.rs)
checks 12 more identities covering missing ratings, changed protection, a retained
manual position and a separate bus profile. The [neighbour replay](../../kloxy/crates/kxcore/tests/it/listen/feedback/neighbour.rs)
checks six more identities. H02 occupies E2 while H01 is assigned to E3. Both review paths
reject the binding and check the corrected H01 assignment again after reopening.
The [comparison](../../kloxy/crates/kxcore/tests/it/listen/feedback/matrix.rs)
binds the observations to their case and build.
The feedback path uses AS1, slot 1 and E0. The checks retain a manual terminal move and inject a
command bridge and missing pin. The list records are previews. No workshop issue is implied.

A further 48 [branch observations](../../kloxy/crates/kxcore/tests/it/listen/feedback/branches.rs)
exercise ventilation and cooling decisions, missing inputs, contradictions and extensions.
The six normal heating runs observe station 1, E2. The 24
[transfer runs](../../kloxy/crates/kxcore/tests/it/listen/feedback/transfer.rs)
install two PLC stations and read three project cables through A1.X1.1 and A2.X1.1
to station 2, E1. The standalone run reopens its drawing before adding a project.
The partial case omits the destination and withholds issue. The conflict case starts on
station 1. The public unseen case builds the cabinets in reverse order. For resolved
destinations a synthetic commissioning return allows an initial archive. A changed
point invalidates it until retest. Compare the corrected issue with the cold protocol.
This checks project cable ends and the PLC assignment separately. Physical continuity
through every drawn pin still needs direct evidence.

Resolved transfers export `Feldanschlüsse.json` from the saved project alongside
the drawn lists. Compare W101 through W103 and both cabinets, E1 assignments,
the two module references, the corrected point and the two rendered sheets
before and after reopening. The separate A2 bus fixture uses the public pump profile. Verify the run and
start registers 30001 and 40001 on address 7. A wired E1 input cannot replace this
check. In the six negative cases, require two cable sections, an unconnected
destination, free inputs on both cards, unchanged protocol and no issue file.
The outcome is a verified refusal. The withheld outputs stay in the report.

The [public drawing fixtures](../../kloxy/crates/kxcore/tests/it/listen/feedback/physical.rs)
supply named native pins separately from the expected paths. Trace the actual
nets, preserve device identities and manual edits, and compare material, terminal
and point rows after a cold read. Compare the state before creating the KXP of a
standalone drawing and again after handover. The heating control evaluates a
five-second continuous feedback mismatch in the project model. It gives no
commissioning or live controller credit.

For the public control fixtures, key the plant function as the plant code,
a hyphen and the obligation name. Require a current passed test and sourced
clauses bound to the same point. For operating modes the expected state must
match the declared value. For stage order the value names the three command
points in order, separated by spaces. The last command depends on the other
two. Compare the recorded order literally. For demand source the value names
the separate dependency. These conventions only identify evidence in the test
profile. They do not establish an approved sequence for an installation.

Only a complete, independently reviewed `NORM-1a` result can supplement the
native observations. Freeze the exact clause and rule metadata, including
jurisdiction, edition, amendment, method, scope, severity, object and distinct
positive and negative controls. Use the preset as profile, the native revision
and the check field as scope. Match every applicable entry to a verified
observation. A missing, duplicated or stale match leaves the clause open.
The native script result cannot supply this review or authorise issue.

Each development row retains the expected roles, source request, caller and four stages.
The [assessment](../../kloxy/crates/kxcore/tests/it/listen/feedback/score.rs)
lists observations, missing checks and failures. `developmentCounts` partitions all 120 IDs
into passed, partial, failed and unrun. The runner rejects failed or unrun cases,
duplicates, substituted observations, stale bindings and changed expectations.
A partial result fails the development gate. Synthetic fault
controls and public unseen cases have no independent review weight.

The ten Swiss examples remain separate. Each has a required inventory of rule, field and
object identities. The runner checks observations, status, severity, source and revision
and compares the report with the original in-memory capture. Print warnings and missing
clauses still block issue. On the 500-sheet copy the runner cancels a native batch after
rename, compares the source files and revision, then checks one loaded sheet, one write
and cold reopen.
Set `KLOXY_COMPARISON_REPORT` to a new JSON path for a machine-readable copy. A passing
comparison can report failed checks. Only the separate release process can grant approval.

### External Windows workflow

Use a dedicated Windows session with no Kloxy process running. Run
[desktop-access.ps1](../../kloxy/tools/desktop-access.ps1) with `-Exe` and `-Cli` pointing to
the packaged application and the CLI. Use `-Preset h01-ch` and repeat with
`-Preset h01-compact -BrowserLanguage en-US -DisplayScale 1.25`. These are WebView
requests. Record the host culture separately. Each run creates a disposable profile,
changes a training copy and writes `access.json` in the output directory.
The probe uses UI Automation and keyboard events, rejects a wrong window and stale focus,
checks sheet activation, catalog search, cancellation, deferral, zoom and selection,
then closes and reopens the application to inspect the saved decision.
Use F6 and Shift+F6 to move between visible work areas. The selection inspector
lists up to 16 objects and 16 connections, with at most four sheet references per connection.
The inspection-only option omits edits. A failed run retains a bounded redacted control tree.

Repair can insert an explicitly requested, unambiguous symbol at its approved position
or reposition an unwired group. An article correction requires the reviewed type and
the matching equipment, plant and script in the current generation. A cross-sheet correction
can move only the local endpoint of a proposed wire to an unoccupied pin. The [rated pump replay](../../kloxy/crates/kxcore/tests/it/listen/engineering_sheets.rs)
compares the restored article with a clean generation and rejects a manual change. The two-sheet
case saves the corrected conductor and verifies the remote sheet on reopen. The combined
desktop workflow remains a separate acceptance step.
### Workshop output and visual comparisons

`Workspace::preview_workshop` projects the open revision without publishing it.
The preview includes sheet references, list row sources and print warnings. Format 5
adds `Aenderungen.json` and a BACnet point inventory. The verifier reconciles assigned
and unresolved EDE rows separately against object IDs, keys, device and object instances,
types and descriptions. An overridden release retains its exception status.

`reviewed_overview` and `reviewed_image` take the host-selected objects on a saved task
revision. Only selected geometry contributes to scoped print warnings. Compare the same
page, area and objects across distinct revisions with `Image::compare`. The pair binds
the SVG and PDF digests. Check connectivity against the drawing graph independently.

The [registry replay](../../kloxy/crates/kxadapter/tests/it/adapter/registry.rs) round-trips a sheet
renumbering through both adapters and checks the original bytes. Imports stage a complete native
folder before publication. The workshop manifest records the plant scope from format 3. Older
packages remain readable but cannot qualify as verified recovery candidates.

The remaining comparisons require the approved NORM profile and the independent project model.
The H01 record includes input digests, tool sizes, observed sheet reads and the development
identities still unexecuted. Keep the complete release decision open until the five editable
drawings and independent expectations have run through the desktop and agent workflows.

## Catalogue and planning handoff

The [catalogue interface](../../kloxy/crates/kxcatalog/src/equipment.rs) belongs to a plant type's
aggregate. The catalogue editor accepts the interface as JSON and checks it before saving. Leave
it absent for legacy records. A released type, article and typical must resolve at their stated
versions. The project stores the reviewed mapping. A replacement requires review before reuse.
Use the [planning tests](../../kloxy/crates/kxproject/tests/it/project/planning.rs) for a complete
synthetic fan example, version change and repeat promotion. For equipment import, use Pumpe,
Ventil, Ventilator, Klappe, Fühler or Raumgerät. Sensor remains a room property. Power without
a suffix means kW. Explicit W and kW stay with their citations.

The planning panel offers read-only comparisons. The agent can send the same JSON envelope
with `kind` and `data` in the planning tool's `study` string. Supply reviewed inputs on each call.
Review names and source references are declarations supplied by the planner. They do not
authenticate a reviewer. These reports do not commit orders or replace project records.

- [Room profiles](../../kloxy/crates/kxproject/src/planning/rooms.rs) specify equipment quantities,
  point counts, optional minutes and costs in cents per group. Compare one group per assigned
  room with one per unambiguous zone. The school fixture has 24 assigned rooms, one exception,
  23 cooled rooms and 69 individual points at three per group. In one shared zone the same
  profile gives three points. With five minutes per group the difference is minus 110 minutes.
  Prices remain unknown. These numbers are fixture assumptions.
- [Selections](../../kloxy/crates/kxproject/src/planning/selection.rs) use confirmed project power
  and reviewed numeric inputs with explicit units. Each matching row must cover the full input
  set. Both bounds are inclusive. Overlaps require resolution. Pump inputs include flow and
  head, valves need flow and pressure_drop, electrical choices require voltage, and cable
  additionally requires current and length. Compare against generated articles where available.
- [Station profiles](../../kloxy/crates/kxplc/src/capacity.rs) specify installed totals, reserves,
  channel costs, candidate cards by slot and bus nodes by device. Card inputs are article,
  width_mm and supply_ma. Nodes also require address and terminals. The report compares added
  parts and remaining demand for the same candidate station with wired and bus connections.
- [Functional clauses](../../kloxy/crates/kxproject/src/feedback.rs) link source text to project
  signals. A commissioning definition covers the referenced signals and delay. A changed
  definition needs a fresh test. Text and linked signals cannot prove controller behaviour.
