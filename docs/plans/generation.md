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
  the generator follows is a setting ([SET](settings.md)), never a constant in the code.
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

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| GEN-1a | Engineering objects in the project file: aggregate, automation station, bus segment, bus device, network, consumer and field cable as kinds of `kxproject` with typed persistent ids, references, rules and catalog fields; the plant names its station, the cabinet its sections, a data point the bus device and value it reads; the project file (`.kxp`, and the own objects of a schematic without a project) holds them | a model with a plant, an aggregate on a Modbus segment, an MP-Bus segment, a network, a consumer and a field cable is saved and read again with the same bytes; what is still referenced is not deleted | done |
| GEN-1b | Take over what exists: `proj.aggregates.take` puts the aggregates of the schematic's plant model (EWF sidecar or kloxy `plant.json`) into the project, by plant code, in one undo step; ones the project has stay, differences are named | the six aggregates of the sample project are taken, read back unchanged, found again as the same, and undone in one step | done |
| GEN-1c | One owner of the aggregates: the project holds them and nothing else; the schematic's plant model is a view that adds the project's aggregates to the schematic's own records (principle labels, data point marks, retired numbers); every change of an aggregate (plant commands, typicals, reconcile, rename) is written to the project in the step of the command (project file, or the own objects of a schematic without one), undo and redo take both back; aggregates an older file still keeps in the schematic move to the project with the first change of an aggregate, or with `proj.aggregates.take` | the plant tree, rename, typicals and reconcile read and write the aggregates through the project; after the first change the schematic keeps none; undo gives the project file back byte for byte | done |
| GEN-1d | One owner of the stations: the PLC project's stations (identity, ports, modules) become `Station` objects and the project attributes join the head; the station tag follows the drawn symbol today, so this goes with the generator (GEN-7) | the PLC view reads stations from the project; no second copy of a station exists | open |
| GEN-2 | Capture in the app: tables for plants, aggregates, data points, bus segments, bus devices and stations (edit in cells, many rows at once by pasting from Excel), copy plant, Excel/CSV round trip of all tables with remembered column mapping; "new plant from a plant type with options" moves to GEN-3, where the plant types are made | the sample project's plants are entered without drawing; export, edit in Excel, re-import gives the same model | done |
| GEN-3 | Plant types and derivation: plant types in the catalog (aggregates with options) and a new plant made from a type with its options; connection per aggregate (conventional or a bus kind) chooses data points from the template or the device profile; AKS addresses, BACnet instances (first instance is a setting) and consumer data (power, voltage, start) derived from parameters, the article and the device profile; completeness per plant ("Was fehlt") | "Heizgruppe gemischt" gives the expected data points once with a conventional pump and once with a Modbus pump; every missing value is listed | done |
| GEN-3b | Editors in the catalog window for plant types (options, aggregates with article and bus article) and device profiles (values with address, type and scaling), with the check of the catalog beside them; until then the entries are files in the catalog folder | a plant type with a pump option and a Modbus profile are made and saved in the app and give the plant of GEN-3 | open |
| GEN-4 | Typicals as data, the format and filling: one catalog entry kind for a typical (parts that name a package, a field device or a macro; options that switch parts; texts, article, signal and channel with placeholders named like the engineering table columns; bound to aggregate types and variants), filled from the model for one aggregate with what is unknown reported, never guessed; the company `Typicals/*.json` files and the built-in typicals read as the same type | a typical of a pump feeder is filled for a pump of the sample project (tag, power, article, command address) and the unfilled placeholders are listed; the built-in typicals and a company file give the same parts as before | done |
| GEN-4b | The principle typicals (symbols, pipes, notes) as data in the typical format and placed from it; a part kind for a macro. Placing a typical for an aggregate (kit, field feeder, macro, unit chain) with the filled texts, article and channel is the generator's job (GEN-7); the AI tool `build_typicals` reading the same type belongs to the AI package | the built-in principle typicals are catalog entries that pass the catalog check and place with the same result as before | done |
| GEN-5 | Typicals from drawings, the core: a hand-drawn group is saved as a typical (the drawing as a company macro, one macro part in the catalog); texts that say what the model knows about the aggregate it was drawn for become placeholders; the typical draws the same circuit for another aggregate with its own texts, in one undo step; coverage per aggregate (which have a typical, which are drawn by hand) | a hand-drawn pump feeder becomes a typical and draws the same circuit for another pump with its own data | done |
| GEN-5b | The command "Als Baustein speichern" (replaces saving a macro), the window to check the proposed placeholders and the coverage view, in the app | the command saves from the selection and the coverage is shown per plant | open |
| GEN-6 | Sheet structure and slots: project structure in the company standard (sheet order, sheet templates with paths and bands, what goes per plant, per cabinet and per bus segment), slot allocator (free paths, wrap to a new sheet, order by plant and aggregate) | the sheets of the sample project are laid out in the standard order, without overlap, the same on every run (the planner; GEN-7 draws the planned sheets, GEN-8 adds cabinet and bus segment) | done |
| GEN-7 | Generate one plant (protection device, switching device and cable type of each consumer are chosen here, with the cables): model → proposal with sheets, typicals, rails, I/O channel assignment for conventional points, terminals and cables numbered, cross references, principle diagram from the plant typical; every generated object carries its origin | one conventionally wired plant of the sample project generated passes the check gate with no new findings; the same model gives the same bytes (drawn so far: sheets, kits, field feeders, their texts and articles, and the origin of every part in the project file; the I/O channel assignment waits for GEN-1d, the principle diagram and the cross references are the next step) | active |
| GEN-8 | Buses and networks: bus kinds and device profiles as master data; segments with addresses given by rule; checks per bus kind (devices per segment, address range and duplicates, termination at both ends, length, supply load on MP-Bus); bus lines drawn as a chain from device to device with terminals, termination and supply, Ethernet as star with switch ports; bus, address, Modbus register and IP lists | a ventilation plant with a Modbus frequency converter, MP-Bus dampers and an M-Bus meter is generated; a ninth MP-Bus device on one segment, a duplicate Modbus address and a missing termination are findings (rules, checks, address assignment and the address and register lists so far; drawing the bus lines follows) | active |
| GEN-9 | Regenerate with hand changes: three-way comparison by origin (last generated, current, new), objects deleted by hand stay deleted, conflicts as findings, result as one proposal | add a sensor, raise the pump power, move a terminal by hand, move a bus device in the line: regeneration draws the sensor, changes the protection device, renumbers the bus chain and keeps the moved terminal (the comparison is built in `kxsdk::plant::regenerate`; `Workspace::engineering_regenerate` draws kits and field feeders from it in one undo step; bus renumbering and parts of other kinds follow) | active |
| GEN-10 | Whole project: cabinet sheets (feed, control voltage, PLC stations, card overview, gateways, network), all plants, lists and exports (terminals, cables, parts, data points, EDE, bus and address lists) in one command; state per plant (entered, complete, generated, released) | the sample project is generated from its model alone and compared with the hand-drawn version: differences listed and explained (built: `Workspace::engineering_generate_project` draws every complete plant and regenerates drawn ones, `Document::engineering_plant_states` gives entered/complete/generated; cabinet sheets, the released state and the lists and exports in one command are open) | active |
| GEN-11 | Agents on the model: the capture agent fills the model from plant lists, data sheets, Modbus register tables, principle diagrams and tenders; agents change the model and call the generator instead of drawing; the schema plan is the engineering model | a list with three plants and a data sheet PDF become a model and generated sheets in under ten tool calls; benchmark task added | open |
| GEN-12 | Take over existing schematics: plants, aggregates, data points, channels and bus devices read from a hand-drawn project into the model, with what could not be matched listed; afterwards the project can be regenerated | the sample project's hand-drawn version gives the same model as the one entered in GEN-2, apart from listed differences | open |

## Implementation and remaining acceptance work

- The catalog editor saves checked plant types and device profiles. In the plant model, Generierung und Bausteine
  previews selection bindings, shows coverage, runs one or all plants and lists unmatched parts. The old standalone
  macro command is still available.
- Batch capture, preview, generation and regeneration use the proposal history. The generator places drawing and
  principle parts, fills free PLC channels and keeps manual changes. Article-backed consumer defaults fill gaps only.
  Automatic protection sizing, physical terminal and cable routing and verification of all cross references remain open.
- The takeover recognises named sheet functions and matches stations by placement or tag. It reports unknown types,
  ambiguous channels and missing values. Complete equivalence to the hand-drawn project is still to be measured.
- Project runs include cabinet, station, network and segment overviews. Segment renumbering is explicit. An overview
  is a diagram of the order, not a wiring drawing of terminals, supplies and Ethernet switch ports. The latter is
  still open. The optional export creates a new folder with the workbook, lists, BACnet rows and unmatched EDE keys.
  Release records are conservative and expire on changes to the project model.
- The three-plant capture test uses structured inputs. End-to-end extraction from a PDF and a reviewed comparison to
  the sample installation have not been established.

## Notes

- Decisions to take first: [source and hand changes](../decisions/2026-12-09-generated-schematic-and-hand-changes.md),
  [typical format](../decisions/2026-12-09-typical-format.md),
  [scope against AGENT and GA](../decisions/2026-12-09-generation-scope.md).
- Order: GEN-1 to GEN-5 need only today's engine and can start beside ENG-E5. GEN-7 and GEN-8 need potentials, cables
  and signals as attributes ([ENG](../archive/engine.md) E5.1); GEN-9 needs persistent ids and origins stored with the project
  (E5.2, E5.3).
- Plant types, bus kinds, device profiles, typicals and the sheet structure are company master data and go behind
  the repositories of [DATA](../archive/master-data.md); generator and typicals are part of the public interface of
  [SDK](../archive/sdk.md), so a company automation can run "on new aggregate, place its typical".
- Already built and reused: catalog with aggregate types, data point templates and the `BUS` channel (`kxcatalog`),
  plant model and reconciliation (`kxsdk::plant`), kits and field feeders (`kxsdk::wiring`), principle typicals
  (`kxsdk::principle::typical`), unit chains (`kxplant::chain`), automatic channel assignment (`kxplc::assign`),
  tag rule by path, lists, versions and the proposal beside the user's work.
