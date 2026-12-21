---
id: GEN
title: Schematics generated from the engineering model
status: ready
---

## Goal

The planner enters what a project is (plants, aggregates, data points, cabinets, buses, addresses) once, and the
schematic is generated from it: sheets, devices, terminals, cables, I/O channels, bus lines, cross references,
principle diagram and lists. Drawing by hand stays possible everywhere and survives the next generation. A company
gets there step by step: every typical it adds automates one more part, and the app shows which parts are still drawn
by hand.

Principles:

- **The engineering model is the source, the schematic is a view.** A pump is entered once; its feeder, its data
  points, its bus address, its line in the data point list and its symbol in the principle diagram follow from it.
- **Every way a data point reaches the automation station is modelled:** conventionally wired to an I/O channel, or
  as a point of a bus device (Modbus RTU and TCP, MP-Bus, M-Bus, KNX, DALI, BACnet MS/TP and IP, other Ethernet
  protocols). How an aggregate is connected is one of its parameters; data points, typical variant, cable and lists
  follow from it.
- **The generator is deterministic and has no AI.** Same model, same company standard, same typicals give the same
  sheets. The AI fills and changes the model (from documents, lists, prompts); the generator draws.
- **The company standard decides how it looks**, in three kinds of data: sheet structure (which sheets in which order,
  sheet templates with paths and bands), typicals (one circuit per aggregate type and variant) and rules. Every rule
  the generator follows is a setting ([SET](../archive/settings.md)), never a constant in the code.
- **Generated objects know where they come from** (model object, typical, version). Regenerating draws only the
  difference, as a proposal; what the planner changed by hand stays and is reported where it conflicts.
- **Missing data does not block.** A gap becomes a placeholder and a finding ("Was fehlt"), never a silent guess.

Engineering model (project data, stored with the project; master data stays in the catalog, see [DATA](../archive/master-data.md)):

| Object | Holds | Comes from |
|---|---|---|
| Project | head data, site address, company standard, tag rule, AKS profile | project dialog, company defaults |
| Location | building, floor, room, cabinet place (`++`, `+`) | entered or imported |
| Cabinet | feed (network form, rated current), control voltages, sections, automation stations, gateways, switches | entered, cabinet typicals |
| Automation station | PLC type, modules, I/O channels, communication ports (RS-485, MP-Bus, M-Bus, Ethernet), BACnet device | entered or proposed from the data points |
| Plant | code (`=H12`), name, plant type and options, cabinet, station | plant type of the catalog |
| Aggregate | AKS code and number, aggregate type, parameters (drive, power, voltage, signal, connection), article, location | plant type, then edited |
| Data point | AKS address, function, I/O class or bus value, signal, text, alarm class; connection: an I/O channel or a point of a bus device; BACnet object and instance towards the building management | derived from aggregate type, connection and article, then edited |
| Bus segment | bus kind, port of the station or gateway, devices in line order, termination, supply on the bus cable, cable type, length | entered or derived from the bus devices of a plant |
| Bus device | address (Modbus unit id, MP-Bus address, M-Bus primary address, KNX individual address, DALI short address, IP address), segment and position, device profile | article of the aggregate; addresses given by rule |
| Network | switches and ports, IP addresses, subnets and VLANs | entered, derived from the Ethernet devices |
| Consumer | power, voltage, start type → protection, switching device, cable | derived from aggregate parameters and article |
| Field cable | from cabinet terminal to field device, or from bus device to bus device; type from signal or bus kind | derived, numbered by the tag rule |

Master data added for buses: **bus kinds** with their limits (devices per segment, address range, length, termination,
cable, supply on the line, topology line or star) and **device profiles** per article (Modbus registers with function
code, data type and scaling; MP-Bus values; M-Bus records; KNX group objects; BACnet objects). A device profile turns
an aggregate on a bus into its data points the way a data point template does for conventional wiring.

Levels of automation a company climbs, one per typical it adds:

| Level | The planner | The app |
|---|---|---|
| 0 | draws everything | checks |
| 1 | places kits and field feeders | draws a group in one step (exists) |
| 2 | places a typical for an aggregate | fills texts, channel or bus address and article from the model |
| 3 | enters a plant | draws the plant's sheets |
| 4 | enters the project or imports the list | draws the whole project with cabinet, buses and lists |
| 5 | changes the model | redraws only the difference, keeps hand changes |

## Offline capture and bus evidence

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

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| GEN-1a | Engineering objects in the project file: aggregate, automation station, bus segment, bus device, network, consumer and field cable as kinds of `kxproject` with typed persistent ids, references, rules and catalog fields; the plant names its station, the cabinet its sections, a data point the bus device and value it reads; the project file (`.kxp`, and the own objects of a schematic without a project) holds them | a model with a plant, an aggregate on a Modbus segment, an MP-Bus segment, a network, a consumer and a field cable is saved and read again with the same bytes; what is still referenced is not deleted | done |
| GEN-1b | Take over what exists: `proj.aggregates.take` puts the aggregates of the schematic's plant model (EWF sidecar or kloxy `plant.json`) into the project, by plant code, in one undo step; ones the project has stay, differences are named | the six aggregates of the sample project are taken, read back unchanged, found again as the same, and undone in one step | done |
| GEN-1c | One owner of the aggregates: the project holds them and nothing else; the schematic's plant model is a view that adds the project's aggregates to the schematic's own records (principle labels, data point marks, retired numbers); every change of an aggregate (plant commands, typicals, reconcile, rename) is written to the project in the step of the command (project file, or the own objects of a schematic without one), undo and redo take both back; aggregates an older file still keeps in the schematic move to the project with the first change of an aggregate, or with `proj.aggregates.take` | the plant tree, rename, typicals and reconcile read and write the aggregates through the project; after the first change the schematic keeps none; undo gives the project file back byte for byte | done |
| GEN-1d | One owner of the stations: the PLC project's stations (identity, ports, modules) become `Station` objects and the project attributes join the head; the station tag follows the drawn symbol | the PLC view reads stations from the project; no second copy of a station exists | done |
| GEN-2 | Capture in the app: tables for plants, aggregates, data points, bus segments, bus devices and stations (edit in cells, many rows at once by pasting from Excel), copy plant, Excel/CSV round trip of all tables with remembered column mapping; "new plant from a plant type with options" moves to GEN-3, where the plant types are made | the sample project's plants are entered without drawing; export, edit in Excel, re-import gives the same model | done |
| GEN-3 | Plant types and derivation: plant types in the catalog (aggregates with options) and a new plant made from a type with its options; connection per aggregate (conventional or a bus kind) chooses data points from the template or the device profile; AKS addresses, BACnet instances (first instance is a setting) and consumer data (power, voltage, start) derived from parameters, the article and the device profile; completeness per plant ("Was fehlt") | "Heizgruppe gemischt" gives the expected data points once with a conventional pump and once with a Modbus pump; every missing value is listed | done |
| GEN-3b | Editors in the catalog window for plant types (options, aggregates with article and bus article) and device profiles (values with address, type and scaling), with catalogue validation | a plant type with a pump option and a Modbus profile are made and saved in the app and give the plant of GEN-3 | done |
| GEN-4 | Typicals as data, the format and filling: one catalog entry kind for a typical (parts that name a package, a field device or a macro; options that switch parts; texts, article, signal and channel with placeholders named like the engineering table columns; bound to aggregate types and variants), filled from the model for one aggregate with what is unknown reported, never guessed; the company `Typicals/*.json` files and the built-in typicals read as the same type | a typical of a pump feeder is filled for a pump of the sample project (tag, power, article, command address) and the unfilled placeholders are listed; the built-in typicals and a company file give the same parts as before | done |
| GEN-4b | The principle typicals (symbols, pipes, notes) as data in the typical format and placed from it; a part kind for a macro. Placing a typical for an aggregate (kit, field feeder, macro, unit chain) with the filled texts, article and channel is the generator's job (GEN-7); the AI tool `build_typicals` reading the same type belongs to the AI package | the built-in principle typicals are catalog entries that pass the catalog check and place with the same result as before | done |
| GEN-5 | Typicals from drawings, the core: a hand-drawn group is saved as a typical (the drawing as a company macro, one macro part in the catalog); texts that say what the model knows about the aggregate it was drawn for become placeholders; the typical draws the same circuit for another aggregate with its own texts, in one undo step; coverage per aggregate (which have a typical, which are drawn by hand) | a hand-drawn pump feeder becomes a typical and draws the same circuit for another pump with its own data | done |
| GEN-5b | The command "Als Baustein speichern" (replaces saving a macro), the window to check the proposed placeholders and the coverage view, in the app | the command saves from the selection and the coverage is shown per plant | done |
| GEN-6 | Sheet structure and slots: project structure in the company standard (sheet order, sheet templates with paths and bands, what goes per plant, per cabinet and per bus segment), slot allocator (free paths, wrap to a new sheet, order by plant and aggregate) | the sheets of the sample project are laid out in the standard order, without overlap, the same on every run (the planner; GEN-7 draws the planned sheets, GEN-8 adds cabinet and bus segment) | done |
| GEN-7 | Verify one conventionally wired plant | With GEN-13, generate protection, switching, rails, I/O, cables, terminals, cross references and principle sheets from a fixed model. Compare origins, named endpoints, assignments and bytes on repeat. No new findings. | open (check) |
| GEN-8 | Buses and networks: bus kinds and device profiles as master data; segments with addresses given by rule; checks per bus kind (devices per segment, address range and duplicates, termination at both ends, length, supply load on MP-Bus); bus lines drawn as a chain from device to device with terminals, termination and supply, Ethernet as star with switch ports; bus, address, Modbus register and IP lists | a ventilation plant with a Modbus frequency converter, MP-Bus dampers and an M-Bus meter is generated; a ninth MP-Bus device on one segment, a duplicate Modbus address and a missing termination are findings | done |
| GEN-9 | Regenerate with hand changes: three-way comparison by origin (last generated, current, new), objects deleted by hand stay deleted, conflicts as findings, result as one proposal | add a sensor, raise the pump power, move a terminal by hand, move a bus device in the line: regeneration draws the sensor, changes the protection device, renumbers the bus chain and keeps the moved terminal | done |
| GEN-10 | Compare the generated project with the reference | After GEN-7 generate the whole project from the model alone. Compare cabinet, network, plant sheets, states, terminal, cable, parts, point, EDE and bus exports with the frozen reference. Keep object IDs and unmatched endpoints for GEN-14. | open (check) |
| GEN-11 | Measure document capture on the three-plant PDF task | Reuse AI-10a. The model extracts the rated power from the attached data sheet, captures exactly three plants and generates their sheets in fewer than ten tool calls. Reopen and compare actual values and origins. Report wrong values and missing sources. | open (live) |
| GEN-11a | Extend capture tests for registers, drawings and tenders | Add source-specific examples for a Modbus register table, principle diagram and tender to the capture and benchmark paths. Check the cited location and value against known input, including a conflicting option and missing evidence. Preserve provenance through preview and apply. Block unresolved conflicts without edits. Keep extraction separate from validation of supplied fields. | done |
| GEN-12 | Verify takeover against the independently entered model | After GEN-12a and GEN-13 compare plants, aggregates, stations, points, channels and buses with the GEN-2 reference. Regenerate from a copy, list unmatched objects and compare differences for GEN-14. | open (check) |
| GEN-12a | Recover bus assignments from hand-drawn schematics | Start with a drawing without pre-existing bus records. Test which devices, segments, addresses and point links can be recovered from explicit drawing evidence. Extend takeover for missing mappings. Report ambiguous or duplicate evidence with object IDs, preserve manual assignments and verify repeat, undo and reopen for KXS and linked EWF. | done |
| GEN-13 | Supply the company catalogue and reference model | Provide the approved hand-drawn sample, independent model, company typicals, device profiles, equipment ranges and expected pin groups. Pin versions and list uncovered variants before comparing generated results. | open (data) |
| GEN-14 | Review physical wiring and project differences | An electrical planner reviews GEN-7, GEN-10 and GEN-12 differences against the original installation, including routes between plants, conductor pin assignments and equipment suitability. Record accepted exceptions and send reproducible defects to the owner. | open (review) |

## Existing implementation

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
- GEN-11 accepts a schedule and option evidence from additional documents in one `engineering_capture` call.
  Each evidence item identifies a plant code, catalogue key, value and source. Preview validates the scope and
  catalogue without opening a proposal. The review separates cited values from defaults and unspecified options.
  Conflicting sources stop the batch before creation. Resolve the discrepancy with the planner and resubmit.
  The tool records agent-supplied citations in its answer. It does not independently verify document contents.
- The offline `anlagenliste` benchmark attaches a pump PDF and uses four reference calls for three plants.
  It checks the rated power on each generated device on a sheet absent from the initial snapshot. A live model run is required to measure PDF interpretation.
- GEN-10 exports the run as `Generierung.json` alongside the lists. Each plant has its entry state,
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
  GEN-12a must distinguish recovered drawing evidence from defaults or previously stored project records.

## Notes

- Follow the decisions on [ownership](../decisions/2026-12-09-generation-scope.md),
  [hand edits](../decisions/2026-12-09-generated-schematic-and-hand-changes.md) and
  [typicals](../decisions/2026-12-10-typicals-are-drawings-bound-to-catalog-fields.md).
  Use the [internal SDK](../decisions/2026-12-16-sdk-for-the-agents-not-for-customers.md) for shared operations.
- Already built and reused: catalog with aggregate types, data point templates and the `BUS` channel (`kxcatalog`),
  plant model and reconciliation (`kxsdk::plant`), kits and field feeders (`kxsdk::wiring`), principle typicals
  (`kxsdk::principle::typical`), unit chains (`kxplant::chain`), automatic channel assignment (`kxplc::assign`),
  tag rule by path, lists, versions and the proposal beside the user's work.
