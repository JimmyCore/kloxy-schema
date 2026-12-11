---
title: Where function descriptions are written
status: open
---

## Context

Function descriptions in EWF projects are text boxes on sheets: hard to maintain, not bound to the plant, never
updated when the plant changes. kloxy builds them from the company's text blocks filled with plant data
([FUNC](../plans/function-descriptions.md)). Planners and clients still exchange them as Word files.

## Options

1. **Editor in the app, Word and PDF as output:** blocks, placeholders, links to devices and the "veraltet" marks
   live in kloxy; Word is an export in the company's template. Changes by the client come back as comments the planner
   takes over by hand.
2. **Word round trip:** kloxy writes a Word file with fields, the planner edits in Word, kloxy reads it back and
   matches paragraphs to blocks.
3. **Word only:** kloxy fills a Word template once; the text is no longer bound to the plant.

## Recommendation

Option 1. Only in the app can a paragraph know which device and value it names, and only then can a change of the
plant mark it. A round trip loses that binding at the first edit in Word.

## Consequences

FUNC-6 exports Word and PDF; there is no Word import. A client's corrections are entered in kloxy.
