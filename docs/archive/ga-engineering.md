---
id: GA
title: Building automation engineering
status: archived
summary: Linked principle networks, portable HMI packages and commissioning records per plant.
---

## Goal

From one plant model to principle diagram, project folder, data point lists, function descriptions, BACnet export and
HMI, consistent without copying. A pump is entered once and appears everywhere. Scope:
[GA engineering scope](../decisions/2026-11-19-ga-engineering-scope.md),
[catalog](../decisions/2026-11-17-catalog.md).

## Stages

Parts of GA-1 to GA-5 exist (catalog, AKS, data points, PLC hardware, lists). Before starting a stage, check what is
already built; details in [archive/entwicklungsplan-ga-engineering.md](../archive/entwicklungsplan-ga-engineering.md).

| Id | Stage | Done when | Status |
|---|---|---|---|
| GA-1 | Foundation: project folder, one file per plant, aggregate types, AKS editor | a plant lives in the folder with its data points | dropped (plant folder, aggregate types and capture continue as GEN-1 to GEN-4 in [GEN](../reference/plant-context.md#equipment-selection), see [generation scope](../decisions/2026-12-09-generation-scope.md)) |
| GA-2 | Lists and Excel: project-wide data point list, column templates, Excel round trip, BACnet instances | the planner exports and re-imports the list | dropped (continues as GEN-2 and GEN-3 in [GEN](../reference/plant-context.md#equipment-selection)) |
| GA-3 | Typicals and function description texts: function types with roles, parameters, text blocks | a function description chapter per plant is generated | dropped (continues as FUNC-1 to FUNC-5 in [FUNC](../archive/function-descriptions.md)) |
| GA-4 | Principle diagram: pipes with media, flow arrows, data points at aggregates | a heating group drawn and linked to the electrical schematic | done |
| GA-5 | Cabinets and networks: feeds, expected outputs checked against the schematic, automation stations | cabinet list matches the schematic | dropped (continues as GEN-10 in [GEN](../reference/plant-context.md#equipment-selection)) |
| GA-6 | Full BACnet export (EDE with COV, limits, trends, schedules, views) | export passes name and uniqueness checks | dropped (the EDE export is part of GEN-10 in [GEN](../reference/plant-context.md#equipment-selection)) |
| GA-7 | Full function model: operating modes, interlocks, alarms as data, text generated | function description generated from data | dropped (continues as FUNC-7 in [FUNC](../archive/function-descriptions.md)) |
| GA-8 | HMI export (SVG and bindings) | faceplates per function type | done |
| GA-9 | Commissioning: test protocols, status return, as-built | protocol generated from the model | done |

## Delivery

Open GA / Inbetriebnahme under Dokumente und Planversand. Draw pipes, media, arrows and data point marks
with the principle tools. Connect a symbol to its electrical device or assign the aggregate AKS. The network
view reads those placements, so a jump to a circuit uses the device ID. The HMI ZIP includes complete referenced
principle sheets only when the project enables the GA extension setting `ext.ga.include_sheets`.
Review these sheets before sharing the package, as they may show additional plants.
The plant faceplates use 16:9 SVG pages and bindings.json. They contain display bindings without live control.

Return the exported JSON protocol with the result of each test. Keep all identifiers and test definitions.
The importer compares the complete plant baseline and accepts reordered rows. Review the returned values
before saving. Open or failed checks prevent as-built export. A changed test must be confirmed again.
The as-built ZIP contains the current plant chapter, results and HMI assets.
