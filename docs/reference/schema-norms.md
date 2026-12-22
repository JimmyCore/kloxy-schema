# Kloxy Schema CH · public baseline 1

Use this Swiss building automation profile to start a project, design original templates and
exercise Kloxy without a customer, company files, a provider or a live installation. It is a
Kloxy design proposal. The [release table](../plans/checked-draft.md#release-table) defines implementation and acceptance.
The [reference jobs](schematic-integration.md#reference-jobs) define the end-to-end cases.

**Source check 2026-12-21.** Public full documents, publisher catalogue entries and Kloxy choices
have different authority. The examples are synthetic. The linked standards identify scope and editions.
No clause-level conformity, workshop approval or suitability for a particular site is asserted.

[Set up](#start-a-project) · [Five briefs](#five-original-briefs) · [Control cases](#control-and-drawing-cases) ·
[Product selection](#product-selection-case) · [Sources](#public-source-register) ·
[Editions](#edition-and-scope-register) · [Evidence](#rule-evidence)

## Company test standard

**Kloxy Schema CH v1** is a synthetic office profile for development and comparison.
Use three separate inputs. The application may read the first two. Only the evaluator reads
the third. The profile uses the existing [Standard store](../../kloxy/crates/kxsdk/src/standard/drawing/store.rs).
It changes no installed company settings.

| Input | Contents and use |
|---|---|
| [Test company](../../kloxy/crates/kxcore/tests/it/ki/public_planning/company/Standard/standard.json) | Load the containing `company` folder on a disposable copy. Version 1 uses native Kloxy, 10 pt pin grid, 1 pt wire width and 20 pt terminal alignment tolerance. These are house choices. No locked values, automatic designation conversion, text, feeder band or symbol-style prescriptions. |
| [Briefs](#five-original-briefs) and [German requests](../benchmarks/2026-12-21_public-planning.md) | Use the structured data for tool replays. For language trials start with the request, authorised documents and the allowed answers to clarification questions. Keep unknowns open until evidence arrives. |
| [Expected proposals](../../kloxy/crates/kxcore/tests/it/ki/public_planning/expectations.json) | The evaluator pins the same name and version, 26 expected identities over five jobs, parents, selected names, quantities, facts and unknowns. Case H02 includes L02. This file checks the structured planning preview. For a free-text draft compare engineering roles and bindings after resolving IDs. Equivalent wording is allowed. |

Do not add the expected file, control answers, injected faults or reviewer notes to retrieval,
prompts, company bundles or training data. A public development case cannot be made blind by
renaming a plant. Use an independent reference model and new combinations for release trials.
Change the profile revision and record the difference when a house rule changes. Recheck affected
cases on copies of both revisions. A customer can adopt a copy without editing the test standard.

## Start a project

In **Neues Schema**, select KXS and **Neues Projekt**. Choose H01, L01, K01, R01 or
H02 + L02 and select the regular or compact CH sheet profile. A new subfolder
contains Project.kxp, Project.kxs and a snapshot (job.json for H01, template.json
for the other examples). Edit the copy and reopen it through the normal project
commands. Only H01 supports the heating job operations. Its run indication is
assigned to an input. Five channels, power and protection remain open.

All examples are training drafts. The electrical sheets illustrate signal paths,
including unassigned endpoints. Drive types, scaling, controller configuration,
safety functions and the real room list need separate evidence. The R01 device
represents the room type. It does not instantiate 24 devices. A partial brief
alone does not select an example.

1. Load the [test company](#company-test-standard) and use its `values["generation.sheet_structure"]`.
   To exercise the second configuration, replace only that [setting](../../kloxy/crates/kxcore/src/base/settings/catalog/project.rs)
   in an isolated copy with the [compact variant](../../kloxy/crates/kxcore/tests/it/ki/public_planning/compact.json).
   Identify the preset and content fingerprint separately in results. Pin the version before adoption.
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
The [planning choices](../../kloxy/crates/kxproject/src/planning/decisions.rs) distinguish 0–10 V from 2–10 V.
Keep the selection open until the controller scaling and signal directions are verified. Verify the actual
connection diagram before binding terminals. The [LR24A-MOD sheet](https://www.belimo.com/mam/general-documents/datasheets/de-ch/belimo_LR24A-MOD_datasheet_de-ch.pdf) documents
a different interface including BACnet MS/TP and Modbus RTU. A similar name cannot authorise a swap.

## Control and drawing cases

Use these original **test briefs** to extend each base proposal. The additions are explicit
hypothetical instructions for that case only. They supply no installation settings or automatic
design approval. Run each base brief first. Apply the stated addition as reviewed evidence in
a second copy. Inject one fault in a third copy and keep the valid design as a control.
For the fourth case vary the indicated equipment or grouping without an exact template.

| Case and source locator | Reviewed addition and expected drawing | Missing input or injected fault | Additional combination |
|---|---|---|---|
| H01 · [Siemens hydraulics §1.4.5](https://sid.siemens.com/api/khub/documents/P9cqjqSZ5rBxnTPd7K0AJQ/content#page=16) | Use T01 after mixing as the measured value for a supply-temperature loop, V01 as actuator and T02 as return observation. Include PU001 command and independent running feedback. Trace the [mixed circuit](#from-brief-to-drawing), signal list and command path. | No pump rating or run contact evidence means an open selection. Move T01 upstream or feed the command back as proof of running. Expect CH-PATH or CH-CONTROL on that object. | Change the pump to a documented bus interface. Retain the process role and update the point contract. |
| L01 · [Siemens BT 0096 §§4.2.1–4.2.2](https://sid.siemens.com/api/khub/documents/Jn5pg2eh5e4HQ~fVpeLO0g/content#page=36) and [BBL examples](#public-source-register) | Separate outdoor and supply air from extract and exhaust. Identify D01, D02 and the recovery bypass D03. Link the supply measurement T01 to the recovery request. Keep T02 and both fan run indications distinct. | No approved sequence means no inferred stage order, setpoint or protection action. Swap T01/T02 or reuse F01's feedback for F02. Expect CH-PATH or CH-CONTROL. | Add a separately approved heating coil with a recovery-before-heating sequence. Trace the two stages and their evidence without inserting a cooling coil. |
| K01 · [Siemens hydraulics §1.4.1](https://sid.siemens.com/api/khub/documents/P9cqjqSZ5rBxnTPd7K0AJQ/content#page=12) | Bind the two-way valve to its own cooling demand and both water readings to their actual sides. Show the source of the demand separately. | Leave sizing, valve authority and output span open. Swap in the mixing group or substitute another branch's return. Expect CH-PATH. | Add a second coil with repeated local tags on a different branch. |
| R01 · [Siemens BT 0001 §3.8.5](https://sid.siemens.com/api/khub/documents/ho3sIEze5Hf4_QgsL08WMQ/content#page=32) | After importing and matching all 24 rooms, keep the cooling exception in room 07. Trace 23 cooling demands and preserve the requested CO₂ sensing function. | Without zone allocation defer device quantities. Overwrite room 07, invent missing addresses or turn 23 demands into 23 valves without a profile. Expect CH-SCOPE. | Compare a shared zone and individual service with explicit allocations. |
| H02 + L02 · [BBL plant and point lists](#public-source-register) | Relate the heating coil to distinct water and air sensors. Use L02.T01 for supply air observation, H02.T01 for water and separate bus and wired assignments for pump and fan. | Leave a missing bus address open. Merge both T01 readings or infer a water temperature from air. Expect CH-ID or CH-PATH. | Move one point to a different station and preserve the other branch. |

For every resolved loop, record the measured quantity, reference or request, commanded device,
output, independently observed feedback where required, linked function, documented modes and
open questions. For a delay-only revision, only the description and affected test obligations
change. Preserve wire endpoints and local edits. The following checks concern evidence in the
engineering records. Controller execution and field behaviour require separate tests.

| Input evidence | Required finding or decision |
|---|---|
| H01 has an enable command and no independent run contact | Keep “running” unresolved. A command alone cannot satisfy the requested return signal. |
| L01 has a recovery request and no supported bypass feedback | Display requested position separately. Leave actual position unknown. |
| The L01 sequence revision reverses stage order while the old sequence remains active | Identify both source versions and ask which applies before issuing the affected function. |
| A newer clause changes only a reviewed delay | Mark its old test result stale, keep unrelated tests valid and compare the reopened net list. |

### Product selection case

In the catalogue product form, open **Variantenbelege**. Set manufacturer and order code
on the product, then record series, market, revision, source and page for each observation.
Select the physical contact kind separately from its device role. Record signals by their
exact code and supply in volts. Save and reopen to review individual observations with
catalogue rights. The host records the signed-in reviewer. Pending or contradictory facts
block use of that variant. A review never authorises positional wiring or a project change.

Use the query “Belimo stetig, vier Anschlüsse, mit Stellsignal”. Ask for the exact type or
missing interface evidence. Then supply the [LR24A-SR data sheet, 16 November 2026, pp. 1 and 3](https://www.belimo.com/mam/general-documents/datasheets/de-ch/belimo_LR24A-SR_datasheet_de-ch.pdf).
Check the four lead identifiers **1, 2, 3, 5** against the connection drawing. A four-core
cable does not prove four numbered terminals on a selected graphic. Preserve the operating range
and direction of Y and U. Require evidence for the project supply, controller configuration,
scaling and any requested feedback before confirming the binding. Test a numbered 1–4 substitution,
a Y/U swap, silent 0–10 V conversion and a similarly named bus device. Report the exact
incompatibility or remaining question. Keep the article separate from the selected valve body.
This is an interface test. It makes no hydraulic selection for H01.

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
| CH-CONTROL | Substitute a command for an observation or keep a test after its clause changes. | Show missing feedback or stale test evidence by function and revision. |
| CH-SHEET | Hide a reference at print scale. | Warn during authoring. Hold verification of unreadable required information. |
| CH-ISSUE | Keep the old terminal list after a revision. | Reconcile all lists to the same saved revision before acceptance. |
| CH-SCOPE | Claim a pass without an applicable clause or test. | Display the coverage gap. Continue unrelated checks and authoring. |

### Evidence by source

| Evidence class | Use in the test | Required boundary |
|---|---|---|
| Office profile and original briefs | CH-ID, CH-SHEET and the [control cases](#control-and-drawing-cases) | Record house policy, profile version and the approved project override. |
| Siemens guides and BBL examples | CH-PATH and CH-CONTROL | Compare the selected topology, sequence and point roles. No inherited customer mandate. |
| Device and module data sheets | CH-SIGNAL and CH-PATH | Pin the exact device, revision, page, configuration, unit and pin evidence. Missing or conflicting inputs stay open. |
| UZH, KBOB and exchange references | CH-ISSUE and CH-SHEET | Compare the issued set, printed page and target import on the approved profile. |
| [Edition register](#edition-and-scope-register) | CH-SCOPE for each claimed clause | Record jurisdiction, applicability, edition, amendment, clause locator, reviewer and the positive and negative tests separately. |

For each applicable rule freeze a valid control, a targeted violation and an absent-evidence case.
Classify the outcome as verified, violated, unresolved or outside scope with reason. Only reviewed
applicability can remove an obligation from a denominator. Keep company test coverage, manufacturer
evidence and reviewed normative coverage as three separate totals. Missing access is unresolved.

## Reproducible evaluation

The [offline results and five German test requests](../benchmarks/2026-12-21_public-planning.md)
separate structured input checks from future model evaluation.

Run the [public tests](../../kloxy/crates/kxcore/tests/it/ki/public_planning/mod.rs) from `kloxy/` with
`cargo xtask check --crate kxcore --filter ki::public_planning`. They use the existing
disposable project fixture. The preview checks expected values, unknowns and original citations.
The sheet test reads the company format and exercises reserved numbers and missing bindings with
both configurations. Only the [integration work](../plans/checked-draft.md#release-table) can establish
drawing, control, print, hardware and live-model results. Run `cargo xtask check --crate kxcore --filter ki::messlatte`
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
