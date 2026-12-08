---
title: One engine, two storage formats
status: accepted
---

## Context
Two engines with "the same functions" would mean building and testing everything twice.

## Decision
One model and one logic, two stores below: EWF (lossless compatibility) and kloxy (own format). The format is chosen
when a project is created. Only the edge (UI, saving) asks what a format can store; domain logic never branches on
the format.
