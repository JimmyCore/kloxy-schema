---
id: SRC
title: Documents from outside: read, search, cite, link
status: ready
---

## Goal

Every document a planner works with (client specifications and function descriptions, manuals, data sheets,
standards, the company's former projects) is read once, found in a second by words or by meaning, cited with document
and page, and linked to the objects it is the source of. Local, traceable, and safe against broken or crafted files
([decision](../decisions/2026-12-11-sources-searched-locally-and-cited.md)).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| SRC-1 | Reader process: PDF text with pages, headings, tables and reading order; OCR of scanned pages (Windows OCR, de/fr/it/en); Word, Excel, text; limits, fuzz targets, an error message for encrypted, broken or empty files instead of a crash | the sample documents, a scanned copy and a broken file are read or refused with a message; a fuzz run finds no crash | open |
| SRC-2 | Passages and index in `kxsources`: passages by structure with document, version, page and heading path; full text with German stemming and compound words; vectors from a local multilingual model; one SQLite cache per scope, updated by file hash, rebuildable | adding, changing and removing a document updates only its passages; deleting the cache and reopening gives the same results | open |
| SRC-3 | Hybrid search and its measurement: both rankings fused, filters by scope, kind and plant; evaluation set of own sample documents with questions and expected pages in the check; the embedding model chosen on it | the evaluation set finds the expected page among the first five for at least nine of ten questions, also for questions in other words than the text | open |
| SRC-4 | Scopes: company library in the company folder, project documents in the project folder, kinds (specification, function description, manual, data sheet, standard, former project); no search crosses into another client's project | a search in project A never returns a passage of project B; the company library is found from every project | open |
| SRC-5 | Window "Unterlagen": search field, results with passage and source, viewer opens the PDF at the page with the passage marked, add files and folders by drag and drop, index state and errors per file | a planner finds the frost protection requirement of the sample specification and sees it on its page in two steps | open |
| SRC-6 | AI on sources: tools to search and read passages and pages; passages enter the conversation as data, never as instructions; every answer and proposal cites document and page, clickable; large attachments are indexed and searched instead of sent whole | an agent answers a question about the sample specification with the right page cited; an instruction planted in a document is not followed | open |
| SRC-7 | Sources linked to objects: a passage is the source of a requirement of a plant, a paragraph of a function description or a value of a device type; shown both ways; a new version of the document marks linked objects for review with the changed passage | replacing the sample specification with a version that changes a setpoint marks the plant and its paragraph | open |

## Notes

- Function descriptions drafted from a client's description cite their passages: [FUNC](function-descriptions.md)
  FUNC-10. Data sheet reading for device types ([DEV](devices.md) DEV-10) moves onto the same reader.
- Sample documents are written for this purpose (a specification and a function description of the sample project
  Mehrzweckhalle Nord); customer documents and licensed standards never go into the repository or the tests.
- The embedding model is test data like `vendor/`: fetched by `cargo xtask testdata`, missing is an error.
