import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import { fitsPageBitmap } from "../src/sheet/pageCache.ts";
register("./tsResolve.mjs", import.meta.url);
const { LEITWARTE, PAPIER, lookOf, resolveSheetTheme } = await import("../src/sheet/sheetTheme.ts");
const { colorKeys, colorFields, parseColors, withColors, updateColor } = await import("../src/sheet/sheetColors.ts");

test("partial colour choices are validated and isolated by template", () => {
  const saved = parseColors({ papier: { paper: "#ABCDE0", major: "red", other: true }, broken: { ink: "#abcdef" } });
  assert.deepEqual(saved, { papier: { paper: "#abcde0" } });
  assert.deepEqual(updateColor(saved, "papier", "paper", null), {});
  assert.equal(updateColor(saved, "papier", "ink", "#aa"), saved);
  assert.equal(withColors(LEITWARTE, saved.leitwarte), LEITWARTE);
});

test("every colour role can change independently without mutating the template", () => {
  const before = structuredClone(LEITWARTE);
  for (const key of colorKeys) {
    const colors = { [key]: "#163b28" };
    const t = withColors(LEITWARTE, colors);
    assert.equal(colorFields[key].read(t), "#163b28");
    assert.equal(withColors(LEITWARTE, colors), t);
    assert.deepEqual(LEITWARTE, before);
  }
});

test("a new grid tint reaches both dots and lines, and ink changes invalidate the previous colour map", () => {
  const t = withColors(PAPIER, { fine: "#ff0088", paper: "#fffeee", ink: "#405060" });
  const p = resolveSheetTheme(t, { major: true, glow: false, font: "sans-serif" });
  for (const css of [p.grid.fine.dot, p.grid.fine.line]) assert.match(css.replaceAll(" ", ""), /255,0,136/);
  assert.equal(lookOf(t).map!("rgb(0,0,0)"), "rgb(64,80,96)");
  assert.equal(lookOf(t).map!("rgb(245,20,5)"), "rgb(245,20,5)");
  assert.equal(lookOf(t).map!("rgba(0,0,0,0.25)"), "rgba(64,80,96,0.25)");
  assert.match(lookOf(LEITWARTE).map!("rgba(240,0,0,0)")!, /^rgba\([\d,]+,0\)$/);
  assert.equal(lookOf(PAPIER).map, undefined);
  assert.equal(withColors(PAPIER, { paper: "#121212" }).ink, LEITWARTE.ink);
  assert.equal(withColors(LEITWARTE, { paper: "#ffffff" }).ink, PAPIER.ink);
});

test("large zoom levels avoid oversized page textures", () => {
  assert.ok(fitsPageBitmap(2400, 1700));
  assert.ok(!fitsPageBitmap(8000, 8000));
  assert.ok(!fitsPageBitmap(25000, 1400));
});
