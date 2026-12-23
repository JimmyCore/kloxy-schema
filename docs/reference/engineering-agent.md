# Engineering agent project

**Goal.** Let a planner describe a building service in ordinary language. Kloxy finds what
the project already establishes, develops a defensible solution, asks only for decisions
that affect the result and returns editable, checked proposals. The planner controls issue.

This is the design and implementation guide for the built-in assistant and coding agents.
Use the [work plan](../README.md#stages) for ownership, status and acceptance. The
[architecture](architecture.md#ownership-and-boundaries) defines module boundaries.
The [skill prototype](../guides/kloxy-schematic-planning/SKILL.md) gives a coding agent
the dialogue instructions. It is a reference for integration, with no runtime authority.

[Planner experience](#planner-experience) · [Decisions](#decision-policy) · [Engineering checks](#engineering-checks) · [Software design](#software-design) · [Iterations](#implementation-iterations) · [Evaluation](#evaluation)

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
Use overview for the first page, resolve or explain for one item, and evidence with a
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
| [SDK queries](../../kloxy/crates/kxsdk/src/tools/context.rs) | Readiness evaluates electrical planning. Overview and trace return different details. | Accept an explicit target and preserve electrical as the legacy default. Return evaluated target, coverage and stable reasons. Expose the same result to CLI and TypeScript. |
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

**First milestone.** Given the same authorised project and brief, both agent paths should
agree on the intended scope, reusable evidence, one useful next decision if needed and
which outputs can proceed. Demonstrate this without drawing or changing the project.
Then add a reviewed product choice and the first checked pair of H01 drawings. Carry
the same interaction into ventilation, cooling, rooms and the combined plant.

These are handoffs within the [existing work order](../README.md#implementation-sequence).
Keep its dependencies and [acceptance packages](../README.md#acceptance-packages).
Each row describes a demonstration for the next engineer. The work plan owns completion.

| Step and packages | Build in this order | Demonstrate before handing over |
|---|---|---|
| [1 · Integrity](../README.md#step-1) · 23, 44, 37, 46 | Establish an authorised snapshot and a recoverable private change for the same H01 job. Start attempt recording and independent inputs early. | Read an existing KXP, a blank start and a linked retrofit. Interrupt a change, recover and show that unrelated edits survived. |
| [2 · Requirements](../README.md#step-2) · 38, 24, 47 | Implement scope resolution, cited partial facts and target-specific questions. Start with the [first change](#first-change). | Same German brief, PDF, room list or manual correction yields the same scoped decision. Defer once, reopen and keep the choice. |
| [2 · Parts](../README.md#step-2) · 30, 48, 31 | Separate installed equipment, duty-based search, selection and verified interfaces. Map compatible graphics by class and named ports. | Compare existing, missing and incompatible pumps. Reject a wrong signal range or pin mapping. Never ask again for a known type. |
| [3 · Company standard](../README.md#step-3) · 32, 21, 49, 26, 18 | Pin products, assemblies, rules and both sheet profiles. Supply independent print and list evidence. | Reopen the first H01 pair, then all five families in Standard and Compact. Retain local overrides during an update. |
| [4 · Assisted design](../README.md#step-4) · 40, 25 → 33, 39 → 41, 50 | Expose the shared evaluation to scripts, verify controls and topology, generate privately, then connect the conversation and bounded repair. | Compare script and unscripted H01 and changed L01. A missing role or wrong path stops the affected work before placement. An injected command echo fails after drawing. |
| [5 · Editing and parity](../README.md#step-5) · 34, 35, 27, 51, 20 | Expose decisions and diffs in the editor. Run the same job manually, through the built-in agent and via SDK. | Reopen without scripts, preserve a moved terminal, repeat with zero duplicate edits and compare the development matrix. |
| [6 · Installed product](../README.md#step-6) · 42, 43, 52, 45, 53, 54, 28 | Deliver evidence, three-way reconciliation and offline installation. Measure whole attempts and resource use. | Upgrade, resume, reject a stale proposal, recover and compare a cold rebuild. Keep missing results visible in the release report. |

### First change

Start the read-only H01 comparison as soon as the scoped project read is available.
Use [SCHEMA-24](../README.md#schema-24) and [SCHEMA-47](../README.md#schema-47)
for the model and evidence. Carry that result into [SCHEMA-40](../README.md#schema-40)
and [SCHEMA-50](../README.md#schema-50). Keep writes behind the step 1 transaction.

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
   the [complete H01 job](../README.md#first-project) with reviewed inputs.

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

Use [shared public scenarios](schematic-integration.md#shared-acceptance-scenario) and
the [testing guide](../guides/testing.md). Keep customer projects, blind answers and
unapproved examples outside retrieval. Test normal, incomplete, conflicting and unfamiliar
feasible cases. Pair each fault with a valid control and repeat after a cold reopen.

- **Offline.** Compare scope, decisions, preserved work and actual endpoints by stable
  role. Count edits before resolution, invented facts, unnecessary questions, unsupported
  refusals and missed faults. A known fact requested again without changed evidence
  is an unnecessary question. Record the initial proposal, first display and repaired
  result separately. Use PLAN-V, PLANT-V, SCHEMA-SDK, SCHEMA-CHECK and SCHEMA-CLI.
- **Planner review.** Have independent reviewers freeze expected decisions and exceptions
  under PLAN-D and PLANT-D. For PLAN-R and PLANT-R measure time to first useful draft,
  correction effort and time to acceptance against the same manual input.
- **Authorised trials.** Measure by family and caller, including failed attempts, calls,
  elapsed time, token usage and cost per verified result. Apply the [paired targets](../README.md#measures)
  and [release decision](../README.md#release-decision). Offline replay cannot supply
  live evidence. A skill test or a verified path never signs off a project.

When behaviour changes, update this guide and the skill examples together. Keep actual
capabilities in the [CLI guide](engineering-sdk.md), check results in the existing reports
and status in the [work plan](../README.md). Controller code, simulation and web HMI follow
the separate [Studio roadmap](../README.md#after-schema).
