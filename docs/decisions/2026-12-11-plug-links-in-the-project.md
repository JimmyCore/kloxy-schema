---
title: Store which plug meets which in the project?
status: accepted
---

## Context

Device types carry plugs (type, poles, coding, counterpart) and `Plug::fits` says whether two mate. The project does
not record which plug of one device is plugged into which of another, so nothing checks a plugged pair.

## Options

- Store pairs in the project file (device and plug on both sides), check them with `Plug::fits` in the device check.
- Read the pair from the drawing (a plug symbol on each side of a connection), no project data.
- Leave plugs as type data only until a project needs it.

## Decision

Leave plugs as type data only until a project needs the pairs. When it does, store them in the project file and check them with `Plug::fits` in the device check.
