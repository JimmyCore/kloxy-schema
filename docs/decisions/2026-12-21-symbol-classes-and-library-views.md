---
title: Group symbol representations by model class and keep their source
status: accepted
---

## Context

Two libraries can draw a motor differently. A single library can offer a single-phase motor,
a three-phase motor and a star-delta connection under one heading. A motor protection device
can contain the same search term. A pump on a principle drawing may own a drive in the plant
without representing the electrical motor itself.

## Decision

Use [one device across representations](2026-12-11-device-representations-and-3d.md).
Keep the following questions separate.

| Question | Authority | Example |
|---|---|---|
| What kind of object does the symbol describe? | [Model class and role](../../kloxy/crates/kxmodel/src/kindcode.rs) | A motor main symbol and a linked motor both classify as `motor`. |
| Which physical object is on this sheet? | Device ID and explicit placement links in the schematic | Two identical fans can contain two different motors. |
| Which installation and function does it serve? | Project aggregate and reviewed point assignments | A pump and its drive have related functions. |
| Which drawing is offered? | [Prepared library index](../../kloxy/crates/kxsdk/src/symbols/find.rs) and [meaning](../../kloxy/crates/kxsdk/src/symbols/meaning.rs) | Electrical, principle or cabinet view, each with a placement role. |
| Where did it come from? | Library, sector, group and symbol ID | The configured library label is for display. The source tree keeps the folder and group. |
| Which alternatives can be browsed together? | [Picker family](../../kloxy/crates/kxsdk/src/symbols/family.rs) within one library, symbol kind and view | Tab cycles candidate graphics before placement. |
| Does the representation fit? | Reviewed device type, application and actual pin mapping | The winding and supply must match. Equal pin counts alone prove nothing. |

Compute the class from the same model operation that classifies placements. Search words,
company overrides, names and folders can aid discovery. They cannot change the model class
or link a placement. Keep unclassified graphics discoverable under further symbols, trade
and origin. Correct the definition when the meaning is known.

## Personal libraries

The [personal tree](../../kloxy/desktop/src/symbols/personalLibraries.ts) is a local desktop
preference. Start empty or copy the Kloxy device tree. Copying captures each variant available
at that time. Each library can contain named folders, subfolders and selected symbols.
A folder has its own stable key. Renaming or moving it preserves its contents.

Each member references a source folder and symbol ID. It can appear in multiple folders.
On a missing or disabled source, preserve the reference and report it. A different source
with the same ID cannot silently take its place. Removing a folder only removes its
membership records. Changing this view has no effect on the company standard, search
ranking for agents or placements in a document. Keep library packages for exchanging
the actual definitions. A personal tree does not travel with the schematic.

## Consequences

- The [explorer](../../kloxy/desktop/src/symbols/explorerRows.ts) offers device class, trade and source.
  Source browsing includes company-shadowed originals. Search follows enabled library settings.
  A duplicate bare ID that resolves to another definition is informational in the source tree.
  The configured display order cannot redirect an ID-based placement.
- [Agent search](../../kloxy/crates/kxcore/src/ai/symbols.rs) returns the same class, view and role
  with the library label and the existing symbol ID. Resolve the selected variant with
  `get_symbol` and check its pins against the job before proposing a placement. Ask for
  missing electrical data or keep the choice open.
- Preserve embedded definitions in existing KXS files. Browsing another library never
  rewrites a project, changes the article or reconnects a wire. A later substitution tool
  needs an explicit pin mapping, a reviewed change and a connectivity check. A display
  label or a match in the picker is insufficient.
