---
title: Master data behind repositories, SQL Server first, files stay
status: superseded
superseded-by: 2026-12-16-no-sql-server-for-now.md
---

## Context
Articles and symbols are read straight from files in the company folder. Customers want to connect their own
databases; the first one named is Microsoft SQL Server. Small companies keep working with CSV, text and Excel.

## Decision
Master data has its own model without storage knowledge. Domain code reaches it only through repository traits.
Storage is an adapter: the file store (today's catalog) stays and is the default, SQL Server is the first database
adapter. CSV, text, Excel, BMEcat and ETIM remain as import and export for every store. Database libraries (driver,
ORM) are allowed only inside their adapter crate. Customer table layouts are mapped by configuration. Projects refer to
master data by domain key (manufacturer plus order number, GTIN, symbol role), never by database id.

## Consequences
A second database or an ERP is a new adapter, not a change of the domain. Every adapter needs a local copy for offline
work. Plan: [master data](../archive/master-data.md).
