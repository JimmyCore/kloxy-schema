//! Tagging "Nach Pfad" (by path): the tag of a device and of a terminal strip follows from sheet, tag letter and path,
//! as usual in electrical schematics: `-101M2` = motor on sheet 101, path 2; the terminal strip above it `-101X2`. The
//! pattern is adjustable ([`DEFAULT_PATTERN`](kxmodel::pathtags::DEFAULT_PATTERN), e.g. `{bk}{blatt}{pfad}` for `-M1012`). Several equal ones in one path get
//! an index in reading order (`-101X2.1`, `-101X2.2`); if only one is left, the index drops again.
//!
//! * **Units:** every main symbol (`M...`) counts with its sub-symbols. A device with a coil and contacts has one main
//!   symbol: it counts where the main symbol stands. For terminals, every terminal with a tag (`MKle`) starts a strip:
//!   if the same strip stands in several places today, it is split into strips per path; terminals without a tag go
//!   with their main terminal. If terminals without a tag stand apart in another path than their main terminal (strip
//!   `-X1` with 1-4 in path 2 and 5-8 in path 5), the first of them becomes the main terminal of a strip of its own: it
//!   gets the graphic and the texts of the main terminal (tag, type), the others go with it. Several main terminals of
//!   one strip are split the same way; a block of a split strip is named also in path column 0.
//! * **Not by path:** cables (running), interruption points, symbols on principle sheets, devices without a tag letter
//!   and those named in `fixed` (`Ken` numbers, assigned by hand). Their tags stay and count as taken.
//! * Renaming takes two steps (first free all, then assign) so that two devices never become one: two records with
//!   the same tag, plant and place would be the same device for the format.
//! * After that the terminals of every split strip are numbered in running order (N, PE ... stay).
//!
//! Adjustable ([`PathTagOptions`](kxmodel::pathtags::PathTagOptions)), default as in a finished EWF project with the header `bmk bks...`:
//! * **Stable index** (default): a tag that fits its place (`262B1` in path 1 of sheet 262, also `714W4.2`) stays. Only
//!   moved, new or duplicate devices get a new one: the base name if it is free, else the smallest free index
//!   (`714W4`, `714W4.1`, `714W4.2`). Labels in the plant stay valid.
//!   **Reorder:** all in one path get `.1`, `.2` in reading order, if one is left the index drops.
//! * **Cables** count by path like devices (`290W5`), or stay running.
//! * **Split strips:** terminals standing apart in another path become a strip of their own (see above); off, the
//!   strip stays one (`101X1` with a terminal in path 2).
//!
//! The header `bmk` says whether the rule applies: `bks...` = sheet, tag letter, column (`101M2`), `kbs...` = tag
//! letter, sheet, column (`M1012`), see [`mode_pattern`](kxmodel::pathtags::mode_pattern).

mod apply;
mod strips;
