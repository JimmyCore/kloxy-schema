---
title: A pipeline layer is written as what differs from the layers below
status: accepted
---

## Context

The check pipeline is put together from a shipped profile, the company file and the project file
([the norm check is a pipeline](2026-12-11-norm-check-as-a-pipeline.md)). Until now the project file replaced the company
file as a whole, so a project that wanted one more step had to copy the company's pipeline and no longer followed it.

## Decision

- Each layer file adds steps, changes steps of the layers below by their id, takes steps out (`removed`) and sets the
  sequence (`order`). The resolved pipeline remembers the layer that added each step and the layers that changed it.
- The editor writes a layer as the difference to what the layers below give. A project that adds a step holds only that
  step, and the company file is not written.
- Name, triggers and gate are those of the topmost file: they have no "unset" in the file, and a layer that wants other
  ones writes all three.
- The company layer is changed only by whoever maintains the company standard. The settings locks are by setting key and
  do not reach a pipeline step, so a company cannot yet forbid a project to switch a step off.

## Consequences

- A change in the company pipeline reaches every project that did not change that step.
- A step a project switched off or changed stays changed when the company changes the same step.
