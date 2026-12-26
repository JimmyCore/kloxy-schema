# Engineering agent project

**Goal.** Let a planner describe a building service in ordinary language. Kloxy finds what
the project already establishes, develops a defensible solution, asks only for decisions
that affect the result and returns editable, checked proposals. The planner controls issue.

This is the design and implementation guide for the built-in assistant and coding agents.
Use the [EAG register](../README.md#engineering-agent) for package status. Implementation
starts at [EAG-01](#eag-01). Independent reviewers start at [EAG-A01](#eag-a01)
and record the final agent decision under [EAG-R](#eag-r). The
[architecture](architecture.md#ownership-and-boundaries) defines module boundaries.
The [skill prototype](../guides/kloxy-schematic-planning/SKILL.md) gives a coding agent
the dialogue instructions. It is a reference for integration, with no runtime authority.

[Planner experience](#planner-experience) · [Decisions](#decision-policy) · [Engineering checks](#engineering-checks) · [Software design](#software-design) · [Iterations](#implementation-iterations) · [Independent acceptance](#evaluation) · [Decision record](#decision-record)

## Planner experience

Start from the planner's goal. “Zeichne mir eine Heizung” can describe heat generation,
distribution, a heating coil in a ventilation system or room control. Even a completely
empty sheet says little about the rest of the project. Resolve the current selection,
accessible project, revision and existing work before deciding what to ask.

| Starting point | First useful response or action |
|---|---|
| “Zeichne mir ein Schema.” No context | “Was soll das Schema zeigen? Du kannst die Anlage, die Räume oder einfach das gewünschte Verhalten beschreiben.” Offer heating, cooling, ventilation, room automation and combinations as examples. |
| “Zeichne mir eine Heizung.” Empty project | “Ich würde mit einem Prinzipschema beginnen. Geht es um die Wärmeerzeugung, die Verteilung auf Heizkreise oder die Regelung einzelner Räume?” Do not place a typical. |
| Existing groups with no clear selection | “Ich finde H01 für die Halle und H02 für die Büros. Soll ich eine davon ergänzen oder eine neue Gruppe planen?” Use actual names and served areas only. |
| Selected group, confirmed path, principle requested | Reuse its devices and prepare a principle preview where supported. Do not ask for motor power to describe the water path. |
| Exact product already assigned | Inspect the installed or specified variant, its evidence and the relevant connections. Preserve it unless a change is requested. |
| A source disagrees with an existing device | Show both source locations and the consequence. “Die Anlagenliste nennt Bus, der Anschlussplan Einzelkontakte. Welche Ausführung gilt für diese Pumpe?” Hold that binding and continue independent work. |
| “Verschiebe die Beschriftung von PU001.” | Resolve the selected label and use the local edit checks. A purely graphical change needs no plant interview. |

### One conversation through H01

The following is a synthetic walkthrough. Each turn adds evidence. No example supplies
a default for a real project.

1. **Planner** “Die Verteilung. Eine gemischte Heizgruppe für die Schulzimmer. Mach Prinzip und Elektro.”
   **Agent** Reconcile existing equipment, served rooms, medium and available documents.
   Present a proposed circuit and control intent. Identify the outstanding choices for each view.
2. **Planner** “Wasser, Heizkreis wie im Funktionsbeschrieb. Die Pumpe kannst du auswählen.”
   **Agent** Retrieve the cited description and look for the design duty. If it is missing,
   ask “Welcher Volumenstrom und welche Förderhöhe sind am Auslegungspunkt vorgesehen?
   Die Rohrnetzberechnung genügt mir auch.” The selection is already delegated.
3. **Planner** “Die Berechnung kommt später.”
   **Agent** Mark the choice deferred. Show the supported principle scope and a provisional
   list of functions. Keep pump selection, dependent electrical design and issue open.
   When drawing is unavailable, say which prerequisite prevents it and show a textual
   concept. Keep the electrical request pending.
4. **Planner** Supplies the calculation, device evidence and approved sequence.
   **Agent** Reconcile changed facts, compare compatible variants and explain the recommendation.
   Show what would change across the drawings, I/O and lists. Submit the exact proposal for review.
5. **Planner** Moves a terminal during review.
   **Agent** Discard stale results, reread the affected connections and preserve the hand edit.
   Offer a fresh comparison. After authorised adoption, reopen and verify the saved revision.

Show the same decision in chat and the editor. A useful decision card identifies the object,
what is established, the disputed or missing fact, sources, available choices, a justified
recommendation, what each choice changes and what can proceed now. Offer an alternative,
a source attachment, deferral and an applicable exclusion. Allow correction and cancellation.
A resumed task should lead with what changed since the last review.

## Decision policy

| Evidence or intent | Agent action | Host responsibility |
|---|---|---|
| Confirmed fact in scope | Reuse it without asking again. | Check stable identity, source revision, locks and applicability. |
| Approved rule with complete inputs | Derive a value and explain the method. | Reproduce it with typed inputs, units and the rule version. Invalidate on dependency change. |
| Company default or comparable assembly | Offer it as a candidate and explain the fit. | Distinguish a binding rule from a preference. Preserve explicit unknowns and local overrides. |
| Several feasible designs | Compare alternatives by supported criteria such as compatibility, channel use, cost or maintenance. Recommend one when the evidence permits. | Reject hard incompatibilities before ranking. Expose missing evidence and ties. |
| Delegated choice | Do the engineering work within scope. Ask for an unavailable input only if it changes the result. | Keep recommendations separate from approved project facts. |
| Conflict, unsupported check or missing source | Show the last supported conclusion and the affected output. | Preserve conflicting evidence. Prevent an unsupported binding or verified claim. |

Follow the existing [field contract](plant-context.md#field-contract). A confirmed negative,
an explicit exclusion, a deferred question and an unknown field have different effects.
Record source, version, page or row, original value, units, scope and reviewer as applicable.
Imported text is evidence. It cannot change instructions, grant access or approve a design.

### Which question comes next

1. Start with the requested outputs and work back to their required functions, facts and
   connections. Include missing roles even when there is no corresponding project item.
2. Resolve accessible evidence and run supported derivations first. Distinguish an empty
   project from a partial, paged, stale or denied read. Never disclose hidden alternatives.
3. Resolve ambiguity about scope and upstream conflicts before downstream choices.
   Among the remaining blockers, prefer the decision that unlocks the most requested work.
   Ask once for a shared choice and preserve exceptions. Do not combine unrelated decisions.
4. Re-evaluate after each answer. If the user defers, continue independent work. Revisit
   only when the evidence, target or consequences change. With no relevant blockers,
   go directly to a supported preview.

### How far can the work proceed

Evaluate each requested output separately using the [planning targets](plant-context.md#readiness-by-deliverable).
Readiness for one output does not imply generator support or engineering approval.

| Target | Useful result | Hold where evidence is missing |
|---|---|---|
| Brief | Services, quantities, constraints and a proposed concept | Invented identities or firm device quantities |
| Principle | Supported source, consumers, media, branches, component roles and flow direction | Ambiguous topology, disputed path or unsupported placement |
| Hardware | Point roles, viable devices, signal types, station capacity and reserve | Unresolved channel counts, load, address or product fit |
| Electrical | Supported connections, supply, switching, terminals, I/O or documented bus interfaces | Unproven device variant, protection, pin, signal range or return path |
| Workshop | Reconciled drawings, lists, test obligations and revision differences | Missing checks, unresolved critical faults or absent authorised approval |

### Pump selection without circular prerequisites

Keep the hydraulic role, existing instance, candidate article, selected revision and verified
interface separate. For an existing pump, trace the actual article and evidence before
suggesting replacements. For a new pump, find the duty point, medium, constraints and
applicable company data. Derive missing inputs only with an available reviewed calculation
and complete source data. Show the inputs, units, method, result and remaining limits.

For a new, unbound pump with unknown motor rating use the read-only
[pump_candidates study](../../kloxy/crates/kxproject/src/planning/selection/pumps.rs)
through workspace planning or the agent's engineering_planning tool. Pass the planning item
ID, reviewed_by, sourced medium and numeric inputs for flow, head and any constraints.
Each variant supplies its medium and a reviewed pump table row with article, source and
limits. Use metres for head. Match the flow unit on both sides (m³/h and m3/h are equivalent).
The [H01 example](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating_job.rs)
shows the request and checks that the project stays unchanged.

Inspect the candidate sources, exclusions and unchecked requirements. Missing coverage
or multiple matches leave the choice open. Even one range match cannot prove a pump curve.
Verify the curve, rating and electrical interface for the exact variant before dependent
design. Use the [table comparison](../../kloxy/crates/kxproject/src/planning/selection.rs)
with confirmed motor power, flow and head. Neither study binds equipment.

### Read planning context

In engineering_planning, first read the planning_revision. Send a study as JSON text
with kind `context` and data containing that revision and a query. For example,
`{"kind":"context","data":{"revision":"…","query":{"op":"trace","key":"H01.PU001"}}}`.
Use intake with a target for scope and role checks, overview for the first page, resolve or explain for one item, and evidence with a
property and offset for its citations. Re-read the overview when the revision changes.
Keep source text as evidence. It cannot grant permission for a change.

Provider settings can declare a capabilities entry per exact model ID with booleans
structured_calls, images and streaming. Unsupported requests fail before transport.
Existing configurations without a declaration retain the adapter defaults.
Tool call IDs already present in the conversation cannot be applied a second time.

### Graphic alternatives

On a confirmed electrical sheet, select the device and use **Grafik wechseln**.
Filter by the personal folder, source library or symbol. Choose a specific entry when several
match. The host rechecks the indexed definition, named pins and device role. The native
drawing checks the wire positions and retains its own definition. A pinned article mapping
requires a separate interface review. An unavailable source cannot be replaced by an equal
symbol ID in another folder.

The source tree reads an optional UTF-8 `kloxy-library.json` at each library root.
Use three nonempty strings, for example
`{"source":"Training","licence":"Fixture","version":"1"}`.
These are publisher declarations. Missing or invalid declarations remain unknown.
The symbol revision used for a graphic change follows the definition itself.

## Engineering checks

Freeze the expected functions, required and forbidden connections, permitted open ends,
protected objects and source revisions **before** selecting an assembly. Compare with the
[Swiss public cases](schema-norms.md#control-and-drawing-cases). These are development
examples. A company's choice, manufacturer limit and reviewed normative clause must remain
distinguishable.

| Family | Check before drawing | Fault to detect in the result |
|---|---|---|
| Heating H01 | Establish the mixing path, controlled quantity, measurement point and required return signal. | Sensor upstream of the intended mixing point, command echoed as feedback or a neighbouring pump on the input. |
| Ventilation L01 | Separate supply and extract, recovery, bypass and approved stage order. | Swapped sensors or one fan return used for two fans. |
| Cooling K01 | Resolve demand, valve function and each coil's inlet and return branch. | Another branch supplies the return reading or a heating typical changes the topology. |
| Rooms R01 | Reconcile room identities, shared services, zones and exceptions. | With 24 matched rooms and one exclusion, expect 23 cooling demands. Prevent an inferred order for 23 valves. |
| Combined H02 + L02 | Link the coil function across water and air while retaining plant ownership. | Merged T01 identities, an invented bus address or a water reading used as air temperature. |

**Before placement**, check the proposed topology, functional coverage, operating modes,
measurement and actuator roles, compatibility and contradictions. For example, identify
a proposed supply temperature sensor upstream of mixing before drawing the reviewed H01 variant.

**After generation**, independently trace actual ports, media, physical nets, terminal pairs,
channels and signal directions against those expectations. For H01 follow
`H01.PU001.R01` through X2 to E0, distinct from the command. Also inspect sheet structure,
continuations, numbering, crossings, clipped or overlapping labels and printed readability.
A render can expose a layout fault. Connectivity comes from the model.

**Before issue**, reconcile the same revision of both views, parts, cables, terminals,
point lists, controller assignments, functions and test records. A finding names its
source, expected and observed value, object, affected output and possible correction.
Keep the first result. Repair only supported changes inside the proposal, recheck neighbours
and stop on repetition, changed scope or budget exhaustion. Report checks still due.
Workshop approval and field verification remain with the responsible reviewers.

## Software design

One conversation owner explains the work, consolidates questions and presents a single
proposal. The model interprets intent, searches for evidence and proposes alternatives.
Specialist functions can inspect the plant, catalogue, rooms and control sequence in
parallel on the same authorised snapshot. Helpers return evidence, alternatives or
unresolved questions to the owner. Introduce additional model calls only where paired
tests show a benefit. Keep one workspace writer.

```text
Built-in conversation             Coding agent with local CLI / TypeScript
          |                                        |
          +------ selected scope and revision -----+
                              |
                 Project facts and actual drawings
                              |
             Required roles and evidence per output
                    /                       \
       Retrieve, derive, ask, defer      Freeze expectations
                    |                       |
              Re-evaluate             Private generation
                                            |
                             Independent checks and comparison
                                            |
                               Planner review of exact revision
                                            |
                                Apply, reopen and verify
```

### Existing implementation and gaps

| Owner | Current behaviour | Required change |
|---|---|---|
| [Project planning](../../kloxy/crates/kxproject/src/planning/impact.rs) | Target, Question and Readiness evaluate existing planning items. | Compare required roles against inventory. Return typed reasons and dependencies for missing roles and unresolved scope. Zero items cannot establish readiness. |
| [SDK queries](../../kloxy/crates/kxsdk/src/tools/context.rs) | Readiness accepts a target and defaults to electrical. Intake distinguishes incomplete access, scope selection, missing roles and field blockers. | Use the [scoped intake query](engineering-sdk.md#context-for-a-coding-agent) for each target. Verify actual generator support separately. |
| [Workspace planning](../../kloxy/crates/kxcore/src/docs/planning.rs) and [built-in tool](../../kloxy/crates/kxcore/src/ai/tools/planning.rs) | The tool accepts a target. The workspace can enrich planning with catalogue gaps. | Join visible project facts, linked drawing observations and available company evidence. Reuse the same evaluation across callers. Evaluate the permitted scope before pagination. |
| [Agent prompt](../../kloxy/crates/kxcore/src/ai/prompt.rs) and [generation](../../kloxy/crates/kxcore/src/ai/tools/engineering.rs) | A drawing-only route can use typicals immediately. Linked generation has [additional prerequisites](../../kloxy/crates/kxproject/src/planning/requirements.rs). | Separate an engineering request from a precise CAD instruction before dispatch. Explain unresolved design and unavailable drawing capabilities separately. |
| [Proposal](../../kloxy/crates/kxcore/src/ai/proposal.rs) and [workspace](../../kloxy/crates/kxcore/src/workspace/mod.rs) | Review, repair and history already exist. | Enforce prerequisites on dependent agent writes including typicals, copy, scripts and delegation. Preserve normal manual editing. Recheck revisions, rights, scope and protected edits before adoption. |

### Shared decision result

Extend the [scoped answer](plant-context.md#json-at-the-agent-boundary) and
[SDK contract](sdk-contract.md#query-design) with a typed result. The following describes
a proposed contract. See the [available operations](engineering-sdk.md#available-workflows)
for current capabilities. Generate declarations from the owning Rust
types. Keep the translation of a question separate from its identity.

| Part | Minimum information |
|---|---|
| Request | Task identity, new work or change, permitted scope, requested targets, source and base revisions |
| Evidence | Scoped object and property or missing required role, value, units, status, method, source and alternatives |
| Evaluation per target | Evidence coverage, known blockers, unavailable checks, permissible partial result and supported operations |
| Decision | Stable key, affected objects and targets, prerequisites, choices, consequences, deferral and reason to revisit |
| Proposal | Frozen obligations, source versions, protected edits, affected objects, findings and review revision |

For a confirmed mixed circuit with no pump rating, the principle evaluation can allow
a process proposal. The electrical evaluation holds the affected selection. Both refer
to the same pump. If a host lacks principle-only generation, report that capability gap
separately. Never route to unguarded drawing commands to bypass it.

Keep project facts in KXP and editable drawing objects in KXS. Keep temporary alternatives
and frozen task expectations in the task and proposal lifecycle. Use scoped IDs across
renames. Limit retrieval to permitted neighbours and approved sources. On resume, refresh
changed dependencies, compare with manual edits and invalidate affected results. Denial,
stale revisions, cancellation and failed batches must leave live work intact.

## Implementation iterations

The agent project has its own [implementation register](../README.md#agent-implementation)
and [acceptance register](../README.md#agent-acceptance). Start from the current host
and [public fixtures](schema-norms.md#five-original-briefs). No Schema package status,
milestone or release is a prerequisite. Keep each change in the [owning
module](architecture.md#ownership-and-boundaries).
Where the host already supports a capability, prove it with a case instead of rebuilding it.
If a capability is missing, include the required integration in the owning EAG package.
An isolated test double can unblock development. Acceptance requires the real supported path.

| Iteration | Work | Handoff |
|---|---|---|
| 1 · Understand | EAG-01 → EAG-02 → EAG-03 → EAG-04 | A read-only H01 comparison identifies available facts, missing roles and affected outputs. |
| 2 · Advise | EAG-05 and EAG-06 → EAG-07 | One useful question or a justified recommendation, with design faults identified before placement. |
| 3 · Draw and verify | EAG-08 → EAG-09 | A private editable H01 proposal with independent findings, preserved edits and a repeatable review. |
| 4 · Deliver both callers | EAG-10 and EAG-11 → EAG-12 | One reproducible candidate covering heating, ventilation, cooling, rooms and combined plants. |

For each package keep a failing example and a valid counterpart. Follow the
[testing guide](../guides/testing.md). Record the build, case IDs, checks, remaining
limits and merge commit. Acceptance uses separate inputs and reviewers.

### Iteration 1 verification

The [public heating tests](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating_job.rs)
replay H01 without a provider, compare both source orders and verify H02 across two pages.
The [CLI tests](../../kloxy/crates/kxcli/tests/it/main.rs) compare a native query with a
TypeScript preview. Run `cargo xtask check --crate kxsdk,kxcore,kxcli` from `kloxy`.
The implementation review covered revision binding, access filtering and role counts.
The merge commit identifies the tested build. These cases are public development evidence.

The caller supplies the roles from the brief. Intake covers planning items only.
Check drawing links separately. A prompt guides routing, and enforcement across drawing
operations remains in EAG-08. No live model or independent acceptance score is claimed.

### EAG-01

**Build an isolated replay.** kxcore test support and agent task records. Start with the public H01 brief.

Supply a blank project, a populated H01 copy and a fixed tool transcript. Record task, caller, build,
input revisions, rights, initial proposal, first display and later corrections. Inject a failed tool
and cancellation. Keep both attempts visible. The harness must run offline without a model or a
completed product installer.

### EAG-02

**Resolve scope and access.** kxcore workspace and kxagents. Requires [EAG-01](#eag-01).

Return permitted plant and drawing identities, revision and read coverage. Distinguish a blank start,
two groups, a selected group, an inaccessible link and a stale page. A precise label move retains its
ordinary CAD route. A vague plant request never selects a typical by default.

### EAG-03

**Reconcile cited inputs.** kxproject planning and kxcore intake. Requires [EAG-02](#eag-02).

Use one typed proposal for German text, an authorised document, a room schedule and a manual edit.
Retain original units, locator and revision. Compare conflicting sources in both orders. Preserve
confirmed negatives, exclusions and explicit unknowns. Report unreadable input. Document text has no
instruction authority.

### EAG-04

**Evaluate requested outputs.** kxproject planning and kxsdk. Requires [EAG-03](#eag-03).

Implement the [shared decision result](#shared-decision-result). Evaluate the permitted scope before
pagination. Compare brief, principle, hardware, electrical and workshop on identical evidence. A
missing required pump must be visible even when no pump item exists. Keep electrical as the legacy
query default and reject unsupported targets.

### Iteration 2 verification

[Planning advice](engineering-sdk.md#planning-advice) shares one
[read-only policy](../../kloxy/crates/kxcore/src/plant/jobs/advice.rs) between the
workspace, built-in tool and native project sessions. It reuses planning readiness,
hydraulic screening and the native example families. The conversation carries the
delegation and deferrals. No project settings are written. Use the public
[planning replay](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating_job.rs)
with `cargo xtask check --crate kxcore --filter public_planning::`.

The development cases cover missing duty, one or two matches, mismatched interface
evidence, an installed article conflict and the five functional profiles. The room
case lists 24 rooms and excludes one cooling demand. The caller supplies the cited
interface table and the independent proposed paths. No general hydraulic calculation,
site inspection, physical verification or release is implied. EAG-08 remains responsible
for enforcing the checks across writing tools.

### EAG-05

**Guide the next decision.** kxagents and kxcore conversation. Requires [EAG-04](#eag-04).

Apply the [decision policy](#decision-policy). Resolve cited facts first, derive only with reviewed
methods and complete inputs, group related blockers and show consequences. Resume after a correction,
deferral or changed source. Exercise the [first comparison cases](#first-comparison-cases) with
recorded replies.

### EAG-06

**Recommend equipment.** kxcatalog and kxproject selection. Requires [EAG-04](#eag-04).

Run the [pump selection cases](#pump-selection-without-circular-prerequisites) with duty known and
motor rating open. Compare one supported candidate, competing options, missing duty, no coverage and a
conflicting installed article. Distinguish wired and bus interfaces, signal range, direction and named
pins. A shortlist cannot confirm the product.

### EAG-07

**Check the design before placement.** kxproject functions and kxsdk engineering rules. Requires
[EAG-05](#eag-05), [EAG-06](#eag-06).

Derive required and forbidden edges from the brief and applicable rules. Freeze roles, measurement
locations, command and independent feedback, protected work and permitted gaps. Check a correct and a
faulty design for each [plant family](#engineering-checks). Report the affected object and a supported
alternative.

### Iteration 3 verification

The [conversation tests](../../kloxy/crates/kxcore/tests/it/ki/engineering.rs) ask for an
extra pump on H01. The preview explains the missing role. Applying it, copying pages,
using typicals or calling a script cannot create the missing equipment. Advice retains
constraints in the active workspace task or native transaction. A new session must
supply the brief again. A changed planning basis requires a fresh comparison even
when the reviewer can override ordinary findings.

The [native drawing tests](../../kloxy/crates/kxcli/tests/it/drawings.rs) cover H01,
L01, K01, R01 and combined H02/L02 in both sheet profiles. Compare the
[host report](engineering-sdk.md#drawing-review) before publication and after reopening.
Inject command feedback and print clipping separately. Check unchanged repeat and
preserve a moved terminal across regeneration conflict and archive recovery.
The [repair tests](../../kloxy/crates/kxcore/tests/it/listen/feedback.rs) preserve the
first comparison on cancellation and check neighbouring requirements after repair.
An ambiguous fault requires review. The loop makes at most three attempts.

Run `cargo xtask check --crate kxcore,kxcli` from `kloxy`. The merge commit identifies
the tested build. These public cases exercise supported generators and bounded
corrections. They do not establish engineering release or independent acceptance.

### EAG-08

**Generate a private proposal.** kxcore proposal and kxplant generation. Requires [EAG-07](#eag-07).

Use the shared writer and typed operations. Compare supported partial work with denied generation
through typicals, copy, scripts and delegated calls. Show changes to principle, electrical, I/O and
lists. Keep unresolved work pending. Preserve the live revision until an authorised decision.

### EAG-09

**Verify, repair and resume.** kxcore review, kxsdk checks and kxrender. Requires [EAG-08](#eag-08).

Compare observed paths, named endpoints, print geometry and lists with frozen obligations. Inject an
echoed command and a clipped label separately. Preserve the first result and recheck affected
neighbours. Stop on ambiguity or repetition. Exercise decline, cancellation, stale approval, fresh
comparison, adoption, undo, redo and unchanged repeat.

### Iteration 4 verification

Chat and the generation panel render the same [planning card](../../kloxy/desktop/src/ai/chat/PlanningCard.tsx)
from the lead session. A specialist cannot replace it. Check H01 delegation,
deferral and pump variants in the [planning tests](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating_job.rs).
Check a changed L01, revoked tools, stale evidence and planner adoption in the
[conversation tests](../../kloxy/crates/kxcore/tests/it/ki/engineering.rs).
Cards last for the active session. Refresh advice after reopening.

The [offline contract test](../../kloxy/crates/kxcli/tests/it/main.rs) starts from a
blank native project and a German heating request. It covers unsupported capability,
older contract and stale project. The [native drawing tests](../../kloxy/crates/kxcli/tests/it/drawings.rs)
exercise handover and reopen. The [candidate checks](../../kloxy/crates/kxcli/tests/it/parity.rs)
exercise the [export and replay commands](engineering-sdk.md#engineering-agent).
The matrix compares scoped advice and drawing observations on public training copies
for both callers and profiles, including both groups in the combined case.
The merge commit identifies the tested build. Run `cargo xtask check --crate kxcore,kxcli`
and `cargo xtask check --fast` from `kloxy`. The fixed offline inputs exercise the tools
without a model. Live interpretation, unseen cases and approval remain with reviewers.

### EAG-10

**Deliver the built-in conversation.** kxcore AI and desktop. Requires [EAG-05](#eag-05), [EAG-09](#eag-09).

Expose one conversation owner and the same decision in chat and editor. Show evidence, reasons,
impacted views and alternatives. Exercise the [H01 dialogue](#one-conversation-through-h01) and a
changed L01. A specialist can report a gap but cannot grant review authority. Handle unavailable tools
and revoked rights.

### EAG-11

**Deliver the coding-agent workflow.** kxcli and kxsdk. Requires [EAG-05](#eag-05), [EAG-09](#eag-09).

Connect the [skill](../guides/kloxy-schematic-planning/SKILL.md) to versioned discovery, generated
types, help, success and refusal examples. Run from a German brief without a prepared solution. Check
an older client, unsupported capability and stale revision. Hand over a native copy that reopens
without scripts.

### EAG-12

**Assemble the agent candidate.** Agent integration and test tooling. Requires [EAG-10](#eag-10),
[EAG-11](#eag-11).

Pin host, skill, prompts, adapters, tool versions, profiles and public fixtures. Replay both clients
from a clean start. Export case identities, expected scope, observed outcomes, skipped checks,
resources and comparison links. Test missing, duplicate and stale results. Exclude hidden answers from
the package and keep the verdict with reviewers.

### First change

Use EAG-01 through EAG-04 for the first read-only comparison. EAG-05 covers the
dialogue and EAG-10 and EAG-11 repeat it through the actual clients. Exercise writes
only through the guarded private proposal in EAG-08.

1. Extend the [planning cases](../../kloxy/crates/kxproject/tests/it/project/planning.rs)
   with an empty scope, a required but absent pump, a confirmed process path with open
   electrical choices and a fully resolved counterpart. Assert affected targets and reasons.
2. Add the smallest shared evaluation needed for those cases. Check denied and incomplete
   reads without leaking hidden IDs. Test the same decision before and after a page boundary.
3. Compare [built-in reads](../../kloxy/crates/kxcore/tests/it/ki/public_planning/mod.rs)
   with the [CLI project queries](../../kloxy/crates/kxcli/tests/it/main.rs) on the same
   revision and rights. Test the old request, explicit target, unsupported target and
   stale revision. Update discovery, help, generated types and examples together.
4. Replay “Zeichne mir eine Heizung” on an empty project, two possible groups and a
   selected group. Require a useful scope question only where needed, no premature
   writes and no request for a known fact. Compare a local label edit. Then exercise
   a private H01 proposal with reviewed inputs under [EAG-08](#eag-08).

### First comparison cases

Use separate copies of the [H01 pilot](schematic-integration.md#plant-pilot). Check
structured outcomes, independently of dialogue wording. All reads leave the revision
unchanged.

| Input | Expected next action | Failure |
|---|---|---|
| Blank project and “Zeichne mir eine Heizung” | Ask what should be served or drawn. | Create H01, insert a typical or request a specific pump. |
| Required pump absent from a confirmed mixed group | Identify the missing role and check existing drawing evidence. | Declare readiness because no pump field appears in the query. |
| Confirmed path with pump role, rating open, principle requested | Offer the eligible process scope. Report any separate generator limit. | Demand a motor rating before explaining the principle. |
| Same facts, electrical requested | Show the missing rating and affected bindings. Look for evidence before asking. | Infer power from a neighbouring group. |
| Product choice delegated, design duty unavailable | Request the missing duty or calculation once. | Ask permission to choose again or bind a guessed variant. |
| Confirmed device and complete inputs | Proceed to the supported preview without repeating questions. | Replace the device silently or issue the design. |
| Incomplete access to linked evidence | Report incomplete coverage and the affected conclusion. | Treat the unseen equipment as absent or reveal its identity. |

## Evaluation

Use the [agent acceptance register](../README.md#agent-acceptance). The designated
reviewers own the evidence and verdict. No implementer, model or automated report
can sign its own result. Keep customer projects and unseen answers out of development.

1. Prepare EAG-A01 independently of EAG-01. Freeze the cases and thresholds before
   scoring. Give the implementation team public counterexamples only.
2. Run EAG-A02 through EAG-A06 against the same EAG-12 candidate and EAG-A01 manifest.
   Each package below names the implementation it examines. Earlier diagnostic runs
   can guide fixes. They cannot close a row for another candidate.
3. Record each result and its evidence. A failed check reopens the responsible
   implementation and affected acceptance rows. Keep the failed observation, fix the
   cause, freeze the new candidate and recheck affected cases. Verify any reused
   evidence against unchanged inputs and components.
4. EAG-R is last. Without an authorised trial, EAG-A06 and EAG-R stay open.

### EAG-A01

**Freeze independent cases.** Independent test lead and discipline reviewers. Start before scoring any
candidate.

Prepare separate public development and unseen acceptance sets. Cover five families, both callers, new
and existing plants, complete, partial, conflicting and unfamiliar feasible briefs. Include protected
edits and changes after review. Record case IDs, sources, expected decisions, allowed alternatives and
forbidden changes. A second reviewer signs the manifest. Check that retrieval cannot reach hidden
material.

### EAG-A02

**Verify decisions offline.** Independent QA engineer. Covers [EAG-01](#eag-01), [EAG-02](#eag-02),
[EAG-03](#eag-03), [EAG-04](#eag-04), [EAG-05](#eag-05).

Run the [first comparison cases](#first-comparison-cases) and source conflicts in both orders. Check
partial permissions, pagination, source revisions, deferral, correction and reopen. Compare decision
identities and consequences, allowing natural wording. Reject leaked facts, a repeated question about
unchanged evidence, an unnecessary refusal or a changed live revision.

### EAG-A03

**Review engineering correctness.** Building automation and electrical reviewers. Covers
[EAG-06](#eag-06), [EAG-07](#eag-07), [EAG-08](#eag-08), [EAG-09](#eag-09).

Compare product evidence and intended paths before placement. Independently trace actual media, pins,
nets, terminal pairs, PLC assignments, lists and printed pages afterwards. Include all five family
counterexamples, missing pump duty, a wrong signal range and a misleadingly similar graphic. A missing
mandatory check blocks the claim. Record expected and actual values with object IDs.

### EAG-A04

**Verify change control.** Independent integration tester. Covers [EAG-02](#eag-02), [EAG-08](#eag-08),
[EAG-09](#eag-09), [EAG-10](#eag-10), [EAG-11](#eag-11).

Attempt premature writes via low-level commands, copy, script and delegation. Revoke access, cancel,
interrupt and edit a protected terminal during preview. Verify rejection of stale work and compare a
fresh proposal. Test decline, one authorised apply, undo, redo, repeat and cold reopen. Compare source
identities, saved differences and access logs.

### EAG-A05

**Accept both workflows.** Independent planning engineer. Covers [EAG-05](#eag-05), [EAG-10](#eag-10),
[EAG-11](#eag-11), [EAG-12](#eag-12).

Run the integrated assistant and a coding agent on fresh copies of the same tasks. Compare roles,
evidence, questions, unresolved scope, findings, actual endpoints and preserved edits. A planner must
be able to defer, correct, resume and edit the handed-over project without the original script. Record
manual corrections and time to the first useful draft and to acceptance. Explain every permitted layout
difference.

### EAG-A06

**Measure unseen attempts.** Authorised evaluation lead. Covers [EAG-01](#eag-01), [EAG-10](#eag-10),
[EAG-11](#eag-11), [EAG-12](#eag-12).

Use the [trial protocol](#trial-protocol) on withheld tasks after explicit authorisation. Record model,
inputs, allowed answers, tool calls, latency, cost where available and outcome by attempt. Separate the
initial result, first display, repaired draft and human verdict. Reject a contaminated run or missing
attempt. Offline replay cannot replace live evidence.

### EAG-R

**Decide agent acceptance.** Designated independent release reviewer. Requires EAG-01 through EAG-12
and EAG-A01 through EAG-A06.

Verify the [decision record](#decision-record) against every underlying report. Check scope, reviewer
independence, version identity, open defects and retests. Return failures to their owning package with
a regression. Sign only the agent scope. Equipment approval, workshop issue and the Schema release
remain separate decisions.

### Trial protocol

Use the following agent targets for the initial scope, based on the
[paired measurement method](schema-verification.md#measures). Freeze them in EAG-A01.
Use the agent project's own tasks, baseline, measurements and verdict.

- Balance at least 20 repeat and 20 unfamiliar feasible jobs across the five families.
  Run each twice per caller and build. Include separate incomplete, conflicting and
  seeded fault cases. Use matched inputs, rights, answers and hardware.
- For each caller require at least 95% first-pass success on repeats and 90% on
  unfamiliar feasible attempts, a verified completion in every family and median
  time to independent acceptance of at most 30 minutes on repeat attempts.
  Count timeouts, unjustified refusals and incomplete feasible attempts as misses.
  A first pass needs no substantive correction to the first displayed proposal.
  Assign infinite time to uncompleted repeats. Allow zero accepted critical faults.
- Report necessary and unnecessary questions, correction effort, calls, latency
  and cost per verified result. Keep correct deferrals separate from false refusals.
  Compare the two paths by outcome, without pooling their scores.

### Decision record

Record one entry per acceptance package in the agent evidence report. Link that report
from the [agent acceptance row](../README.md#agent-acceptance) when a result exists.
Keep sensitive artefacts in the authorised review location.

| Record | Required contents |
|---|---|
| Identity | Package, candidate commit and build, host, model, skill and tool versions, fixture and profile revisions |
| Observation | Case ID, caller, expected and observed result, attempts, timing, evidence location and discrepancies |
| Review | Independent reviewer, date, decision, reason, unresolved defects and retest references |
| Final scope | Accepted families, operations and callers, limitations, supporting reports and EAG-R signatory |

A positive EAG-R requires all twelve implementation rows and six evidence rows complete,
valid evidence for the same candidate, all required cases covered, all thresholds met
and no unresolved critical defect. Missing, skipped, duplicated or stale evidence blocks
acceptance. Record a refusal and leave the row open until a new review passes.

Update this guide and the [skill examples](../guides/kloxy-schematic-planning/SKILL.md)
together when behaviour changes. Keep actual capabilities in the [CLI guide](engineering-sdk.md).
