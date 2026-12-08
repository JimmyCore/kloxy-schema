---
title: Remote UI access only in developer builds
status: accepted
---

## Decision
`msdesk --serve` (cargo feature `devserve`) exposes the UI for screenshots and remote control. Release builds do not
contain it.
