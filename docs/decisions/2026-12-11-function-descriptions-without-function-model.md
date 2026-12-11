---
title: A simple level of function descriptions without a function model
status: open
---

## Context

Small companies want a function description per plant with little effort; others want operating modes, interlocks,
alarms and setpoints as data that also feed the data point list, the alarm list and the checks. A function model is
much more work to set up and to keep.

## Options

1. **Two levels:** text blocks with placeholders on plant data work without a function model (FUNC-1 to FUNC-6); a
   company that wants more adds the function model later (FUNC-7, FUNC-8), and its blocks read the model's objects.
2. **Function model only:** every description is generated from modes, interlocks and alarms as data.

## Recommendation

Option 1. The simple level is useful on day one and needs nothing but the typicals that exist; the function model
is added per function type, not all at once.

## Consequences

Text blocks must work with and without model objects: a placeholder to a missing model object is a finding, not an
empty sentence.
