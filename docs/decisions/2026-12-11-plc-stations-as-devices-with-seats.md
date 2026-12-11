---
title: Move Saia stations onto the general slots?
status: accepted
---

## Context

Saia stations keep their modules in slots in the PLC data of the project (`kxplc::PlcProject`) with their own slot and
bus budget check. Devices now have general slots (`seats` in the project file, `check_seats`), and Saia types map onto
the same type data. Two slot models live side by side.

## Options

- Stations become devices with seats; the PLC station data reads from the seats; one slot check.
- Keep both: Saia in the PLC data, the general slots for all other carriers.

## Decision

Stations become devices with seats; the PLC station data reads from the seats; one slot check. Built with the PLC
records of the kloxy project.
