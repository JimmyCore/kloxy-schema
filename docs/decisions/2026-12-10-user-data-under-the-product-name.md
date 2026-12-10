---
title: User data under the product name
status: accepted
supersedes: 2026-12-02-product-name.md
---

## Context

The product was renamed to kloxy.ai, but the data folder, the keychain, the files beside a schematic, the company
profile and the app identifier kept the former name `schemagpt` so that user data stayed where it was. The former
name has to disappear everywhere, without losing data.

## Decision

- The product is called kloxy.ai everywhere. The other program's file format is called "EWF" in code and docs.
- Names: user folder `%APPDATA%\kloxy`, keychain service `kloxy`, `<Name>.kx.json` and `<Name>.kx/` beside a
  schematic, `kloxy-firma.json` in the company folder, app identifier `ai.kloxy.desktop`.
- The files beside a schematic use `.kx`, not `.kloxy`, so they never collide with a project file `<Name>.kloxy` in
  the same folder ([project like a solution](2026-12-10-project-like-a-solution.md)).
- Existing data moves once, the first time it is asked for: renamed when only the former name exists. Nothing is
  copied or merged; when both exist, the current name wins and the former one stays untouched. A key in the
  keychain is copied when it is first read and stays under the former name, so an app of an earlier version keeps
  working.
- Tests never touch the user's keychain: the check sets `KLOXY_KEYRING=off` (keychain in memory) and removes API keys
  from the environment of every test binary.
- Former names appear only in `kxsdk::files::former`, the keychain, the EWF logo subject and the app's takeover of its
  WebView data; a test fails anywhere else.
- This also replaces the line on `schemagpt` names in [kx names, one folder](2026-12-08-kx-names-one-folder.md).

## Consequences

- An app of an earlier version no longer finds data the new version has moved; going back needs a rename by hand.
- Layout, tabs and favourites (WebView local storage) move with the app identifier before the first window opens.
