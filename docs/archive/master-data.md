---
id: DATA
title: Master data behind repositories
status: archived
summary: Company master data uses repository interfaces and portable article keys with a versioned file adapter.
---

## Goal

Articles, device types, symbols, typicals and the company standard are master data with one clean model that knows
nothing about where it is stored. Domain code reads and writes them only through repository interfaces (ports);
storage is an exchangeable adapter: the company folder with files now, a database, ERP or PIM system later.
CSV, text and Excel stay possible in every setup, as import and export and as file store. Projects refer to master
data by domain keys, so a project stays valid when the source changes. See
[master data behind repositories](../decisions/2026-12-16-no-sql-server-for-now.md).

Target: domain (`kxsdk`, `kxcore`) → ports (`ArticleRepository`, `DeviceTypeRepository`, `SymbolLibrary`,
`StandardRepository`) → adapters (files now, others later). The existing file cache stays read-only while offline. Database libraries
live only inside their adapter crate.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| DATA-1 | Model: article, device type, symbol reference, typical as plain types without paths, JSON layout or database attributes; domain keys (manufacturer plus order number, GTIN, symbol role) | the master data types compile without `std::fs`, `serde_json` file code or any driver | done |
| DATA-2 | Ports: repository traits (find, search, get, save with expected version, changes since); today's folder catalog becomes the file adapter without changing behaviour | domain code uses only the traits; catalog tests unchanged and green | done |
| DATA-3 | Formats beside the store: CSV, text, Excel, BMEcat and ETIM import and export work against any repository; column mapping remembered per source | importing the same Excel into two file stores of different layout gives the same articles | done |
| DATA-4 | SQL Server adapter in its own crate: connection in the company settings (secret in the keychain), mapping of customer tables and columns configured, not coded; read first, then write with optimistic versions | a test database with a foreign table layout is read and written through the mapping; tests run against a local SQL Server container or are deep probes | dropped |
| DATA-5 | Local copy and sync behind every repository: work offline, catch up with `changes since`, conflicts shown | the app works with the database unreachable and syncs afterwards without losing a change | dropped |
| DATA-6 | Symbols behind `SymbolLibrary`: file libraries as the first adapter; projects keep symbol roles, not library ids | symbol search, explorer and placing use only the port | done |
| DATA-7 | Projects and master data: references by domain key, a check for articles missing in the source with a replacement suggestion | replacing the article source of a company keeps every project's article references valid | done |

## Notes

- No database adapter for now ([no SQL Server for now](../decisions/2026-12-16-no-sql-server-for-now.md)); the ports stay so one can be added later.
- Keep ports with their owning models. Adapters depend on those ports following the [layer rules](../reference/architecture.md).
  The app chooses an adapter from the company settings.
