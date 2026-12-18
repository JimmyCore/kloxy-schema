---
id: DEV
title: Devices as real hardware, shown in parts
status: archived
summary: Devices support partial symbols, type editing, add-ons, plugs, slots, bus budgets and checks on the sample project.
---

## Goal

A device in kloxy is the real piece of hardware: its terminals, plugs, options and add-on parts as in the data
sheet. Symbols are views of it. A drawer shows only the part that matters on a sheet (two terminals of a
heat pump, the fault contact of a pump, an auxiliary contact on a motor protection switch), on any sheet, and every
view carries the device's name and stays linked. With the hardware known, the checks find wrong wiring: a voltage on
the wrong terminal, a signal the channel cannot read, a card in a slot that does
not take it.

Principles:

- **The device carries the name, not the symbol.** The tag is stored once at the device; every view shows it.
  Renaming the device renames all views, cross references follow. Views link to the device by id, never by name.
- **Showing only a part is normal.** A device of others ("Fremdlieferung", "bauseits") is checked only for what is
  drawn. For own devices, terminals shown nowhere are a finding the company can switch off.
- **Drawing stays free.** A symbol can be placed loose first and linked later; linking is one pick or one click.
  Existing projects are extended in the middle: nothing is renumbered unless the drawer asks for it.
- **Without a device type it still works.** The terminals drawn form the device's terminal list. A device type
  assigned later is matched by terminal names, and mismatches are reported.
- **One model for every device.** PLC cards, slots and their budgets (today only in `kxplc`) become a case of the
  general model, as do terminal strips. A PLC channel is a connection group of its card, and every view of it is the
  same I/O box.
- **EWF stays compatible.** Views map onto EWF's part symbols and device numbers; old projects open unchanged.

What a device type describes (stored with the master data, see [DATA](../archive/master-data.md)):

| Part | Holds |
|---|---|
| Connection | name as printed, kind (screw or spring terminal, plug pin, bus port), role (L, N, PE, +24 V, 0 V, signal in or out, coil A1/A2, contact 13/14), limits (voltage, AC or DC, current, signal, cross-section, conductors per terminal) |
| Option | extra terminals that exist only when the option is chosen (fault signal, 0–10 V input, external off) |
| Plug and slot | plug type with poles, coding and counterpart; slots of a carrier with the types they take and the budget per bus |
| Add-on | "mounts on" a carrier type, where (front, side) and how many; its contacts join the carrier's contact mirror |
| Setting | jumper, DIP switch or software that changes a channel's signal or a port's protocol |

Every value carries its origin (stored, estimated, from a data sheet); an estimated value gives a warning, a
confirmed one an error.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| DEV-1 | Partial view: a device owns its terminal list (from its type, or from what is drawn); a single-terminal symbol ("Geräteklemme") as part symbol of any device; attribute "Fremdlieferung" that limits the checks to what is drawn; findings for a terminal used twice and for loose symbols; mapping to EWF part symbols and device numbers | on the sample project a heat pump shows only terminals 11/14 on one sheet and its supply on another, both named `-WP1`; renaming the device renames both; the EWF file round-trips | done |
| DEV-2 | Linking: the context menu of a loose symbol offers the likeliest device in one click (further terminal to its strip, contact to its coil, part to its device), or any device by tag; from a device, further terminals are placed one per click with their connection names; renaming at any view renames the device; menu command and AI tool share the code | a drawer adds the fault contact of an existing pump on a new sheet in at most two clicks; the AI does the same by tag | done |
| DEV-2b | Linking aids while drawing: loose symbols show `?` on the sheet; the tag field suggests existing devices; a device section in the inspector lists its terminals and contacts (used ones with their location) and drags free ones onto the current sheet | a drawer sees every loose symbol of a sheet without running the device check, and drags terminal 14 of a pump from the inspector | done |
| DEV-3 | Extending existing plants: a new terminal between existing ones gets the next free number or an intermediate one (`4.1`), as a company setting ([SET](../archive/settings.md)); renumbering only on command; optional dashed device box naming the device once | inserting into a strip of the sample project changes no existing number; the setting switches the rule | done |
| DEV-4 | PLC as devices with one I/O box: the card is a device, its channels are its connections, and every view of a channel in the circuit is the same "SPS-E/A" box, the card page keeps its channel rows; variants only by number of terminals (one, two, changeover), up or down by mirroring; input or output, signal, address and data point are fields filled from the channel; the symbols of the first design (channel tiles, card overview, station) go, drawings using them are swapped with their wires kept; the PLC drawing paths leave the core (`kxcore/src/plant/plcdraw`, `plcnatdraw.rs`, drawing in `plc.rs` and `chain.rs`) for `kxplant/plc`, the core keeps commands, undo step and tool state; EWF kinds only in `kxewf` ([decision](../decisions/2026-12-10-plc-io-box-card-rows.md)) | the PLC library shows one I/O group with three boxes plus cards and stations; the PLC sheets of the sample project are converted with wires and cross references unchanged; menu, AI tools and generator place the same box | done |
| DEV-5 | Device type: connections with kind, role and limits, options with their extra terminals; Saia module types become the first source | a pump type with the option "Störmeldung" offers its extra terminals under the pump's tag; all Saia cards load as device types without loss | done |
| DEV-6 | Symbol editor bound to the device type: table of connections beside the drawing, a pin is drawn by assigning a connection, part symbols share the connections, completeness check (each connection shown at most once per part set); existing symbols matched by pin name, marked estimated | a contactor type gets coil, main contacts and auxiliary contacts as part symbols in the editor, and the check lists what is not shown | done |
| DEV-8 | Wiring rules in `kxsdk::rules`: voltage or AC/DC against a connection's limits, L on PE, signal the channel cannot read (also after its setting), more contacts drawn than the device has, supply or fuse overloaded | each rule has a test that triggers it on the sample project and its domain message; mouse, AI and generated sheets are checked alike | done |
| DEV-9 | Add-ons, plugs and slots for every device: "mounts on" with place and count, contacts in the carrier's mirror; plug type, coding and counterpart; slots and bus budget as today for Saia, now general | an auxiliary contact block on `-Q1` shows its 13/14 as contacts of `-Q1`; a third side block is rejected; a card in a slot that does not take it is a finding | done |
| DEV-10 | Device types from documents: BMEcat and ETIM, and the AI reading a data sheet PDF into connections and options, each value marked estimated until confirmed | a data sheet of a pump gives a device type whose terminals match the sheet; the user confirms or corrects in the editor | done |
| DEV-11a | Scaled symbol definition: from a symbol definition and a factor a scaled copy (drawing, pins, boxes; texts keep their size); the allowed factors are the steps for which every pin offset stays a multiple of the grid, so a symbol offers only steps that keep its pins on the grid | pure functions on the neutral definition type (`kxmodel`), a symbol whose pins stay on the grid offers 150 and 200 % too, a symbol with a pin off the grid offers only 100 % | done |
| DEV-11b | Scale operation: `Edit::Scale { device, percent }` (a step of 50, 100, 150, 200; the size is carried as `Placement.scale`, the kloxy store names the scaled definition `base@percent`) draws the device with the scaled definition of DEV-11a around its insertion point (as `Redraw` and `Swap` do, tag, article, texts and pin names stay) and the wires on its pins follow as in a move (rerouted by the line mode); the EWF store writes a scaled `Ext` copy like a turned one, the kloxy store keeps the scaled definition as an own definition; no new pose field, so sync and write-back to EWF stay as they are | a device of the sample project scaled to 150 % and back to 100 % gives the sheet's original model on both stores and the EWF sheet's original bytes; its wires stay connected; the EWF file opens unchanged in structure | done |
| DEV-11c | Command, setting and AI tool: `arr.scale` with the step (mouse: context menu "Grösse"; keys through the command registry), "Standardgrösse" draws the symbol again from the library at its normal size, the default size per symbol role is a company setting, the AI runs it through `run_command` with `percent` (no tool of its own); each one runs `Edit::Scale` | menu command, tool and typical call give the same result in one undo step; the default size is applied when a symbol of that role is placed | done |
| DEV-12 | Device type editor for add-ons and slots: places with count, "mounts on" with carrier and place, plugs (type, poles, coding, counterpart), slots with the card kinds they take, bus budget and load, card kind; then a live check of the editor, `dev.addon`, `dev.seat` and the wiring findings in the app | an auxiliary block type and a CPU type are made in the editor alone and behave on the sample project as in the tests | done |

## Notes

- Device types and articles are master data: [DATA](../archive/master-data.md), stage DATA-1.
- Generated schematics place views of devices the same way: [GEN](../plans/generation.md).
- A device with a contact mirror, a symbol outside the libraries and a device whose pins touch another device's pins
  directly are not scaled; the mirror is drawn from the symbol and the touch would break or join nets.
- Numbering rules, default symbol sizes and the "Fremdlieferung" default are settings: [SET](../archive/settings.md).
- Linking and the other writes are model operations of [ENG](../archive/engine.md) stage ENG-E5.2b; DEV adds the
  operations it needs there instead of writing to the session. The wiring rules extend ENG-E5.5.
- Layout agreed with [ARCH](../archive/architecture.md): domain logic for devices in `kxsdk/devices/`, rules only in
  `kxsdk::rules`, features in `kxplant`, EWF kinds only in `kxewf`; no new edges in the layer test.
- Inner connections (bridges, switching paths, sources and loads inside a device) are struck for now
  ([decision](../decisions/2026-12-10-no-inner-connections-for-now.md)).
- The wiring rules give findings in the device check, they do not refuse a step
  ([decision](../decisions/2026-12-10-wiring-rules-are-findings.md)).
- Add-ons and cards in slots are project data at the carrier; plugs are type data only so far
  ([decision](../decisions/2026-12-10-addons-and-slots-per-project.md)).
- Device types from documents are estimated drafts the user confirms in the editor
  ([decision](../decisions/2026-12-10-device-types-from-documents-are-drafts.md)).
- Open questions for the user: [plug links](../decisions/2026-12-11-plug-links-in-the-project.md),
  [Saia stations on the general slots](../decisions/2026-12-11-plc-stations-as-devices-with-seats.md),
  [wiring notice after each step](../decisions/2026-12-11-wiring-notice-after-each-step.md),
  [PLC input setting in the signal rule](../decisions/2026-12-11-plc-input-setting-in-the-signal-rule.md).
