---
id: SET
title: Settings of an engineering tool
status: idea
---

## Goal

Everything a company or project does differently is configured in one place, found in seconds and understood
without a manual: one registry of typed settings, three scopes with visible origin, one settings window generated
from the registry. See [everything configurable](../decisions/2026-12-09-everything-configurable.md).

Three places, never mixed:

| Place | Holds | Edited in |
|---|---|---|
| Settings | values and rules (tag pattern, numbering, sheet order, colours, addressing, check rules) | settings window |
| Master data | objects of the company (catalog, articles, typicals, plant types, bus kinds, device profiles, symbols, forms) | library editors, linked from the settings |
| Engineering model | the project (plants, aggregates, data points, cabinets, buses) | project tree and tables |

Scopes, resolved top to bottom; the window shows one scope at a time and marks where each value comes from:

| Scope | Who | Stored | Example |
|---|---|---|---|
| Default | the program | code (registry) | path grid 10 mm |
| Company | standard manager; may lock values | company folder or database, versioned | tag pattern `{sheet}{letter}{path}`, MP-Bus addresses from 1 |
| Project | planner, where not locked | with the project | customer wants IEC 81346-2:2020 letters |
| User | each person, never changes a drawing | user profile | theme, snap radius, shortcuts |

Areas of the settings window (tree on the left, same order in every scope; a scope shows only what it may set):

| Area | Contents |
|---|---|
| Company | name, address, logo, contacts, title block fields |
| Standards and designation | structure (`==`, `=`, `++`, `+`, `-`), letter profile, path rule, AKS profile, plant and location codes |
| Numbering | devices, terminals and strips, cables and cores, wires, sheets, revisions |
| Sheets and forms | forms, sheet templates, bands and path grid, sheet structure (order, what goes per plant, cabinet, bus segment), cross reference format |
| Drawing style | text styles and sizes, line types, colours of potentials and media, symbol style |
| Electrical | network form, voltages, potentials, cross-sections, core colours, cable type rules, protection and sizing tables |
| Automation | PLC family, reserve channels, channel assignment rule, channel texts, data point texts, BACnet instance rule |
| Buses and networks | addressing rule per bus kind, termination, IP ranges, subnets, VLANs, naming of segments |
| Generator | typical choice when several fit, placeholders for missing data, regeneration behaviour, reserve paths |
| Checks | every rule: on or off, severity, per scope |
| Lists and output | list columns and order, PDF, DXF, EDE and Excel exports, file names |
| AI | allowed providers and models, cost limits, what agents may change, default mode |
| Data sources | company folder, catalog, SQL Server connection, symbol libraries |
| Program (user only) | appearance, drawing comfort, shortcuts, folders |

Rules for the window (layout rules of the app apply: stable, fixed heights, nothing jumps, little text):

- **Search first**: one field over everything, by label, synonym and key ("Aderfarbe", "core colour"); a hit opens the
  area with the setting highlighted. Every setting has a deep link; a finding of a check opens its rule.
- **Origin on every row**: default, company, project, locked; one action to reset to the inherited value. A view
  "Abweichungen" lists what this project or company sets differently from the level above.
- **Short labels, help on demand**: one line of help in a tooltip, an example value where it helps; no paragraphs.
- **Effect before saving**: drawing-related settings show a small live preview; settings that touch existing sheets
  show what they touch ("betrifft 14 Blätter, 212 Klemmen") and apply as one proposal.
- **Inline validation** with the reason in one line; nothing invalid is saved.
- **Same control for the same type** everywhere: switch, choice, number with unit, pattern with placeholders and a
  sample, list, path, colour.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| SET-1 | Registry and resolver: typed setting definitions (key, type, default, range, unit, label, help, synonyms, scopes, lockable, effect); layered stores for user, company and project; resolver returns value and origin; today's program settings move in | resolver tests for inheritance, lock and override pass; the program settings window reads only the registry | open |
| SET-2 | Gather the scattered settings: company profile, project settings, tag rule and numbering, revisions, list columns, PLC options, check rules; ratchet for settings read outside the registry | the ratchet counts 0; old files are taken over without loss | open |
| SET-3 | Company rules out of the code: inventory of constants companies do differently (rail sets, signal kinds, cable and core colours, path grid, channel texts, bus limits) and each moved into a setting or master data; ratchet counts what is left | the inventory is empty or every remaining constant is a decided fixed rule | open |
| SET-4 | Settings window: generated from the registry; scope switch, area tree, search with synonyms, origin markers, reset, "Abweichungen", deep links, keyboard; special editors plug in (forms, path grid, colours, patterns with sample) | every setting is found by search and reached in at most two clicks; passes the 13" test; no layout shift when switching areas or scopes | open |
| SET-5 | Effect and apply: preview for drawing-related settings; settings that touch existing sheets show what they touch and apply as one proposal (regeneration where the plan GEN is in place) | changing the tag pattern shows the number of affected tags and applies as one undo step | open |
| SET-6 | Company administration: company standard versioned with change log and author, locks, projects follow a version and are offered updates with a diff, export and import of a whole standard, setup assistant for a new company (few questions, sensible Swiss defaults) | a second company is set up from the assistant in under 15 minutes; a project shows a newer standard and its differences | open |
| SET-7 | Settings for agents and the SDK: agents read settings and may propose changes as a proposal, never set company values silently; settings in the public interface; extensions register their own settings in their namespace | an agent proposes a changed numbering rule the planner accepts; a sample extension's setting appears in the window and search | open |

## Notes

- The company scope goes behind the repositories of [DATA](master-data.md) like other company data (folder or SQL
  Server).
- [GEN](generation.md) reads every generator rule from here; its typicals, plant types and bus kinds are master data.
- The registry follows the [command registry](../decisions/2026-11-25-one-command-registry.md): one definition, many
  clients (window, search, AI, SDK, reference).
