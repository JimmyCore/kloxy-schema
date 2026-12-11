---
id: KXA
title: kloxy projects in the app
status: active
branch: kxa-next
---

## Goal

Work on a kloxy project in the app as on an EWF project: open it, place symbols, draw, edit, undo, save. The kloxy
store does what the EWF store does through the same operations; what a project needs to place and draw comes from
the model, not from one format. See the decisions
[kloxy in the app](../decisions/2026-12-10-kloxy-in-the-app.md) and
[EWF does what EWF can](../decisions/2026-12-09-ewf-does-what-ewf-can.md), and how the workspace holds either store:
[workspace over either store](../decisions/2026-12-10-workspace-over-either-store.md).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| KXA-1 | Placing rules above the stores: the tag a new device gets (next number of its letter; a contact the last tag of its letter), the number of a new terminal on its strip, the main symbol of a part symbol, as functions on the sheet model and the device register; the EWF store uses them | the placing tests give the same EWF bytes | done |
| KXA-2 | Placing in the kloxy store: the device a symbol makes, read from its definition by the layer that knows the format and handed to the store like the router; the rules of KXA-1 for tag, main symbol and terminal number; cut wires; estimated sheet kind from the model on both stores | placing main and part devices gives the same model on both stores; the random sequences place too | done |
| KXA-2b | Contacts and views in the kloxy store: a contact goes to the coil of its tag (slot, contact mirror), a view to the device of its tag | placing contacts and views gives the same model on both stores; the random sequences no longer leave them out | done |
| KXA-3a | Drawing primitives and text layout in the model (`kxmodel::draw`): paths, texts, pictures, the element they belong to; EWF draws with them | EWF draw lists unchanged | done |
| KXA-3b | Draw list of a kloxy sheet from the file: wires, lines, junctions, figures, free and device texts, pin labels; texts keep the box, turn, line and character spacing they are set with | the converted sample gives the same primitives for these as EWF | done |
| KXA-3c | Symbols from their definitions: conversion keeps how each device stands against its symbol's definition, the reader gives the drawing of a symbol as turned and mirrored on the sheet, placing stands a library symbol against a definition kept turned | devices of the converted sample draw as on EWF, also after turning on both stores | done |
| KXA-3d | Form: the drawing of a form kept once with the project (`forms.jsonl`), the sheet names its form, its form parts point into it and fields show their text; a sheet added from a form keeps it the same way | the converted sample draws as EWF with its form, sheet by sheet; added sheets too | done |
| KXA-3e | Tables: lists and work fields drawn from the project data | the converted sample draws as EWF, lists included | open |
| KXA-4a | The document holds either store: a `.kxs` project opens in the workspace with its book, page infos, draw lists, model, selection and hover; what needs the EWF session says it works only on EWF projects | workspace tests open the converted sample and get the pages, draw lists and model of the EWF original | done |
| KXA-4b | Selecting and editing through operations: clicks, frames and hover select on both stores; delete, turn, mirror, order and free texts run as one edit path (`Document::edit`) through `Store::apply` on both stores; undo and redo on kloxy through its history | the same clicks select and the same commands give the same model on a `.kxs` as on EWF; undo and redo bring it back | done |
| KXA-4c | Dragging by mouse through operations on both stores: the preview plans the following wires from the model, the release moves through `Store::apply` with following wires; snap guides and grid from the model and the sheet head | dragging devices gives the same model and wires on a `.kxs` as on EWF in workspace tests | done |
| KXA-4d | Saving a kloxy schematic: saving writes the store, the undo history stays | edit, save and open again on a `.kxs` in workspace tests | done |
| KXA-4e | The rules on a kloxy schematic: `kxsdk::rules::check` compares the state before a step with the current one from the model, so mouse input and commands on kloxy are checked and taken back like on EWF | a turn that would join two nets is refused on both stores in workspace tests | done |
| KXA-4f | Placing symbols by mouse on a kloxy schematic, turned or laid (`Edit::Place` with `turn` and `splice`); arrow keys (a held key one step, checked on both stores) and the move command | placing and these moves give the same model on a `.kxs` as on EWF in workspace tests | done |
| KXA-4g | Tags by path on a kloxy schematic: the company rule that renames new and moved devices by sheet and path works on the model, both stores rename through the operations | placing and moving with the rule on give the same tags on both stores | done |
| KXA-4h | The terminal tool and grabbing wire ends on a kloxy schematic | the same clicks give the same model on both stores in workspace tests | done |
| KXA-5 | Open and convert in the app: open a `.kxs` folder; "In kloxy umwandeln" opens the result | live: convert the sample and open it, drag, undo, delete, save, open again from the command line | done |
| KXA-6a | Linking a view to a device (a further terminal joins the strip, a contact goes to a coil of the device), the tag of a contact (it moves to a coil of the new tag), copy, cut and paste on a kloxy schematic with fresh tags and terminals counted on | the same links, tags and pastes give the same model and register on both stores; the commands work on a `.kxs` in workspace tests | done |
| KXA-6b | The line tool on a kloxy schematic: routing around devices, branches with dots, a typed length, Backspace takes back the last piece, each piece one undo step; the wire plan lives in the model | the same clicks give the same wires and junctions on both stores in a workspace test | done |
| KXA-6c | Points, texts and figures, aligning, distributing and snapping to the grid, and duplicating (as a paste makes it, the clipboard stays) on a kloxy schematic | the same clicks and commands give the same sheet on both stores, each one undo step | done |
| KXA-6d | The inspector on a kloxy schematic: it reads the model and the look of the elements (`appearances` on both stores) instead of EWF attributes; text, look, position and size of the selection change through operations (new `Edit::Resize`) | the inspector shows the same for devices, wires, texts, figures and several elements on both stores, and its changes give the same sheet | done |
| KXA-6e | Find and replace, the array and the multi-wire tool on a kloxy schematic; open and used connection points read from the model and the wire geometry on both stores | the same hits, replacements, copies and wires on both stores, each one undo step; the same connection points on every sheet | done |
| KXA-6f | The checks on a kloxy schematic: device designations, devices, pipes, attributes and the company standard (checking only) read the model and the device register on both stores; the letter codes, the pipe network and the standard take the sheet model and its looks instead of EWF objects. Connections and channel texts need the EWF potentials and the corrections need the EWF session, they stay with EWF | the same findings, messages and pipe networks on both stores in a workspace test per check | done |
| KXA-6g | Connecting (with the proposals of "Alles anschliessen" and Enter), arranging devices, swapping a symbol (new `Edit::Swap`, built in the kloxy store from delete, place and the texts written back; part symbols, contacts and views are refused there) and inserting the date on a kloxy schematic; tidying wires stays EWF only | the same selection and command give the same sheet on both stores, each one undo step, in workspace tests; the swap of another group is refused on both | done |
| KXA-6h | Following references (`xlink.follow`, `xlink.goto`) read from the model and the register on both stores; views and frames of a device, the tag set by hand with the path rule keeping it fixed, and the attributes of a device (supplied by others, options, add-ons, slot) kept in the device register of a kloxy schematic; they are undone and carried over by the conversion | the same references, jumps, views, frames, tags and attributes on both stores, each one undo step; a reopened schematic keeps them | done |
| KXA-6i | PDF, DXF, print and SVG of a kloxy schematic from its drawn sheets (SVG writer takes a draw list); PDF links stay EWF-only | the same sheets, file name and SVG drawing on both stores | done |
| KXA-6l | The tag rule on a kloxy schematic: switching it, its pattern and index and cable options are one undo step that renames in the same step (the kloxy history keeps the whole rule) | the same tags as on EWF after each switch, undo back to the start | done |
| KXA-6m | The catalogue and symbol editors on a kloxy schematic: devices of a symbol from the model and the register, "replace in project" through `Edit::Swap` as one undo step | the same devices found and the same sheets after replacing a symbol on both stores, undo back | done |
| KXA-6 | The rest of the kloxy store: texts of PLC channels and the PLC commands, the commands that still answer that they need EWF; sheet operations are in [builders](builders.md) | every operation the app uses on EWF works on kloxy, with parity | open |
