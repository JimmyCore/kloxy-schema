# Schema implementation checks

Pick a step from the [work plan](../plans/checked-draft.md#next-iteration). Read the matching
checks below. Keep status and ownership in the plan. Use the [testing guide](testing.md)
for commands and the [SDK guide](../reference/engineering-sdk.md) for runnable examples.

[Recovery](#step-1) · [CLI and products](#step-2) · [Templates](#step-3) ·
[Generation](#step-4) · [Desktop](#step-5) · [Delivery](#step-6)

## First project

Start the [manifest regression](../../kloxy/crates/kxcli/tests/it/manifest.rs) in step 1.
Use the same partial H01 input for both paths. Complete the drawing assertions in step 4.
Run the case again on the installed application in step 6.

1. Start in an empty output root. Discover the installed capabilities. Initialise a native school
   project with the [CH profile](../reference/schema-norms.md#company-test-standard). Read the
   German heating brief and write [a small script](../reference/sdk-contract.md#script-example).
2. Leave pump power and valve actuation open. Verify the planning run leaves the starter sheet empty.
   Request a preview of both views explicitly. The affected selection is
   incomplete. Show the source and the one decision that unblocks it. No invented product,
   protective device, feedback contact or verified verdict.
3. Supply the reviewed input variant. Change a script input. Verify the affected set and new values while preserving existing IDs.
   Reject a bundled preset substituted for the script. Generate an editable principle and electrical
   drawing on a private revision. Trace the run indication from the contact through terminals
   to the expected I/O point. Compare findings, images, lists and changed IDs after a cold reopen.
4. Inject a command echo in place of feedback. Require a failing test with the right endpoint.
   Correct the script using the approved evidence, rerun and preserve a manual terminal move.
   An unchanged repeat produces no new objects or edits. A lost response causes no duplicate write.
5. Reopen in Studio, review the exact diff and test decline, accept, undo and redo. Repeat on a
   saved retrofit with a concurrent manual change. The original stays intact until review.
6. Hand over a [native copy](../reference/engineering-sdk.md#script-independent-handover).
   Reopen it without the job or scripts. Edit the same kinds of objects as in a hand-drawn
   project, save, reopen and let a fresh agent inspect the changed project from its native data.

Build from the [shared project model](../reference/architecture.md#native-project-ownership).
Keep independent expectations outside generation. Check the inventory, [script types](../reference/kloxy.d.ts)
and [KXS schema](../reference/kxs.schema.json) after merging changes to their inputs.
Exercise `the_type_file_follows_the_registers` and `the_schema_file_follows_the_types`
including the `2-10V` choice. Capture the first displayed result before repair.

## Step 1

**Recover a project.** Keep the [review pipe](../reference/engineering-sdk.md#approve-or-discard-a-running-manifest)
and optional native history. Terminate the test worker during staging and again during publication.
Recover either the old revision or the entire approved new one. Copy outside the job
directory, remove the disposable source, then [edit the copy](../../kloxy/crates/kxcli/tests/it/native.rs)
with undo, redo, save and cold reopen.

### SCHEMA-23

**Enforce one transaction across SDK, tools and scripts.**
Structured heating calls and QuickJS share a host transaction with per-call permission checks and
cancellation. After SCHEMA-22 test typed operations, structured calls, bounded QuickJS scripts and
allowed desktop commands on the same task and revision. Resolve permissions per nested call
including generic dispatch. Preview a batch on a private copy. Reject invalid IDs, stale approval,
revoked rights, out-of-scope reads and file or network effects. Cancel, exhaust limits and inject
failure mid-batch without live changes. Apply once with planner approval, audit, undo, redo and
reopen across adapters.

### SCHEMA-44

**Isolate external scripts and their effects.**
After SCHEMA-23 and SCHEMA-36 implement the [job
boundaries](../reference/sdk-contract.md#revision-and-permission-boundaries) in the shared host
and restricted worker. Validate the exact import graph before execution. Bound time, memory,
output, tools and cancellation. Deny undeclared files, escaping links, network, shell, automatic
triggers and privilege expansion. Instrument KXP immediate saves, companion files, linked originals
and caches. Prove no live writes on error, interrupted execution, forged scope, rights revocation
or a hostile project.

### SCHEMA-37

**Manage complete project jobs without a window.**
Start from [workspace creation](../../kloxy/crates/kxcore/src/plant/pages.rs) and SCHEMA-19.
Integrate SCHEMA-22 and SCHEMA-23 for the approved operations. Initialise a native project with a
pinned profile. Expose project metadata, history and drawing membership to typed scripts. The
native host stages membership changes by stable ID and publishes a separate KXP/KXS copy. Native
scripts attach a host-selected standalone drawing, rename and detach by ID with session undo and
redo. Only private archives carry recoverable KXP and KXS history.
Verify ordinary copies exclude superseded content and exercise the 1A transaction across both modes. Preserve standalone files. Stage existing projects through adapters. Validate
manifests, relative paths, source revisions, collision handling, move, copy, restore and
interrupted work. Show that a planner can reopen the result without the script.

### SCHEMA-46

**Exchange standalone and linked projects.**
Extend SCHEMA-19 and SCHEMA-37 at the format registry. Offer native open, conversion and explicit
exchange export. Show the supported operations and object-level losses before writing. Preserve
unchanged bytes and unknown content where the adapter promises preservation. Keep originals
untouched on refusal or failure. Detect a moved link and a simultaneous external edit. Compare,
relink or decline without silently replacing a newer file. Exercise standalone and linked EWF,
native KXS and the test adapter with the same edit, interruption and cold reopen. Reserve the
independent MacSchema check for DELIVERY-3.

## Step 2

**Run jobs and select products.** Verify the shared order-code search on the integrated build.
Test conflicting codes in both orders. Replay malformed, truncated and duplicate calls through
the [provider adapters](../../kloxy/crates/kxai/tests/transport.rs) without dispatching a partial batch.
Use one scope and saved revision for both clients.

### SCHEMA-38

**Ship a local command line for project jobs.**
Use SCHEMA-22 and package the [CLI](../reference/engineering-sdk.md#local-workflow), versioned
declarations, examples and offline type checker. Integrate SCHEMA-36 and SCHEMA-37. Native open and
copy with optional drawing rename use ProjectDraft. Enable script execution only through SCHEMA-44.
Support explicit project selection, [manifest builds](../reference/engineering-sdk.md#multi-file-windows-heating-jobs), previews, draft
runs, resume, machine-readable output, help, interruption and documented exit codes. Exercise the
installed binary and paths containing spaces or non-ASCII characters with no developer environment.
Register later capabilities as they land. Exercise every [job operation](../reference/sdk-contract.md#job-operations)
through discovery, typed input, help and machine errors. Cover preview, test, validate, render,
diff, resume, discard and restore with the owning packages. Check previous-client compatibility
and refuse unsupported versions. SCHEMA-45 runs the complete contract on the installed build.

### SCHEMA-24

**Bound agent context and verify provider compatibility.**
After SCHEMA-22 connect [context](../../kloxy/crates/kxcore/src/ai/context.rs) to revisioned
object, connection, source, example and decision queries. Provide a compact overview, paged details
and changed objects only. Compare fresh and cached results on 500 sheets. Declare model
capabilities for structured calls, images and streaming. Replay recorded synthetic replies for each
supported provider, including partial calls, invalid units, retries, cancellation, timeouts,
poisoned source text and unavailable capabilities. No implicit provider switch or duplicate edit.

### SCHEMA-47

**Turn briefs and source documents into project decisions.**
Use SCHEMA-3, SCHEMA-23 and SCHEMA-24. Accept a German request, an authorised PDF and a room
schedule through the same typed proposal as manual entry. Keep source revision, page or row,
original units and edited values. Treat document text as data. Show unsupported pages and
conflicting claims. Group questions by blocked output and let the user defer or exclude a choice.
Preview quantities, alternatives, capacity and affected sheets before promoting a reviewed option.
Persist the decision in KXP. Reimport the school schedule with four matched rooms and one
renumbering. Keep 24 rooms, 23 cooling demands and the protected exception. Verify the three-plant
PDF task, changed rating, unknown pump power and missing valve signal after reopen.

### SCHEMA-30

**Search the reviewed catalogue in engineering language.**
After SCHEMA-29 share one indexed query across desktop and agent. Test order codes, aliases, German
abbreviations, units, typos and the [actuator
request](../reference/schema-norms.md#product-selection-case). Explain ranking, conflicts, gaps and
one useful clarification. Return alternatives without binding on ambiguity. Require exact match or
explicit refusal on the frozen queries. Distinguish verified products from legacy guesses. Measure
warm and cold queries offline.

### SCHEMA-48

**Author company and personal symbol libraries.**
Use the shared equipment type and port identities from SCHEMA-2. Ship a default tree and support
creating, naming, moving, copying and removing personal folders. Keep source, licence, version,
equipment class, representation and user grouping distinct. Create a local symbol with named ports
and a preview. Reference it from several folders. Bind one motor to two compatible graphics via
SCHEMA-31 and reject a visually similar incompatible one. Moving a folder or removing a shortcut
must preserve placed devices. Reopen on a second machine with a missing optional library. Preserve
the pinned drawing and explain any unavailable replacements.

### SCHEMA-31

**Bind products to compatible graphics and typicals.**
After SCHEMA-29 extend [article resolution](../../kloxy/crates/kxcore/src/docs/articles.rs), symbol
classes and typicals. Match function, view, verified port/pin map, signal span, direction and
supply. Electrical preview resolves named pins on the selected sheet against the exact version and
function. ProjectDraft pins reviewed sources and checks electrical and linked principle placements
after reopening a native copy. Resolve alternatives across source, personal and company views.
Eliminate first-match selection for unresolved groups. Test two motor drawings for one device, a
distinct actuator, swapped Y/U, absent pin, different bus variant, stale source and equal-looking
incompatible symbol. Recheck electrical and principle views after reopen.

## Step 3

**Bind templates and outputs.** Freeze the reviewed product list before scoring. Deliver H01 first, then all five families in
Standard and Compact. Compare named objects after rollback and reopening offline. Use the
[engineering checks](../reference/schema-verification.md#verification-handoff) for independent observations.

### SCHEMA-32

**Deliver the reviewed product pack and manage updates.**
After SCHEMA-30 and SCHEMA-31 import the SCHEMA-DATA manifest incrementally. Supply a versioned
local pack, original symbol and typical links, provenance, customer overrides and offline search.
Pin projects to a revision. Diff a changed data sheet, withdrawn product, substitute and
conflicting company override before migration. Revalidate dependent points, terminals, lists and
drawings. Test rollback, offline reopen, missing files and identical reimport. Report every
uncovered role.

### SCHEMA-21

**Ship editable Swiss starter templates.**
Start from the [public briefs and sheet presets](../reference/schema-norms.md#start-a-project).
Load the [company test standard](../reference/schema-norms.md#company-test-standard). Use existing
KXS drawings, catalogue bindings and profile selection. Supply exact range handling and the first
H01 pair early to SCHEMA-29 and SCHEMA-20. H01 is available as a private desktop copy with linked
principle and electrical sheets, independent run indication and a manual edit replay test. All five
training copies include process and field views in both presets. Complete the reviewed catalogue
links and conflict comparison. Preserve exact source ranges through planning, including the [2–10 V
case](../reference/schema-norms.md#from-brief-to-drawing). Offer a copy for local changes, show
conflicts and keep older projects pinned. Integrate SCHEMA-9, SCHEMA-10 and SCHEMA-12. Verify both
presets, reopen, an unsupported interface and a repeat without duplicate objects.

### SCHEMA-49

**Edit and version company rules and templates.**
Build on SCHEMA-21 and SCHEMA-32. Copy the CH baseline into a company profile. Edit naming,
sheet settings, defaults, typicals and approved rule overrides without changing the distributed
baseline. Show the effective source and version, lock, permitted exception and affected objects.
Compare the same project in Standard and Compact. Preview an upgrade, reject a forbidden override,
apply an allowed change once and restore the previous version. An unrelated project stays pinned.
Test profile export and import in a fresh configuration before DELIVERY-7.

### SCHEMA-26

**Give agents revisioned visual evidence.**
After SCHEMA-24 reuse the editor and print renderers for an overview and bounded crops with page,
object IDs, scale, revision and before/after links. Mask unrelated content before disclosure. Test
clipped labels, wrong junction dots, occlusion, stale crops, adjacent confidential objects and
unavailable images. Reconcile visual observations with geometry and connectivity. Never infer
electrical continuity or approve issue from pixels. Measure render time, bytes and cancellation.

### SCHEMA-18

**Generate and reconcile every workshop output.**
After SCHEMA-11 through SCHEMA-14 generate the supported issue package from one approved revision.
Preview the pages and lists. Block stale or incomplete issue, retain the previous issue and
publish the corrected revision with its change record. Independently compare drawing PDF, cabinet,
materials, cables, terminals, I/O, registers, EDE, function descriptions, test records and revision
changes. Trace each supported row to a source and revision. Flag missing, stale, extra and
unverified outputs. Exercise the approved NORM profile, a legitimate recorded exception and an
invalid forced issue. A bypass never earns a verified result. Reimport the EDE and trace an
as-built correction from the changed point to its terminal, drawing and replacement list.

## Step 4

**Generate and check both drawings.** Use the [starter placement and wiring](../../kloxy/crates/kxcore/src/plant/jobs/starter/examples.rs)
from [jobs](../../kloxy/crates/kxcore/src/plant/jobs.rs) with resolved assemblies.
Run the [first project](#first-project) and every [control case](../reference/schema-norms.md#control-and-drawing-cases).
Trace `H01.PU001.R01` through the terminal to E0. Verify the returned point, device,
port and sheet IDs. Keep one altered terminal protected. An SDK spelling fix alone cannot
pass the engineering repair test.

### SCHEMA-40

**Expose the engineering context to scripts and CLI.**
Private H01 and native KXP scripts share revision-bound planning queries and the desktop channel
tracer. Use SCHEMA-24 and SCHEMA-36 to project the [scoped graph](../reference/sdk-contract.md#query-design) into overview, resolve, trace,
search, explain, readiness and impact queries. Include versions, units, provenance, missing edges,
conflicting sources and changed objects. Accept stable references across renames and reject
ambiguous tags. Demonstrate one grouped question, exact versus approximate products, independent
feedback and a 500-sheet incremental query. Prove permission filtering and parity with the built-in
agent on identical scope.

### SCHEMA-25

**Check the company standard and control evidence independently.**
Use the [CH cases](../reference/schema-norms.md#control-and-drawing-cases) and SCHEMA-11, 13 and
18. Resolve rule, applicability, source, revision, severity and observed object or endpoint.
Distinguish company policy, manufacturer limits and reviewed clauses. Compare process, control,
I/O, wiring, printed output and handover after reopen. Exercise each valid case, missing evidence
and a single targeted fault. An unavailable check stays visible and blocks the affected verified
claim. Add the SCHEMA-21 drawings when available.

### SCHEMA-33

**Ship regulation and control examples with both drawing sets.**
After SCHEMA-21 and SCHEMA-31 bind the [control
cases](../reference/schema-norms.md#control-and-drawing-cases) to functional descriptions, plant
points, actual paths and test records in both profiles. Expose the company profile, source, locks,
proposal, missing sequence and affected contracts. Demonstrate a changed control clause, device
substitution and wired-to-bus change. Preserve local overrides and keep text-only evidence
unverified. Reuse SCHEMA-25 findings.

### SCHEMA-39

**Expose high-level plant and drawing operations.**
After SCHEMA-36 and SCHEMA-37 compose existing planning and generation APIs behind the [typed
script example](../reference/sdk-contract.md#script-example). H01 supports a typed assembly
preview from the bound brief. Native scripts stage planning additions and proposed facts in
batches. Complete with SCHEMA-21, SCHEMA-31 and SCHEMA-33 across all five families. Cover rooms,
equipment, alternatives, exact products, point functions, I/O, principles and electrical sheets in
batches. Support explicit fine edits by scoped ID and named port. Test key reuse, partial input,
missing choices and protected work. No coordinate scripting required for standard assemblies.

### SCHEMA-41

**Provide engineering assertions and a repair loop.**
After SCHEMA-25, SCHEMA-36 and SCHEMA-38 run typed local tests for requirements, topology, physical
continuity, I/O, layout and issued data. Compare against frozen expectations outside script
control. Report [actionable failures](../reference/sdk-contract.md#machine-results-and-repair)
with field paths, object IDs, revisions and sources. Add bounded repairs for supported findings.
Test a correct refusal, false pass, empty suite, changed requirement, repeated fault, budget stop
and stale repair. Revalidate neighbours and cold results.

### SCHEMA-50

**Run a whole project request in the built-in agent.**
Compose SCHEMA-24, SCHEMA-39 through SCHEMA-41 and SCHEMA-47 into the planner conversation.
Resolve scope and revision, retrieve only relevant authorised examples and facts, explain the
proposed sequence and collect blocking choices together. Preview both views, checks and changes on
a private revision. Record the initial result before automatic repair. Bound retries, time and
context. Stop on ambiguity, repeated failures, revoked rights or unavailable tools. Offer decline,
resume or a fresh comparison after a manual edit. Only the planner can approve the exact change.
Run H01 and a changed L01 without a prepared script. Compare against independent expectations.
Prove an unapproved example, another project's data and hidden answers never enter retrieval.

## Step 5

**Edit and test in Windows.** Expose selection ID, revision, allowed actions, focus and comparison controls before
running the [Windows driver](../../kloxy/tools/desktop-access.ps1). Cancel a route with
Escape, start another wire and inject a late result from the first route. Neither wire may
change. Choose a channel from the box menu and verify its point and list row after undo,
redo and reopen.

### SCHEMA-34

**Expose the planner workflow to desktop agents.**
After SCHEMA-17 add stable accessible roles, names, automation IDs, focus order and keyboard
commands to the explorer, decisions, catalogue, drawing selection, comparison and findings. Provide
a bounded, synchronised object and connection inspector for the canvas. Announce selection,
revision, busy state, errors and allowed actions. Reuse normal desktop commands and permissions.
Expose no hidden objects or privileged automation endpoints. Test keyboard-only work and changed
zoom with SCHEMA-27.

### SCHEMA-35

**Close the manual editing and retrofit workflow.**
Use SCHEMA-14, SCHEMA-17, SCHEMA-31 and SCHEMA-34. Complete keyboard and pointer journeys for
symbol editing, folder changes, placement, pins, wire routing, cross-sheet references, renumber,
copy, conflict resolution and protected edits. Exercise an unsaved edit during a proposal, save
failure, recovery, undo, redo and reopening through KXS, KXP and EWF. Render only affected sheets.
Verify active selection, no lost work, matching lists and bounded memory on dense projects.

### SCHEMA-27

**Exercise the real Windows application from outside.**
Start after SCHEMA-17 and complete with SCHEMA-34. Drive a packaged build in an isolated user
session through Windows UI Automation and keyboard input. Cover open copy, select, inspect, query
product, propose, compare both sheets, defer, cancel, resume and inspect a reopened result. Record
the accessible tree, focus and redacted evidence on failure. Test DPI, language, wrong window,
stale selection, blocked approval and cancellation. Avoid internal IPC and coordinate-only
assertions.

### SCHEMA-51

**Compare native results across authoring paths.**
After SCHEMA-35, SCHEMA-39 and SCHEMA-50 make the same reviewed change by hand, with the built-in
agent and with a self-contained SDK job. Check the visible desktop path with SCHEMA-27 up to review.
Hand over ordinary KXP/KXS copies outside the job, remove disposable scripts and disconnect the
provider. Reopen each copy, move a terminal, add a wire, undo, redo, save and reopen. Compare native
object types, device roles, named pins, connectivity, editable geometry, lists and printed result.
Match independent creations by engineering role. Require stable IDs within each project. Allow
documented provenance and layout differences only where the profile permits them.

### SCHEMA-20

**Automate the complete release comparison.**
Extend SCHEMA-1 alongside development. Finish after SCHEMA-2 through SCHEMA-19, SCHEMA-21 and
DRAFT-8. Drive the desktop and built-in agent operations on copies through production entry points.
Compare expected, first displayed, repaired, saved and reopened results. Include cancellation,
bounded reads on 500 sheets and injected missing evidence. Emit one report linking independent
findings, costs where available and the original matrix outcomes. Preserve unresolved fields for
SCHEMA-28. Execute each [development identity](../reference/schema-verification.md#verification-handoff)
across five families, four scenarios, three storage contexts and two callers. Replace each pending
entry only with its actual observation. Run the ten CH sets separately. Reject a skipped case,
stale report, empty comparison or false success. Keep the authored SDK results separate.

## Step 6

**Regenerate and verify delivery.** Deliver the review bundle and three-way comparison before testing the installed runner.
Move one terminal, change a specification, decline the change, accept a fresh proposal
and repeat after restart. Check the two Studio substitutes. Ingest [CLI records](../../kloxy/crates/kxcli/tests/it/transcript.rs)
and independent evidence. Finish SCHEMA-45 before SCHEMA-28. A clean binary copy alone
does not exercise an installer upgrade.

### SCHEMA-42

**Deliver reviewable visual and engineering artifacts.**
After SCHEMA-18, SCHEMA-26 and SCHEMA-38 expose render, inspect and diff results for an explicit
private revision. Bind page regions, finding IDs, schematic objects, list rows and print evidence.
Test a rotated sheet, missing font, clipped text, stale image, changed pin and unchanged neighbour.
Export bounded previews and a portable draft review bundle. Verify that no final issue, external
transfer or hidden sheet disclosure occurs.

### SCHEMA-43

**Regenerate a project across module boundaries.**
Extend SCHEMA-14, SCHEMA-23, SCHEMA-37 and SCHEMA-39. Native script copies check the reviewed
preview against the executed script and staged KXP. Track script keys, authored overrides,
dependency digests, template versions and generated origins. Compute the three-way diff, publish
recoverable draft revisions and support one reviewed apply, undo and redo. Exercise concurrent
owners, duplicate requests, cancellation, deleted parts, no-op reruns and restart. Run [Studio
contract tests](../reference/sdk-contract.md#studio-extension-boundary) with two substitutes.
Preserve unknown module data and reject partial publication across modules.

### SCHEMA-52

**Deliver the Windows installation and upgrade path.**
Prepare a test package for SCHEMA-27. Finish with SCHEMA-38 and SCHEMA-43. Deliver a versioned
Windows distribution containing Studio, CLI, worker, declarations, examples, approved data,
templates and offline help. Check component compatibility and package integrity before activation.
On a clean standard account exercise first launch, paths with spaces, offline use, upgrade from
the previous supported version, migration preview, interruption, rollback and reinstall.
Keep user libraries, projects, settings and history recoverable. Reject a mismatched worker
before running a job. Give the resulting package identity to SCHEMA-45.

### SCHEMA-45

**Automate the installed coding agent workflow.**
Start the [first project](#first-project) with SCHEMA-38 and the H01 operations. Complete after
SCHEMA-36 through SCHEMA-44 and SCHEMA-52. Drive the packaged CLI from an independent process with only
documented commands, generated types and permitted inputs. Test blank start, saved retrofit,
editing a script, failure and correction, cold reopen in Studio, rollback, repeated run, version
upgrade and offline reinstall. Emit machine-readable results for SCHEMA-28. Keep scripted replay,
human review and actual agent trials distinct.

### SCHEMA-53

**Keep large projects responsive on office hardware.**
Profile SCHEMA-24, SCHEMA-26, SCHEMA-35 and SCHEMA-43 from the first H01 run. Use PERF-1 to
set the [office budgets](../reference/schematic-integration.md#office-measurements) before tuning.
Instrument sheet reads, dirty regions, rewrites, cache size, queue depth and child processes.
Remove idle redraws, cancel obsolete jobs and bound caches. Batch room work and recompute only
affected dependencies. Compare cold and warm output on 500 sheets with a full rebuild. Include
an edit burst, repeat undo, linked EWF, cancellation and restart. Fix overruns and retain a
regression per cause. Reserve the independent machine run for PERF-2 through PERF-6 and SCHEMA-CLI-P.

### SCHEMA-54

**Capture and compare independent agent attempts.**
Instrument SCHEMA-20, SCHEMA-45 and SCHEMA-50 at the caller boundary. Keep the answer key
outside the agent session. Record task, build, path, model, tool and profile versions, attempt,
initial draft, first displayed result, corrections, final verdict, usage, elapsed time and failures.
Redact private content. Compare paired builds by family with the [scoring rules](../reference/schema-verification.md#measures).
Exercise correct abstention, unnecessary refusal, timeout, a repaired first miss and an accepted
critical fault using offline fixtures. Reject duplicate attempts and leakage from retrieval.
Send misses back to the owning feature with a separate public regression. Reserve fresh unseen
cases for the next comparison. A recorded replay never supplies a live result.

### SCHEMA-28

**Calculate release coverage and prevent false passes.**
Extend SCHEMA-20 after SCHEMA-22 through SCHEMA-27 and SCHEMA-29 through SCHEMA-54. Implement the
[release calculation](../reference/schema-verification.md#release-calculation) in the existing
comparison report. Record expected and executed identities, evidence links, revision, path,
performance and model metrics. Inject a missing profile, stale render, duplicate run, empty product
role, unreviewed clause and a skipped or failed trial. Verify the affected row stays open. The
calculation runs with incomplete evidence before the first acceptance run.

Connect [the scorer](../../kloxy/crates/kxcore/tests/it/listen/release.rs) to actual observations
from the runners and reviewers. Keep an empty run at zero. Match each case to the frozen candidate
and validate evidence links. Reject unknown or duplicate IDs and missing package mappings.
Keep the immutable test definition separate from changing progress and signatures. A status update
alone must neither invalidate matching observations nor prove a pass. Changing a requirement,
input or build must invalidate affected evidence. Demonstrate the transition from a missing result
to 27 accepted areas with sign-off pending, then a separately recorded SCHEMA-R. Use synthetic
records for this test only. Never let an agent or the reporter sign its own results.
