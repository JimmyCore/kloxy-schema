# Kloxy Schema CH · public baseline 1

Use this Swiss building automation profile to start a project, design original templates and
exercise Kloxy without a customer, company files, a provider or a live installation. It is a
Kloxy design proposal. The [work plan](../plans/checked-draft.md) owns implementation and approval.
The [reference jobs](schematic-integration.md#reference-jobs) define the end-to-end cases.

**Source check 2026-12-21.** Public full documents, publisher catalogue entries and Kloxy choices
have different authority. The examples are synthetic. The linked standards identify scope and editions.
No clause-level conformity, workshop approval or suitability for a particular site is asserted.

## Start a project

1. Pick the [standard sheet structure](../../kloxy/crates/kxcore/tests/it/ki/public_planning/standard.json) for a new project.
   The [compact variant](../../kloxy/crates/kxcore/tests/it/ki/public_planning/compact.json) exercises a second office configuration.
   Each file is a value for `generation.sheet_structure` in the
   [existing setting](../../kloxy/crates/kxcore/src/base/settings/catalog/project.rs).
   Apply one in an isolated company scope. Pin the version and review the difference before adoption.
2. Start with a brief below. Each JSON file contains the `target` and `rows` for
   [engineering_planning](../../kloxy/crates/kxcore/src/ai/tools/planning.rs).
   Read first with `{}`, set `revision` to the returned `planning_revision` and preview.
   Leave `token` out for a dry run. Re-read after any change. A proposal token belongs only to
   that preview. The agent can propose evidence. A planner confirms it.
3. Record the source, version, location, author, scope and units. Distinguish unspecified,
   proposed, conflicting, excluded and confirmed. Preserve the exact original value when a
   tool lacks its type. Ask only questions that affect the requested deliverable.
4. Keep one stable object identity across process, electrical, function, I/O and report views.
   Display tags, sheet numbers, client addresses and translations can change. Use the existing
   [planning model](plant-context.md) and [template bindings](../decisions/2026-12-10-typicals-are-drawings-bound-to-catalog-fields.md).
   These examples are agent inputs and sheet rules. They contain no finished KXS drawings,
   imported manufacturer symbols, purchased standards or approved protection designs.

## Five original briefs

The following constraints are authored test inputs. Public documents inform the examples.
Their project-specific values never become client requirements automatically.

| Brief and input | Expected proposal | Mutation that must be caught before issue |
|---|---|---|
| [H01 · heating](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating.json) | One mixed water group, one wired pump, a three-way mixing valve and separate flow and return sensors. Keep motor rating and valve command open. | Put the flow sensor upstream of mixing, bypass the pump feedback or use its command as status. |
| [L01 · ventilation](../../kloxy/crates/kxcore/tests/it/ki/public_planning/ventilation.json) | One air system with heat recovery, supply and extract fans, two boundary dampers, one bypass damper and two temperature sensors. Keep fan ratings, final drives and safety sequences open. | Swap supply and extract sensors or reuse one fan's feedback for both. |
| [K01 · cooling](../../kloxy/crates/kxcore/tests/it/ki/public_planning/cooling.json) | One chilled water coil circuit, two-way control valve and separate inlet and return temperatures. Valve authority, sizing and actuation need evidence. | Substitute the heating mixing topology or attach the return reading to a neighbouring branch. |
| [R01 · classrooms](../../kloxy/crates/kxcore/tests/it/ki/public_planning/rooms.json) | 24 planned rooms with heat, cooling, ventilation and CO₂ sensing. Room 07 explicitly excludes cooling. With all rooms matched and no other exceptions, 23 need cooling. | Invent the other room IDs, erase the exception or assume 24 independent valves from a schedule alone. |
| [H02 + L02 · combined](../../kloxy/crates/kxcore/tests/it/ki/public_planning/combined.json) | One heating coil with a water and an air side. A bus pump and a wired supply fan have different owners. Link the two sensor roles through the coil function. | Shorten both sensor IDs to T01, merge their media or invent a bus address. |

### From brief to drawing

For H01 the example process order is source supply → mixer hot inlet, consumer return → mixer
recirculation inlet, mixed outlet → pump → flow sensor → consumer → return sensor → return split.
Preserve the connection back to the source. Validate flow direction, ports and separation against
the chosen valve and design. Select the hydraulic variant before selecting any electrical typical.
The [Siemens hydraulics guide, §§1.4.1–1.4.7](https://sid.siemens.com/api/khub/documents/P9cqjqSZ5rBxnTPd7K0AJQ/content#page=16) and
[Belimo circuit comparison](https://www.belimo.com/mam/europe/Web/pics_images/belimo_auswahltabelle-hyd_grundschaltungen_a4_DE_de-ch.pdf) distinguish mixing, throttling and injection.
[IKZ's illustrated comparison](https://www.ikz.de/ikz-praxis-archiv/p0502/050204.php) is a secondary explanation for training.

For the H01 pump keep the hydraulic component and its motor explicitly related in the job.
Use the [symbol library views](../decisions/2026-12-21-symbol-classes-and-library-views.md) to find the drive
across sources. Keep motor protection separate. A pump symbol without a device class supplies
no evidence for a motor connection. Leave the supply and terminal mapping open until documented.
When the same motor appears twice, verify both placements refer to the intended device ID.

For L01 trace the outside air path to supply and the extract path to exhaust separately.
Represent recovery as a transfer between paths. Record the bypass route. Require the approved
operating sequence before deriving enable conditions. Use [Siemens BT 0096, chapters 4, 6 and 7](https://sid.siemens.com/api/khub/documents/Jn5pg2eh5e4HQ~fVpeLO0g/content#page=35)
for recovery, control sequences and protection topics. For R01 compare
[Siemens BT 0001, §3.8.5](https://sid.siemens.com/api/khub/documents/ho3sIEze5Hf4_QgsL08WMQ/content#page=32) with the actual occupancy and zone brief.
In H02 + L02 the coil transfers energy. The water sensor cannot prove the air temperature.

For the H01 **wired variant** use the following example signal contract only after review.
Point counts depend on the selected device. Count logical functions separately from physical channels.

| Role | Conditional obligation | Keep unresolved until supported |
|---|---|---|
| Pump command | A requested wired enable goes from a DO through the reviewed interface to the command input. | Drive type, switching device, protection and terminal IDs |
| Pump running | A separate run contact reaches the expected DI. A command echo fails this requirement. | Contact semantics, alarm delay, response to signal loss |
| Pump fault | Use an independent fault indication if the selected device and brief require it. | Polarity, isolation, alarm priority |
| Control valve | A modulating command uses an output supported by the actuator. A three-point variant needs a different interface. | Signal span, supply, travel and fail position |
| Valve feedback | Require a distinct input only where requested and supported. | Actual position signal, input scaling and load |
| Flow and return | Both measurements identify their exact process location. | Element, range, sensor input type, scaling and connection |
| Bus alternative | Replace only functions covered by an explicit object/register contract. | Device identity, segment, address, type, unit, access and failure behaviour |

A concrete negative case comes from [Belimo LR24A-SR, p. 1](https://www.belimo.com/mam/general-documents/datasheets/de-ch/belimo_LR24A-SR_datasheet_de-ch.pdf).
Its Y operating range and U position feedback are both 2–10 V and have different directions.
The [planning choices](../../kloxy/crates/kxproject/src/planning/decisions.rs) have a 0–10 V
option without an exact 2–10 V choice. Preserve the evidence outside that field and leave the
selection open until the exact range and controller scaling can be represented. Verify the actual
connection diagram before binding terminals. The [LR24A-MOD sheet](https://www.belimo.com/mam/general-documents/datasheets/de-ch/belimo_LR24A-MOD_datasheet_de-ch.pdf) documents
a different interface including BACnet MS/TP and Modbus RTU. A similar name cannot authorise a swap.

## Sheet and handover convention

The following sequence is a configurable Kloxy default inspired by
[UZH GA-Pflichtenheft 2024-2, §§7.1–7.3](https://www.ib.uzh.ch/dam/jcr%3A7cd8a25d-8472-4d09-9c89-512cfae46b18/Richtlinie%20GA-Pflichtenheft%20UZH%20V%202024-2.pdf#page=18).
It separates the package a planner needs from the seven sheet roles available in the
[current generator](../../kloxy/crates/kxsdk/src/standard/sheet_structure.rs).

| Group | Default arrangement | Evidence |
|---|---|---|
| Project | Cover, contents, plant register, revision, assumptions and legend | Project and issue IDs, scope, basis, profile version, unresolved decisions |
| Cabinet | Supply origin, auxiliary supplies, protective provisions, station overview, communication and bus topology where relevant | Source records, capacity, external connections, reservations and interfaces |
| Per plant | Plant cover, principle, power, control and field connections | Trace the media, device and feedback path across continuations and sheets |
| Handover | Equipment, materials, cables, terminals, I/O, bus objects, functional description, test cases and change register | Compare each output against the same saved revision and protected edits |

The JSON presets only schedule cover, contents and per-plant sheet roles. Both reserve a principle
page. Standard starts plants at 100 in steps of 100. Compact starts at 500 in steps of 50.
Skip occupied numbers and report exhaustion. Missing typicals remain visible. A reserved page
does not establish that anything on it is complete. Cabinet details and lists require separate
drawing parts or exports. Letter codes in these briefs are local examples.

Use the [existing settings precedence](../decisions/2026-12-10-standard-and-client-profiles.md).
Start from Kloxy defaults, select a standard edition, overlay company and client preferences,
then project choices. Show differences, locks and the source of each value. A project preference
cannot waive a safety obligation. An external owner profile is opt-in. Keep the
[Bern AKS, 19 November 2024](https://www.bvd.be.ch/content/dam/bvd/dokumente/de/agg/5_downloads-links/nachhaltig-bauen-und-bewirtschaften/anlagen_und_adressierungskennzeichnungssystem_aw.pdf) separate from the
[UZH designation concept 2024-1](https://www.ib.uzh.ch/dam/jcr%3A78bb1fdd-9c97-41c0-828f-a5471d45d51f/Richtlinie%20GA-Kennzeichnungskonzept%20UZH%20V%202024-1.pdf). The [UZH directory](https://www.ib.uzh.ch/de/diverses/richtlinien-uzh.html)
lists the designation concept and the project specification with different revisions.

## Public source register

PDF page numbers include front matter. Pin edition, page, finding, applicability, retrieval
date and source fingerprint when freezing a comparison. Keep authored examples separate
from source graphics. Verify rights before redistribution or model use.

| Source | What to compare | Limit |
|---|---|---|
| [BBL Bau 210d, 1 April 2025](https://www.bbl.admin.ch/dam/de/sd-web/GNTbwPVDhG7c/210d_Weisungen%20zu%20den%20Standards%20f%C3%BCr%20Geb%C3%A4udeautomation_GA_September-2022_mit%20Anhang.pdf#page=9), [index](https://www.bbl.admin.ch/de/downloads-bauten) | §§2.5.1–2.5.2 on pp. 9–10 connect functions, plant lists, points and descriptions. Use the date on the cover despite the older file name. | Federal owner specification. |
| [BBL pp. 103–106](https://www.bbl.admin.ch/dam/de/sd-web/GNTbwPVDhG7c/210d_Weisungen%20zu%20den%20Standards%20f%C3%BCr%20Geb%C3%A4udeautomation_GA_September-2022_mit%20Anhang.pdf#page=104) | Pressure maintenance, heating/cooling consumer, technical storage and metering. | Resolve actual equipment interfaces separately. |
| [BBL pp. 107–110](https://www.bbl.admin.ch/dam/de/sd-web/GNTbwPVDhG7c/210d_Weisungen%20zu%20den%20Standards%20f%C3%BCr%20Geb%C3%A4udeautomation_GA_September-2022_mit%20Anhang.pdf#page=107) | Compare two-stage and variable-speed ventilation, recirculating cooling and glycol recovery. | Each variant needs its own functional evidence. |
| [BBL pp. 111–114](https://www.bbl.admin.ch/dam/de/sd-web/GNTbwPVDhG7c/210d_Weisungen%20zu%20den%20Standards%20f%C3%BCr%20Geb%C3%A4udeautomation_GA_September-2022_mit%20Anhang.pdf#page=111) | Hot water, pressure boosting, wastewater pumps and treatment. | Extension examples outside the five briefs. |
| [KBOB building services, part 5](https://www.kbob.admin.ch/dam/de/sd-web/5eO43tsx-2po/20200120_KBOB-Empfehlung_Geb%C3%A4udetechnik_Publikation_DE.pdf#page=32) and [Canton Zurich](https://www.zh.ch/content/dam/zhweb/bilder-dokumente/themen/planen-bauen/hochbau/planungsgrundlagen/gebaeudetechnik/richtlinien-zur-geb%C3%A4udetechnik/rl-gt_gebaeudeautomation.pdf) | Compare point tests, handover documentation and owner expectations. | Simulation cannot demonstrate a physical end-to-end signal. |
| [Siemens TXM1.8U / TXM1.8U-ML, CM2N8173de_11](https://sid.siemens.com/api/khub/documents/2yPQQB9ExANCsvk2grdLAA/content#page=9) | Compare signal modes on p. 2 with the terminal examples on pp. 8–9. Check the configured point type, direction, offset and actual wiring separately. | A 0–10 V output capability alone cannot establish a correct 2–10 V application. |
| [Siemens RVD110 / RVD130, CE1N2381D, p. 11](https://sid.siemens.com/api/khub/documents/fx7Go1m9KqzZjowHHGC6uw/content#page=11) | Use the controller connection drawings to build a legacy retrofit case. Distinguish the pump, actuator and sensor circuits. | 2006 equipment example only. Never use it as a current installation rule. |
| [BACnet Interest Group Europe, EDE 2.3](https://www.big-eu.org/resources/) | Compare the exported engineering data against the published exchange template and import into a separate test target. | Parsing an EDE file proves no field response. |
| [BOPTEST hydronic heat pump](https://ibpsa.github.io/project1-boptest/testcases/ibpsa/testcases_ibpsa_bestest_hydronic_heat_pump/) and [multi-zone office](https://ibpsa.github.io/project1-boptest/testcases/ibpsa/testcases_ibpsa_multizone_office_simple_air/) | Independent topologies for a heat pump and a five-zone air system. | Public models do not specify panel wiring. |

## Edition and scope register

Check the applicable Swiss adoption, amendments, corrections, contract and project date
before enabling any mandatory rule. International publication alone cannot select a Swiss edition.

| Scope | Public issuer records | Interpretation |
|---|---|---|
| Representation and lists | [SIA 411:2016](https://shop.sia.ch/normenwerk/architekt/sia%20411/d/D/Product), [VDI 3814 part 4.1, 2019-01](https://www.vdi.de/mitgliedschaft/vdi-richtlinien/details/vdi-3814-blatt-41-gebaeudeautomation-ga-methoden-und-arbeitsmittel-fuer-planung-ausfuehrung-und-uebergabe-kennzeichnung-adressierung-und-listen) and [4.3, 2022-07](https://www.vdi.de/mitgliedschaft/vdi-richtlinien/details/vdi-3814-blatt-43-gebaeudeautomation-ga-methoden-und-arbeitsmittel-fuer-planung-ausfuehrung-und-uebergabe-ga-automationsschema-ga-funktionsliste-ga-funktionsbeschreibung) | Coordinate diagrams, identifiers, addresses, function lists and descriptions. Confirm contractual applicability. |
| Project and functions | [ISO 16484-1:2024](https://www.iso.org/standard/84890.html), [ISO 16484-3:2005](https://www.iso.org/standard/37205.html), [revision project](https://www.iso.org/standard/91799.html), [ISO 52120-1:2021](https://www.iso.org/standard/65883.html) | Link brief, functions and acceptance. Keep drafts and energy evaluation separate. |
| Designations | [IEC 81346-1:2022](https://webstore.iec.ch/en/publication/64021), [IEC 81346-2:2026](https://webstore.iec.ch/en/publication/75830), [ISO 81346-12:2018](https://www.iso.org/standard/63886.html) | IEC published part 2 on 14 December 2026, replacing the 2019 international edition. Preserve existing tags. Never relabel the shipped 2009 or 2020 profiles as 2026. |
| Documents | [IEC 81355-1:2024](https://webstore.iec.ch/en/publication/68281), [IEC 61082-1:2014](https://webstore.iec.ch/en/publication/4469) | IEC 81355-1 replaced IEC 61355-1:2008 and introduced ICC. Preserve imported DCC metadata. Require an approved mapping before conversion. |
| Symbols and connections | [IEC 60617 database](https://webstore.iec.ch/en/publication/2723), [IEC 61666:2010 + A1:2021](https://webstore.iec.ch/en/publication/69168), [IEC 62491:2008](https://webstore.iec.ch/en/publication/7102), [IEC 60445:2021 + A1:2026](https://webstore.iec.ch/en/publication/111816) | Check symbol rights and versions, terminals, wire labels and conductor identification separately. The shipped 2017 colour profile is historical. |
| Swiss installations | [Electrosuisse SN 411000:2025](https://www.electrosuisse.ch/de/nin-2025/), [corrections](https://www.electrosuisse.ch/de/nin-2025/corrigendum-nin-2025/), [amendment](https://www.electrosuisse.ch/wp-content/uploads/2026/04/NIN_2025_Amendment_Seiten_de.pdf) | Confirm applicable NIV and NIN versions with the electrical reviewer. |
| Assemblies | [IEC 61439-1:2020](https://webstore.iec.ch/en/publication/32338), [part 2:2020](https://webstore.iec.ch/en/publication/30043), [Swiss design verification form](https://www.electrosuisse.ch/wp-content/uploads/2024/05/Bauartnachweis-SN-EN-IEC-61439-2021d_V1.pdf) | Determine relevant part and national edition. Keep assembly verification separate from drawing checks. |
| Machinery | [IEC 60204-1:2016 + A1:2021](https://webstore.iec.ch/en/publication/71256) | Evaluate where the equipment falls within the machinery scope. |

## Rule evidence

These are Kloxy checks to specify and validate. For any normative claim record rule ID, applicable
object, approved edition and clause, method, expected and observed evidence, revision and reviewer.
A public catalogue record alone cannot establish clause compliance.

| Policy | Negative control | Treatment |
|---|---|---|
| CH-ID | Merge two objects by equal short tag. | Block the affected export until traced by stable identity. |
| CH-PATH | Substitute a label or crossing for a real path after reopen. | Reject missing or forbidden connections against independent expected endpoints. |
| CH-SIGNAL | Swap direction or drop a range offset. | Hold the assignment pending unit, range, scaling and device evidence. |
| CH-SHEET | Hide a reference at print scale. | Warn during authoring. Hold verification of unreadable required information. |
| CH-ISSUE | Keep the old terminal list after a revision. | Reconcile all lists to the same saved revision before acceptance. |
| CH-SCOPE | Claim a pass without an applicable clause or test. | Display the coverage gap. Continue unrelated checks and authoring. |

## Reproducible evaluation

The [offline results and five German test requests](../benchmarks/2026-12-21_public-planning.md)
separate structured input checks from future model evaluation.

Run the [public tests](../../kloxy/crates/kxcore/tests/it/ki/public_planning/mod.rs) from `kloxy/` with
`cargo xtask check --crate kxcore --filter ki::public_planning`. They use the existing
disposable project fixture. Run `cargo xtask check --crate kxcore --filter ki::messlatte`
for the separate offline tool references.

- **Development.** Give the agent only the request and necessary evidence. Target five families
  × four cases (valid, incomplete, conflicting, novel combination) × three storage paths
  × two clients. Report actual coverage. An identifier matrix alone is not 120 successful runs.
- **Unseen evaluation.** A separate reviewer creates different layouts and combinations,
  freezing expected results before seeing the candidate. Keep evaluation projects, near
  copies and answers out of retrieval, training and corrections. Public cases are never blind.
- **Reporting.** Compare first displayed proposal, repairs, save and reopen per family.
  Count failed tasks, wrong approvals, false blocks, questions, calls and correction effort.
  A deterministic replay gives no model score. Use the [paired protocol](../plans/checked-draft.md#measures)
  for authorised model runs. Keep field acceptance separate from public comparisons.
