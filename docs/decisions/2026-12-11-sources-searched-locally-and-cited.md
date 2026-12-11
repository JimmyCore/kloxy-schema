---
title: Documents from outside are read, indexed and searched locally, with full text and meaning together, and always cited
status: accepted
---

## Context

Planners work with documents they did not write: specifications and function descriptions of the client, manuals and
data sheets of manufacturers, standards, and the company's own descriptions of former projects. Today an attachment
is sent to the AI as a whole PDF. That works for one short file, not for a company archive, and nothing can be found
again or traced back to its page.

## Decision

- **Readers out of process.** PDF (text layer, layout, tables, reading order), scanned pages through the OCR of
  Windows (German, French, Italian, English), Word, Excel and text are read by a separate reader process with no
  rights but its input and output, with limits on size, pages and time, and fuzz targets, following the rules for
  [files from outside](2026-12-11-untrusted-files.md).
- **Passages by structure.** A document is cut into passages along headings, paragraphs and tables; each passage
  keeps its document, version (file hash), page and heading path. A table row is never cut from its header.
- **Hybrid search from the start.** Each passage is indexed for full text (German stemming and compound words) and as
  a vector from a local multilingual embedding model; both rankings are fused. The model runs on the machine; nothing
  of a document leaves it for indexing or searching. The model is chosen by measurement on the evaluation set and
  fetched once with a checksum, never stored in the repository.
- **Derived and local.** The index is a cache (SQLite) per scope, rebuilt from the documents at any time, updated by
  file hash. The documents stay where they belong: the company library in the company folder, project documents in
  the project folder. Searches never cross into another client's project.
- **Cited, never trusted.** Every answer, proposal and generated text that uses a passage cites document and page,
  and the citation opens the page. Text from documents is data for the AI, never instructions.
- **Linked.** A passage can be the source of a project object (a requirement for a plant, a paragraph of a function
  description, a value of a device type); a new version of the document marks its linked objects for review.

## Consequences

- A new crate `kxsources` in the data layer (index, search, scopes) and a reader binary beside the app.
- An evaluation set of own sample documents with questions and expected pages is part of the check; retrieval
  quality is measured, not assumed.
- Large attachments of an AI task go through the same reader and are searched instead of being sent whole; short
  ones may still be sent whole when their drawings matter.
