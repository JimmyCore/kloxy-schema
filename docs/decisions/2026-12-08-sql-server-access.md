---
title: How the SQL Server adapter talks to the database
status: open
---

## Context
SQL Server is the first database for master data. The usual Rust ORMs do not fit well: sqlx removed its SQL Server
driver in 0.7, and SeaORM builds on sqlx. Customer table layouts differ, so queries come from a configured mapping
anyway.

## Options
- **tiberius (or its maintained fork tiberius-ng):** native TDS driver in Rust, no ODBC, Windows authentication
  possible; pooling through a separate crate.
- **ODBC (`odbc-api`) with Microsoft's ODBC driver:** official Microsoft driver, needs it installed on every machine.
- **A commercial ORM with SQL Server support:** more abstraction, licence cost and a dependency on one vendor.

## Recommendation
No ORM: a small query layer built from the configured mapping, on tiberius-ng, inside the adapter crate. Decide with
a spike at the start of DATA-4 (authentication, Unicode, connection loss) against a real SQL Server.

## Consequences
Only the adapter crate knows the driver; changing it later touches nothing else.
