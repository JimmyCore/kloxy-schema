---
title: Master data behind repositories, no SQL Server for now
status: accepted
---

## Context
Master data was to sit behind repositories with SQL Server as the first database adapter. The user does not need a
database connection for now.

## Decision
Master data still goes behind repository interfaces with the company folder as the file adapter; CSV, text, Excel,
BMEcat and ETIM stay as import and export. The SQL Server adapter and the local copy with sync (DATA-4, DATA-5) are
dropped; no database driver is chosen.

## Consequences
A database, ERP or PIM adapter can be added later behind the same ports. Supersedes
[master data behind repositories, SQL Server first](2026-12-08-master-data-behind-repositories.md) and
[how the SQL Server adapter talks to the database](2026-12-08-sql-server-access.md).
