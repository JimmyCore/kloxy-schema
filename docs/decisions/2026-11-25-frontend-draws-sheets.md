---
title: The frontend draws sheets
status: accepted
---

## Decision
The frontend renders the draw list from the core on Canvas 2D, with an image cache per sheet and revision. Camera
(zoom, scroll) belongs to the frontend only. An overlay layer shows selection, handles, previews, AI proposals and
agent cursors. WebGL only if measurements demand it.

## Consequences
Zoom and scroll never round-trip to the core.
