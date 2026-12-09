---
title: Generation takes over the schema plan and the plant capture
status: open
---

## Context

Three plans describe parts of the same chain. AGENT-Z3 to AGENT-Z5 plan sheet templates with paths, a schema plan
with a builder and a capture agent. GA-1 and GA-3 plan the plant folder, aggregate types and typicals. The GEN plan
describes the chain as a whole: engineering model, typicals, generator, regeneration.

## Options

- **Keep three plans** and link them: each stays small, but the schema plan of AGENT and the engineering model of GEN
  would be two models of the same thing.
- **GEN takes over** AGENT-Z3 (in GEN-6), AGENT-Z4 (the schema plan is the engineering model, the builder is the
  generator: GEN-7, GEN-9), AGENT-Z5 (GEN-11) and the capture parts of GA-1 and GA-3 (GEN-1 to GEN-4). AGENT keeps
  the agent workspace, GA keeps function descriptions, BACnet, HMI and commissioning, which read the same model.

## Recommendation

GEN takes over. One model of a project, one generator. When accepted, the AGENT and GA stages are marked `dropped`
with a pointer to GEN by the session that owns those plans.

## Consequences

- AGENT-Z4's `make_schema_plan` and `build_schema` become model tools and `generate`.
- GA-6 to GA-9 depend on GEN-1 and GEN-3 instead of GA-1; GA-6 (BACnet export) is the building management side of
  the data points, GEN-8 the field side (Modbus, MP-Bus, M-Bus, KNX, DALI, BACnet MS/TP, Ethernet).
