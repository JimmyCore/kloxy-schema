---
id: KXA
title: kloxy projects in the app
status: active
branch: kxa-contacts
---

## Goal

Work on a kloxy project in the app as on an EWF project: open it, place symbols, draw, edit, undo, save. The kloxy
store does what the EWF store does through the same operations; what a project needs to place and draw comes from
the model, not from one format. See the decisions
[kloxy in the app](../decisions/2026-12-10-kloxy-in-the-app.md) and
[EWF does what EWF can](../decisions/2026-12-09-ewf-does-what-ewf-can.md).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| KXA-1 | Placing rules above the stores: the tag a new device gets (next number of its letter; a contact the last tag of its letter), the number of a new terminal on its strip, the main symbol of a part symbol, as functions on the sheet model and the device register; the EWF store uses them | the placing tests give the same EWF bytes | done |
| KXA-2 | Placing in the kloxy store: the device a symbol makes, read from its definition by the layer that knows the format and handed to the store like the router; the rules of KXA-1 for tag, main symbol and terminal number; cut wires; estimated sheet kind from the model on both stores | placing main and part devices gives the same model on both stores; the random sequences place too | done |
| KXA-2b | Contacts and views in the kloxy store: a contact goes to the coil of its tag (slot, contact mirror), a view to the device of its tag | placing contacts and views gives the same model on both stores; the random sequences no longer leave them out | done |
| KXA-3 | Draw list of a kloxy sheet: wires, lines, shapes and texts from the file, symbols from their definitions | the converted sample gives the same draw list as EWF | open |
| KXA-4 | One document over either store: the workspace holds an EWF session or a kloxy project behind the model, the operations, undo and saving; what only EWF has says so | drawing, editing, undo and saving work on a `.kxp` project in the workspace tests | open |
| KXA-5 | Open and convert in the app: open a `.kxp` folder; "In kloxy umwandeln" opens the result | live: open the converted sample, place, draw, save, open again | open |
| KXA-6 | The rest of the kloxy store: rename and link devices, texts of contacts and PLC channels, paste; sheet operations are in [builders](builders.md) | every operation the app uses on EWF works on kloxy, with parity | open |
