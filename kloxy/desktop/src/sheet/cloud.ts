// Revisionswolke: Pfad um ein Rechteck.

/** Wolke um ein Rechteck (Bildschirmpunkte): ein Bogen je Stück Kante, nach aussen gewölbt. Der Pfad ist offen für `stroke`. */
export function cloudPath(ctx: CanvasRenderingContext2D, x0: number, y0: number, x1: number, y1: number, bump: number) {
  const edges: [number, number, number, number, number, number][] = [
    [x0, y0, x1, y0, 0, -1],
    [x1, y0, x1, y1, 1, 0],
    [x1, y1, x0, y1, 0, 1],
    [x0, y1, x0, y0, -1, 0],
  ];
  ctx.beginPath();
  ctx.moveTo(x0, y0);
  for (const [ax, ay, bx, by, nx, ny] of edges) {
    const len = Math.hypot(bx - ax, by - ay);
    const n = Math.max(1, Math.round(len / bump));
    for (let i = 0; i < n; i++) {
      const t0 = i / n, t1 = (i + 1) / n;
      const mx = ax + (bx - ax) * ((t0 + t1) / 2), my = ay + (by - ay) * ((t0 + t1) / 2);
      ctx.quadraticCurveTo(mx + nx * bump * 0.9, my + ny * bump * 0.9, ax + (bx - ax) * t1, ay + (by - ay) * t1);
    }
  }
  ctx.closePath();
}
