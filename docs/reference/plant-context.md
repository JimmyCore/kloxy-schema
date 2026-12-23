# Plant context for schematic agents

This is the internal contract for scoped engineering reads. The JSON example
illustrates a planned read response.

## One plant, independent views

Resolve the selection to a plant and equipment instance in the current document. Join by typed identity
and explicit bindings. A pump can have several drawings, electrical devices and signals. One signal can
participate in several functions. Missing links are useful evidence.

| Question | Source of truth | What the agent can request |
|---|---|---|
| Which pump and which plant? | [Project objects](../../kloxy/crates/kxproject/src/kinds.rs) and the company type and version | Instance, role, variants, points, documents and applicable rules |
| What flows where? | Principle sheet geometry, named ports and media interpreted by the [principle graph](../../kloxy/crates/kxsdk/src/principle/graph.rs) | Water or air path, flow direction where known, branches, open ends and conflicting media |
| What powers or signals the device? | Electrical placements, actual pins, nets, cables, terminals and the schematic PLC record | Trace to a channel or bus binding across sheets, including the exact point key and ambiguous links |
| Where is it mounted? | Cabinet placement and device references | Cabinet, physical device and related electrical appearances |
| What should it do? | Reviewed requirements and [plant functions](../../kloxy/crates/kxproject/src/functions.rs) | Conditions, commands, observations, missing choices, source revisions and verification scope |
| What was checked? | Results for the specific revision and the [commissioning protocol](../../kloxy/crates/kxproject/src/commissioning.rs) | Required checks, actual observations, unverified obligations and field results separately |

Keep principle, electrical and cabinet layout as separate views. They can be sheets in the same KXS.
Separate schematics remain possible under the [existing scope rules](../decisions/2026-12-15-plant-codes-per-schematic-and-own-project-objects.md).
Two occurrences of `H01` in different schematics can be different plants. Use the workspace, schematic,
plant and typed object ID to resolve a reference. Keep names for display. Resolve cross-document links
only where the project establishes shared identity. A missing or closed schematic gives an unresolved
edge until read with permission. A local element handle alone cannot identify a remote object.

For example, moving a pump symbol changes its placement. Changing which branch it serves changes the
observed process path. Neither action by itself authorises an electrical reassignment. Show the discrepancy
with both source IDs and offer a scoped reconciliation. Transferring the same plant from wired feedback to
a bus may change I/O and test bindings while leaving the water circuit intact.

## Before the first drawing

The [field contract](#field-contract) supplies decision status, source and
effective value independently. A project-only read can return rooms, counted groups, served spaces,
equipment roles and unresolved fields without a schematic or sheet references. Return the project revision
and an empty sheet list. An unplanned electrical binding is distinct from a required wire missing on a
drawn sheet. Never create a sheet or invent an object ID to satisfy a read.

For a chosen deliverable, include the blocking fields, affected scope and available next actions.
Keep candidate values distinct from confirmed facts. After a decision, return only the changed scope.
Planning passes the approved facts to the host. The existing generator owns drawing operations.

## JSON at the agent boundary

Keep [KXP](../../kloxy/crates/kxproject/src/file.rs), [KXS](../decisions/2026-12-10-kxs-schematic-format.md)
and [EWF exchange](../decisions/2026-12-11-ewf-is-an-adapter.md) unchanged for the read path. Persist only
authored engineering facts at their owner. Keep temporary intent, citations and frozen task expectations in
the existing task and proposal lifecycle. Promote approved reusable intent through a reviewed project edit.
Rebuild indices and context on demand. A stale chat summary, model response or cached JSON has no write authority.

Build on [Answer, Ref, Revision and Stale](../../kloxy/crates/kxagents/src/answer.rs). Illustrative read
result for one synthetic pump in one schematic, with an unresolved feedback signal:

```json
{
  "revision": {"project": 42, "sheets": [[7, 11], [9, 4]], "catalog": 6, "rules": 3},
  "items": [{
    "context_version": 1,
    "schematic": "schematic:2",
    "plant": "plant:3",
    "equipment": "aggregate:8",
    "display": "H01.PU001",
    "principle": {"placement": "el:7:318", "medium": "water"},
    "electrical": {"device": "dev:44", "placement": "el:9:521"},
    "requirements": [{
      "id": "R1",
      "kind": "run_feedback",
      "source": {"ref": "task:17", "revision": 2, "location": "request/1"},
      "basis": "explicit",
      "binding": "unresolved"
    }]
  }],
  "open": [{"at": "aggregate:8", "kind": "missing", "what": "Feedback source is unresolved"}]
}
```

The host supplies the document scope. Example IDs are local to the fixture. A requirement ID belongs to its
task version. A source locator identifies evidence and still needs validation. Generate the wire schema from
Rust types. Reject unsupported versions, out-of-scope IDs and malformed inputs with a useful field path.
Keep quantities typed with units. Model unknowns, contradictions and approved open boundaries explicitly.

## A task from natural language

Use the [agent decision policy](engineering-agent.md#decision-policy) to choose between
retrieving evidence, deriving a value, proposing an alternative and asking the planner.
The [H01 dialogue](engineering-agent.md#one-conversation-through-h01) illustrates deferral and resume.

1. **Orient.** Resolve the current selection and permissions. Return a small outline with plant IDs, candidate
   equipment, relevant functions and blockers. On two matches ask for the distinguishing fact once.
2. **Inspect.** Fetch a bounded neighbourhood by ID and relation. Return the path, source locations, versions
   and unknown edges. Offer a continuation for truncated results. Include a cropped image only for spatial
   questions. A partial answer cannot prove absence. Never expose the hidden evaluation answers.
3. **Plan.** Give each requested outcome an ID, source, scope, expected observation, check method and owner.
   Map every source clause to a requirement, an explicit exclusion with a reason or an unresolved question.
   Compare with catalogue duties independently. Show the coverage to the planner. Free text can still be
   misunderstood. Require review for uncertain or consequential interpretations.
4. **Preview.** Use existing capture, comparable search and `engineering_generate` preview. Apply hard constraints
   before ranking permitted alternatives. Show affected sheets, I/O, preserved hand edits, gaps and why each
   choice was made. Group questions about the same choice. Continue independent read-only work.
5. **Propose and check.** Bind the approved scope and obligations to the proposal before generation. Derive
   expected endpoints from reviewed evidence independently of the generated script. Users and agents share
   the same domain commands. Recheck permissions, revisions and source versions on apply. A changed dependency
   invalidates the affected result. An omitted expectation cannot weaken an existing requirement.
6. **Explain or repair.** Return one finding per unmet condition with expected and actual values, object IDs
   and a permitted next operation. Recheck the affected paths and the original obligations. Stop on repeated
   failure, exhausted budget or a change of scope. Keep unsupported work visible for review.

## Inspect one change in Studio

Open an aggregate or a data point in the project tree to inspect its row without
marking it for deletion. The [equipment panel](../../kloxy/desktop/src/project/panels/EquipmentTrace.tsx)
reads the current channel, terminals, drawing targets and gaps on demand. Selecting a pin
or port navigates to the drawing. Device checks, pipe checks and revision review use the
existing project commands and retain their own scope. In planning, use the arrow keys
between decisions. Blockers come first, with the selected object first within each group.
Deferred decisions stay available. Finish or discard a pending preview before leaving it.

In an open proposal, expand the findings and compare the requested and observed
values. An eligible finding offers a local correction on the proposal. The existing
repair budget, permissions and protected inputs apply. Review the changed revision
before accepting or discarding it. Neither action carries over to a newer revision.

Selecting a pump in either drawing should highlight the same equipment in the project explorer.
Show affected objects by discipline, the source for each choice, a preview of changed sheets and
the outstanding checks. A planner can correct a single binding and re-run just the affected checks.
Return a concise result with links to the actual objects, including skipped and preserved work.

Extend current operations first. Compose `function_book`, `find_point`, `engineering_comparable` and
`engineering_generate` with the [existing GA view](../../kloxy/crates/kxcore/src/docs/ga.rs).
Keep the [proposal gate](../../kloxy/crates/kxcore/src/ai/proposal.rs) authoritative. The caller's
optional `expected` field in [Generate](../../kloxy/crates/kxcore/src/ai/tools/engineering.rs) can add
checks. The host must retain the original obligations even when this field is empty.
Use [switching simulation](../../kloxy/crates/kxmodel/src/sim.rs) for supported electrical states.
Signal timing inside a future PLC remains a separate verification obligation.

## Efficiency and integrity

- Retain the complete local task record. Send only scoped changes after the initial read. Use the existing
  [task context](../../kloxy/crates/kxcore/src/ai/context.rs) and [budget](../../kloxy/crates/kxagents/src/budget.rs).
  Account for tools, history and attachments. If required evidence exceeds the budget, page it or stop with
  the missing scope. Preserve rights, unresolved requirements, citations and call pairs.
- Filter before retrieval and before dispatch. Key caches by workspace, document, effective permissions,
  task scope and source revisions. Revalidate on resume or role change. Bound retained data and queued work.
  Use snapshots for long reads, cancel stale jobs and compare the incremental result with a cold rebuild.
- Use approved company artefacts within the current scope. Treat attachments as data. Keep credentials,
  unrelated clients, private review material and unapproved documents outside the request. No implicit
  training, company-wide indexing or project export follows from opening a project.
- The agent can request a change, never grant itself approval. Preserve existing restrictions on mixed edits.
  Hold unsupported combinations for review before mutation. Local undo cannot reverse external writes.


## Field contract

- Address a field by scoped object ID and typed property. Keep its typed value and unit, decision,
  source reference and version, author or reviewer, and applicable scope separate. Retain provenance when
  a proposal is confirmed. Use the existing project edit and history paths. Derive effective values on read.
- Show **Offen**, **Vorgeschlagen**, **Vorgabe**, **Abgeleitet**, **Bestätigt**, **Widerspruch** and
  **Nicht zutreffend**. A confirmed `false` means the service is explicitly absent. An unknown is unanswered.
  Mark a field inapplicable only when the rule allows it and record why. A conflict preserves both sources.
- Honour existing company locks and authorised exceptions. Offer defaults as visible candidates. An explicitly
  open field stays open even when a default exists. A confirmed decision wins over a new suggestion.
  Show changed evidence for review. The user can apply a standard, ask for alternatives or clear an override.
- [Plant creation](../../kloxy/crates/kxproject/src/derive.rs) currently fills omitted options with defaults.
  Preserve the distinction before that step. Keep old effective values with unknown provenance where prior
  choices cannot be recovered. Never infer approval from equality with the catalogue. Test old and new KXP,
  standalone `objects.kxp`, linking, save and reopen. Guard incompatible writes before storing new data.
- Keep the host responsible for permissions, scope and revision checks. Reject unsupported mixed edits before
  mutation. No additional AI context store. Use the [scoped read contract](#one-plant-independent-views).
  Preserve [adapter boundaries](../decisions/2026-12-11-ewf-is-an-adapter.md) and report exchange losses.

## Readiness by deliverable

Use project and company rules for the actual requirements. These examples define the pilot behaviour.

| Requested result | May proceed | Keep open or block |
|---|---|---|
| Brief and quantities | Store a total by room type, known services and confirmed exclusions. | Keep estimates separate from installed devices and firm order quantities. |
| Principle draft | Use confirmed process roles and media. Show gaps explicitly. | Hold uncertain branches or flow direction. No automatic electrical choices. |
| Point list and hardware | Derive supported point roles and compare variants. | Hold affected channel counts, equipment sizing or bus assignments until their inputs are resolved. |
| Electrical proposal | Generate the resolved scope with origins. Preserve hand edits. | Unresolved required endpoints, conflicting evidence or missing checks prevent automatic acceptance of that scope. |
| Workshop issue | Submit the revision and evidence for the [delivery review](schematic-integration.md#repeatable-delivery-review). | Keep release, exceptions and field approval in the existing authorised workflow. |

## Equipment selection

- The catalog editor validates plant types and device profiles. A planned station appears in the PLC view and
  joins its drawn CPU by placement. Modules and channel assignments stay with the native PLC record.
  **Als Baustein speichern** opens selection capture, placeholder review and coverage. Macro and net management
  remain available from that window.
- Equipment comes from explicit choices or the company aggregate parameter `equipment_table`. Each JSON row has
  `min_kw` (exclusive), `max_kw` (inclusive), `voltage_v`, `start`, `protection`, `switching` and `cable`.
  Exactly one range must match. The generator never extrapolates. Regeneration merges an equipment-only change
  into a moved part if its affected articles are unchanged. Conflicting manual articles remain for review.
  Parts retain the plant object id so removing an aggregate does not lose its origin.
- Bus drawings show editable single-line connections, terminals, cable symbols, supply, termination, continuations
  and independent Ethernet switch ports. They represent bundled connections. Individual conductor pin assignments
  require device data. Project generation allocates missing serial addresses. Reordering and renumbering remain
  explicit. The run and its assignments undo together.
- The project command produces cabinet, station, network and segment overviews and plant sheets. The optional
  export includes the workbook, BACnet rows, unmatched EDE keys, bus, register and IP lists and `Vergleich.txt`.
  The comparison counts symbols, articles and groups of connected named pins by plant in both directions.
  It flags unlabelled endpoints. Physical routes, inter-plant wiring and equipment suitability still need review.
  Release checks the current script, retained parts and assigned channels.
- Generation resolves the plant in the current schematic and cabinet before selecting sheets, recorded parts
  and PLC demands. A saved approval must still pass the same checks as a new approval. The exported run
  records plant states after generation. Ambiguous stations cannot establish plant ownership.
- Takeover matches wired signals by plant, aggregate, function and channel class. Unmatched signals and ambiguous
  stations remain visible. Station inference checks each unique binding against the current point class, signal,
  module and channel settings. Missing modules and shared channels stay open. Offline tests cover an alarm on an
  analogue input, correction, repeated takeover and preservation of the original assignment on refusal.
- Document capture accepts a schedule and option evidence from additional documents in one `engineering_capture` call.
  Each evidence item identifies a plant code, catalogue key, value and source. Preview validates the scope and
  catalogue without opening a proposal. The review separates cited values from defaults and unspecified options.
  Conflicting sources stop the batch before creation. Resolve the discrepancy with the planner and resubmit.
  The tool records agent-supplied citations in its answer. It does not independently verify document contents.
- The offline `anlagenliste` benchmark attaches a pump PDF and uses four reference calls for three plants.
  It checks the rated power on each generated device on a sheet absent from the initial snapshot. A live model run is required to measure PDF interpretation.
- Project generation exports the run as `Generierung.json` alongside the lists. Each plant has its entry state,
  generated parts or a reason for skipping, and a review list with object IDs, actual sheets where known
  and an indication of whether the planner needs to act. Studio and `engineering_generate` use the same
  review data. `Vergleich.txt` identifies the sheets on each side and locates article and wiring differences.
- New plant approvals use scoped engineering records, linked station and bus data, attributes, channel
  assignments and the generated drawing. An independent plant edit leaves the approval in place.
  Previous whole-project approvals retain their original scope until renewed. For a new approval, the
  application checks actual channel class, signal, station and shared endpoints again. Project-wide bus
  findings still block new approvals. The L30 regression covers an invalid forced input, correction,
  release, an unrelated plant and a station change.
- [Takeover](../../kloxy/crates/kxcore/src/docs/engineering.rs) checks bus findings after derivation.
  The importer must distinguish recovered drawing evidence from defaults or previously stored project records.

## Document and bus evidence

The opt-in benchmark cases `register`, `prinzip` and `ausschreibung` use a CSV register table with a
scale factor, a text principle diagram and a tender excerpt. The capture tool validates supplied
fields. The benchmark checks the successful call's value and source location against the fixture
and the reopened model. A scripted response does not measure document extraction by a model.

Takeover recognises explicit sheet text such as
`Modbus RTU;Heizung;FU1;Adresse 7;H91.PU001.X01;40001`. The final point and register are optional
as a pair. A sheet with a single protocol and segment heading can also supply device rows in
the bus overview format. A point needs a unique in-scope plant and aggregate. Addresses, channel
links, profiles and routes that the drawing does not establish must be checked independently.
Automatic overview sheets are excluded from input. Manually conflicting assignments stay open.

## Reviewed point connections

The company catalogue can supply `Verbindungen/*.circuit.json` files. Each file holds an array
of nets. Use a unique net ID, a positive version and the name of the reviewer. Each end must
match the project's pinned role, variant, example, released typical and named part. The point
is the key in the equipment interface. The generator resolves its pin in that part alone.
A circuit is a request to connect named ports, never a new approval for the equipment itself.

```json
[
  {
    "id": "H01-R01",
    "version": 1,
    "reviewed_by": "Fixture reviewer",
    "ends": [
      {"plant":"H01","equipment":"PU001","role":"pump","variant":"wired","example":"pump-a","part":"field","point":"R01","field":{"core":"1","terminal":"1","shielded":true,"reserves":["4"]}},
      {"plant":"H02","equipment":"PU001","role":"pump","variant":"wired","example":"pump-b","part":"motor","point":"B01"}
    ]
  }
]
```

This is a format example. The [development pair](../../kloxy/crates/kxsdk/src/plant/assembly.rs)
tests order, missing evidence and incompatible roles. A missing interface blocks that net.
A field path must match one cable core through the terminal plan. State a terminal number,
shield or spare core only when the source specifies it. Missing evidence leaves the connection
open. The check does not infer individual conductors from bus bundles.

Generate the connected plants together. Routing uses local pin identities and paired references.
A failed route rolls back its own edits. Already authored endpoints require separate review.
The [two-page case](../../kloxy/crates/kxcore/src/draw/insert/routes.rs) repeats the same local
tag on both pages. The [field feeder case](../../kloxy/crates/kxcore/tests/it/listen/engineering_sheets.rs)
checks the terminal and core of each documented conductor.

The desktop compares recorded and proposed equipment before applying a generation run.
A removed or moved role stays protected when its template changes. Cancelling the preview
makes no drawing change. A changed drawing, source or scope requires a new preview.

## Local correction examples

Start a development case in the desktop chat before a single point rename. Enter the expected
key, resolve the proposal, correct the original point and inspect the aliases before saving.
The private store retains alias patterns, revisions and a compatibility fingerprint. Search
uses the current project, company, equipment role, signal and template content. A match is
advisory. It cannot change a drawing, publish a company template or train a model. The blind
evaluation runner has no local example storage.

## Review operations

- Use `read_project` with `what: "equipment"` and an aggregate or data-point object code in `of`.
  The answer carries the project and evidence sheet revisions. Pass `next` as `cursor` with the same
  object. Restart after a stale response. The compact pump projection on the generated 500-sheet
  project referenced sheets 100 and 105 and measured 699 JSON bytes both initially and after a name
  change. These figures cover the projection before the agent envelope, not transport overhead.
- The reviewing host calls `Workspace::freeze_requirements` with explicit source clauses. GEN includes
  the clauses in preview and retains them across task reload. Recheck a reopened drawing with
  `verify_requirements`. Unresolved choices and unsupported simulation cases require review.
  A legacy task without reviewed clauses does not prove independent coverage.
- `assembly_sources` scopes project and company examples. The host supplies reviewed interfaces and
  affected objects to `assembly_preview`. A protected object or incompatible signal blocks a choice.
  `repair_binding` only proposes an unambiguous bus point address through the existing cell editor.
  Other findings require a new proposal. Three distinct sources per task are the repair limit.
- Feedback monitoring is a versioned optional part of the native function description. Store it with
  the project or standalone objects. EWF alone cannot represent the roles, condition and timing.
  Documented timing does not prove controller behaviour.
- The paired report accepts optional effort readings on each outcome. An omitted reading is unavailable.
  The first submitted draft, first displayed draft and independent review are separate observations.
  Automatic gate success does not imply engineering acceptance.
