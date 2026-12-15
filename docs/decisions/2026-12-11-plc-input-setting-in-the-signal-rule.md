---
title: Should the signal rule read the setting of a PLC input?
status: accepted
---

## Context

The signal rule compares what a field device sends with what a PLC input reads by its device type and the chosen
options. A setting on the card itself (an input switched to 0–10 V by a jumper or in the configuration) is not read,
so a correctly set input may give a finding, or a wrong one none.

## Options

- Read the channel setting from the PLC data of the project and let it narrow what the input reads.
- Keep the type and options as the only source.

## Decision

Read the channel setting from the PLC data of the project and let it narrow what the input reads. Without it a correctly set input can give a wrong finding.
