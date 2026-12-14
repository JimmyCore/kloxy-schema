---
title: Records the kloxy project still lacks: PLC project, cabinet, principle typicals; in which order
status: accepted
---

## Context

These commands still need EWF because the data they read and write has no record in a `.kxs`:

- **PLC** (`plc.*`, `io.module`, `io.assign`, `io.sheets`): the PLC project (stations, modules, assignments, settings)
  lives in an EWF sidecar; cards, channel rows and boxes are drawn through the EWF session. See also
  [PLC stations as devices with seats](2026-12-11-plc-stations-as-devices-with-seats.md).
- **Cabinet** (`cab.new`, `cab.update`, `cab.move`): the EWF work object with rails and ducts and the project's
  cabinet list.
- **Principle** (`pr.aggregate`, `pr.datapoint`, `pr.reconcile`, `pr.typical`, `tool.typical`, `pr.rename`,
  `pr.link`, `pr.chain`): units, text groups, data point marks and typicals in the plant model beside EWF; linking an
  unlinked principle symbol needs an operation that adds the field parts.

With EWF as an adapter each becomes a kloxy record written back to what EWF keeps.

## Options

Order by daily use: PLC first (most used in building automation), then principle, then cabinet. Or principle first,
because the PLC chain (`pr.chain`) builds on the principle link.

## Recommendation

PLC first, together with the open decision on PLC stations; principle second; cabinet last.

## Consequences

Each is a schema change of `kxs.schema.json` with converter and parity tests.

## Decision

Principle first, because the PLC chain builds on the principle link; PLC second; cabinet last.
