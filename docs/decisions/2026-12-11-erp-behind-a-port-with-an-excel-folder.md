---
title: The ERP sits behind a port; its first adapter is an Excel folder in the company folder
status: accepted
---

## Context

Offices use different ERP systems (Abacus, Sage, Bexio, own Excel lists). kloxy needs their customers with the
customer number and must hand over orders, without a library or a connection for each system now, and without domain
code knowing which ERP it talks to.

## Decision

`kxproject::erp::Erp` is the port: read the customers as an address book to merge (with their ERP number), write the
orders of a project as plain rows (project, number, kind, main order, customer, customer number, offer, plants, amount,
date, status), replacing a row with the same project and number. The first adapter, `ExcelErp`, works in the folder
`erp` of the company folder: customers from `kunden.xlsx`, `kunden.csv` or `kunden.txt` (the column names of the
address book import), orders to `auftraege.xlsx`, which every ERP can import. Customers are merged into the address
book, never overwriting what is there.

An accepted offer becomes an order in one step (its number, customer, plants and total); its plants then count as
ordered. What the schematic changed since the offer was sent becomes a change order of that order, less the change
orders already made from it.

## Consequences

- An adapter for a real ERP API goes beside `ExcelErp` and is chosen in the company settings; the domain code stays.
- Rows of other projects in the order list stay; a row kloxy writes again replaces what was changed in it there.
