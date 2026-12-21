---
id: PRJ
title: The whole project, not only the schematic
status: archived
summary: Project records, relationships and project-wide editing. Geometry was excluded from scope.
---

## Goal

A project is more than its schematic: several plants of several trades, the companies involved, offers and orders,
the device list, documents and their issue to others. Each fact is entered once, at the object that owns it, and
everything else refers to that object by id ([one source per fact](../decisions/2026-12-10-one-source-per-fact.md)).
A title block, a list column, an offer line or an export reads a field through the field catalog ([LIST-1](../archive/lists.md));
renaming a company or a plant changes it everywhere, and deleting something that is still used is refused with what
uses it.

Today a project has three header lines, free attributes, plant codes with names and settings in the sidecar. What is
missing, by object (project data stored with the project unless marked as company master data):

| Object | Fields | Refers to |
|---|---|---|
| Project | number, name, short name, ERP number, phase (SIA 112), status, dates (start, handover, warranty end), language, currency, VAT rate, standard and client profile, company standard version | site, parties, people |
| Site and buildings | site (address, postcode, place, canton, country, parcel and EGRID), buildings (name, EGID, address), floors, rooms (number, name, use), zones | IFC GUID where imported |
| Location | `++`/`+` code, kind (building, floor, room, cabinet, field), position in the building structure | site and buildings |
| Company (master data) | name, legal form, UID / VAT id, address, phone, e-mail, web, IBAN, trades, logo, ERP customer or supplier number | people |
| Person (master data) | name, function, e-mail, phone, company | company |
| Project party | role (client, client representative, architect, specialist planner HLKS / electrical, electrical installer, heating, ventilation, sanitary, refrigeration, building automation, supplier, utility, fire safety, operator, own company), contact persons, trade, contract | company, persons, order |
| Trade | code (H, L, K, S, E, G after AKS), BKP / eBKP-H number, name | profile |
| Plant | AKS code, name, trade, plant type, buildings and zones served, cabinet, automation station, status (planned, offered, ordered, in progress, commissioned), responsible party per scope | plant type (catalog), location, order |
| Cabinet | location, feed (network form, rated current, short-circuit current, upstream protection), control voltages, form, IP rating, rated data after EN 61439, manufacturer party | location, plants |
| Device / aggregate | tag (derived, read-only), function, article, quantity, location, plant; scope split: who supplies, mounts, wires and commissions (party per scope) | article (catalog), plant, location, parties |
| Offer | number, version, date, valid until, customer, positions, discount, VAT, status (draft, sent, accepted, declined); frozen when sent | customer party, plants |
| Offer position | text, NPK or own position number, unit, quantity (from the model or by hand), unit price (from the article master or by hand), source of quantity and price | plants, devices, articles |
| Order | number, customer, kind (contract, time and material, change order), scope (plants, offer positions), amount, dates, status; change orders linked to an offer version | offer, plants, party |
| Document | sheet, list, PDF, revision, sheet type and DCC, state (draft, checked, released) | plant, order |
| Issue | which documents in which revision went to which party, when, why (for approval, for execution, as-built) | documents, parties |
| Task | AI and planner tasks (exist) linked to the objects they touch | any object |
| Custom attribute | defined by the company per object kind: key, label, type, unit, choices, required, default, or derived from a field path | field catalog |

Fields from data models: every object kind and its relations are fields in one catalog with a path
(`plant.cabinet.location.code`, `offer.customer.company.uid`, `device.article.manufacturer.name`). Lists, title
blocks, offers, filters, exports and the SDK read the same paths. External models (master data, ERP, IFC, Excel,
BMEcat and ETIM features, AKS lists) come in through mappings onto catalog fields. They are either **linked** (kept by
key and source, shown live, missing ones flagged) or **frozen** (stored with source and time, compared on demand,
never refreshed silently: offer prices, issued revisions).

Architecture stays as it is: the project model is plain typed data with ids, operations and invariants, without
files or UI; stores and adapters below the ports of [DATA](../archive/master-data.md); rules in `kxsdk::rules`; undo and the AI
proposal as id deltas of every store ([undo](../decisions/2026-12-10-undo-as-id-deltas-of-every-store.md)). The model
lives in the new crate `kxproject` (format and data layer), and a project holds several schematics
([place of the project model](../decisions/2026-12-10-place-of-the-project-model.md)).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| PRJ-1 | Project model in `kxproject` (layer entry first): typed objects above with ids, references by id, operations, invariants (no dangling reference, no delete while in use, one owner per fact); no files, no UI | invariant tests: deleting a used party is refused with its uses, renaming a company shows in every reference; the layer check passes | done |
| PRJ-2 | Store and migration: the project file `.kxp` lists its schematics (EWF or kloxy) by relative path, and a schematic finds its project by searching upward ([project like a solution](../decisions/2026-12-10-project-like-a-solution.md)); today's header, attributes, plant names, functions and locations move from the sidecar into the project once, without loss; the sidecar keeps the project values a schematic received, and reconciling asks for each deviation; undo and proposal on the project store | an existing EWF project opens with all its data in the new model, a second schematic is added to it, and both save back unchanged | done |
| PRJ-3 | Companies and people as company master data behind a repository (address book), project parties as links; import from vCard, CSV and Excel | a company used in five projects is changed once and shows in all five | done |
| PRJ-4 | Field catalog over the project model and custom attributes per object kind (company standard); title blocks and lists read project fields | the title block shows client and installer from the parties; a company attribute "Garantie bis" appears in a list and a form | done |
| PRJ-5 | Building structure and plants: site, buildings, floors, rooms, zones; plants with trade, status and served areas; locations from the structure; IFC import of the structure | the structure of a sample IFC is imported and its rooms serve as locations | done |
| PRJ-6 | Scope split per device and plant (supply, mounting, wiring, commissioning by party) and the interface list | the interface list per trade is a list definition and matches the device list | done |
| PRJ-7 | Offers: positions with quantities from the model and prices from the article master, NPK numbers, frozen when sent, difference to the current model as basis for a change order | changing the sample project after sending shows the changed quantities against the sent offer | done |
| PRJ-8 | Orders and change orders: scope by plants and positions, status, link to offers; ERP adapter behind a port (read customers, write orders), Excel as the first adapter | an accepted offer becomes an order in one step; plants show "beauftragt" | done |
| PRJ-9 | Documents and issue: sheet types with DCC, release states, issue to parties with revision and reason; the issue list as a list definition | the issue list shows which party has which revision of each sheet | done |
| PRJ-10 | Project window: one tree (structure, plants, parties, offers, orders, documents) and tables from the list engine, links in both directions (from a plant to its sheets, offer positions, order, parties) | every object is reached in two clicks from the plant it belongs to | done |
| PRJ-11 | Agents on the project store: AI tools for address book, parties, structure, plants, attributes, offers and orders; their changes join the open proposal and are discarded or accepted with it | an agent adds a party and an offer position, discarding the proposal removes both | done |
| PRJ-12 | Undo of project changes on kloxy schematics (`.kxs`), as on EWF | a party added while a kloxy schematic is open is undone with Ctrl+Z | done |
| PRJ-13 | Offer quantities over all schematics of the project, EWF and kloxy; terminals counted per plant | an offer of a project with two schematics counts the devices of both | done |
| PRJ-14a | A renamed device with a single view keeps its scope exception: in EWF the rename keeps the device's tag record, so its id stays and the scope follower moves the exception | renaming a device on its only sheet keeps who wires it, by hand, by the path rule and in a list | done |
| PRJ-14b | IFC property sets: area, height and use of rooms and zones as linked attributes, missing ones flagged | a room of the sample IFC shows its area and height in the building window and in a list | done |
| PRJ-14c | IFC geometry: storey plans and room outlines as the background of locations ([representations](../decisions/2026-12-11-device-representations-and-3d.md)) | a storey of the sample IFC shows its rooms as a plan | dropped (3D and IFC geometry are set aside, no use for the schematic) |
| PRJ-15 | Live test of the project windows in the app (Adressbuch, Gebäude und Anlagen, Merkmale, Offerten und Aufträge, list editor) with its own APPDATA; rules (`kxsdk::rules`) on list cells | each window does its main flow once in the running app without error | done |
| PRJ-16 | Issue list and project tables as list definitions over project objects (documents, issues, offers, orders), so they appear in the list editor and in forms | the issue list is a definition that shows which party holds which revision of each sheet | done |
| PRJ-17 | Small gaps of the project windows: AI tools read documents and issues; the document code (DCC) is suggested from the sheet kind; a document without a sheet (report, function description) is held like a sheet | an agent answers which revision a party holds; a new circuit sheet gets its DCC without typing | done |

## Notes

- Plants, cabinets, stations and buses as the source of the generator are in [GEN](../reference/plant-context.md#equipment-selection); this plan adds
  the commercial and organisational side and shares the same objects.
- Tags stay derived from the sheet ([tags in the list grid](../decisions/2026-12-10-tags-in-the-list-grid.md)).
