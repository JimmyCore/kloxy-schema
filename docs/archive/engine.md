---
status: archived
summary: kloxy engine (ENG): typed model, operations with stable ids, undo and proposal as id deltas, tool registry, scripts, object model with attributes, kloxy store and conversion both ways; done, the remaining speed work continues in TEMPO.
---

## Goal

One engine, two storage formats (EWF and kloxy), one typed domain interface for the AI. Everything that draws (user,
AI, import) goes through the same operations. Objects are objects with a type, a persistent id and typed attributes;
the model is the source and the formats are stores below it. See the decisions
[one engine, two formats](../decisions/2026-12-04-one-engine-two-formats.md),
[model rules](../decisions/2026-12-04-model-rules.md),
[AI interface and scripts](../decisions/2026-12-04-ai-sdk-and-scripts.md),
[objects with attributes](../decisions/2026-12-09-objects-with-attributes.md),
[EWF does what EWF can](../decisions/2026-12-09-ewf-does-what-ewf-can.md),
[.kxp project format](../decisions/2026-12-09-kxp-project-format.md),
[persistent ids](../decisions/2026-12-09-persistent-ids.md),
[model operations and store](../decisions/2026-12-09-model-operations-and-store.md) and
[format before speed](../decisions/2026-12-09-format-before-speed.md).

Target layers, top to bottom: UI, agents and scripts → domain interface (one command and tool registry) → operations
on the model (transactions, undo, proposal, stable ids, rules) → derived data (nets, cross references, lists, checks,
index) and stores (EWF, kloxy) → rendering (draw list, PDF, SVG, DXF).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| ENG-E0 | Foundation: git, the check, `CLAUDE.md`, AI benchmark | every stage is a branch; baseline measured | done |
| ENG-E1 | Read the model: typed `kxmodel` per sheet; domain logic without raw EWF access | ratchet counts 0 raw accesses outside `kxewf` | done |
| ENG-E2 | Operations and stable ids: transactions, undo as deltas, AI proposal as open transaction, rules in one place, conductors, devices and placements, grid index | undo, proposal and AI handles work on ids | done |
| ENG-E3 | Domain interface: tool and command registry, functions without coordinates (`connect`, place by path, typicals by role) | benchmark better than E0 in rounds and findings | done |
| ENG-E4 | Scripts: `kxscript` (QuickJS), `run_script`, generated type file, `open_page` | multi-step tasks in one round | done |
| ENG-E5.1 | Object model with attributes: persistent ids, conductor (kind, cross-section, colour), potential, cable and core (shield), signal kind, terminal strip, sheet (kind, terminal line, bands); every fact read from EWF carries its origin (stored, EWF rule, estimated) | the EWF import fills the model of the sample project; all estimates live in one module | done |
| ENG-E5.2a | Moving joins no nets: the rule that moving, turning or mirroring a device joins no nets (connecting is the wire tool's job); wires that follow a moved device are routed clear of other nets (no piece along a foreign wire or over a foreign pin, none on a piece of the same net) | moving every device of the sample project joins no nets; following wires cause no refusals | done |
| ENG-E5.2b | Model operations: one typed operation set in `kxmodel` (place a device by library name, wire and wire run with their junctions, line, junction, text, figure; move with or without following wires; turn and mirror; delete; set tag, article, pin name, device text, free text, look; drawing order) and a store interface; the EWF session implements it; drawing, editing, AI tools and commands use it | a ratchet counts direct session writes and only falls (80 at the start); EWF bytes unchanged | done |
| ENG-E5.2c | Undo, proposal and AI on every store: undo steps and the AI proposal are id deltas that each store provides (`History`, `Undo`), with the same merge of a proposal with the user's work ([decision](../decisions/2026-12-10-undo-as-id-deltas-of-every-store.md)) | undo, redo and discarding a proposal next to the user's work give the same model on EWF and kloxy; EWF bytes unchanged | done |
| ENG-E5.2d | The rest of the operations: symbols with an identity (library and name, or a symbol defined by the project) so every device is placed by operation; paste, page operations, link devices; raw style values of the inspector and the company standard as looks; lists, cross references, contact mirrors and form fields derived by the store instead of refreshed by callers | domain crates write only through operations (the ratchet of direct session writes is 0) | done |
| ENG-E5.3 | kloxy store: `.kxp` folder of JSON Lines, canonical, atomic, sheets on demand, generated JSON schema | write, read and write again gives the same bytes | done |
| ENG-E5.4 | Conversion: EWF → kloxy with a report of the estimates, kloxy → EWF with a list of what is lost; "In kloxy umwandeln" in the app | sample project converts both ways with the same model | done |
| ENG-E5.5 | Checks on attributes: potentials carried through nets, PE on N, voltage mix, signal on the wrong input; disabled with a hint in EWF projects | each check finds a seeded fault on the sample project | done |
| ENG-E5.6 | Parity tests (below) | all four tests pass | done |
| ENG-E6 | Speed: incremental derived data, parallel readers, generated UI interface (crate cut moves to ARCH-4) | performance budgets met | dropped (continues in [TEMPO](../archive/tempo.md)) |

## Parity tests

| Test | Claim |
|---|---|
| Corpus | reading and writing EWF unchanged gives the same bytes |
| Round trip | EWF → kloxy → EWF gives the same model |
| Parity | the same operations on an EWF and a kloxy project give the same model and draw list |
| Rules | every operation keeps the invariants, also for random sequences |
