---
title: kloxy format as a folder of text files?
status: open
---

## Options
- Folder with one text file per sheet, stable order, line-diffable (versions, parallel sessions, AI can read it).
- One database file (SQLite): more crash-safe, not diffable.

## Recommendation
Text files, with atomic writes as the catalog already does. Settled by plan ENG, stage ENG-E5.
