// Messlauf (Prüfstand): Laden, Zeichnen, Rundlauf Zeiger → Overlay, Ziehen, Scrollen, Bilder.
// Start: `kloxy <Schema.ewf> --bench <ergebnis.json>`; schreibt die Datei und beendet das Programm.

import { resources } from "./resources";
import { coreBench } from "./benchIpc";
import { core, type InputEv, type Workspace } from "./ipc";
import { pageTransport } from "./transport";
import type { SheetController } from "./sheet";
import { decodePage, prepareImages, renderPage } from "./sheet";

const log = (m: string) => coreBench.benchLog(`${Math.round(performance.now())} ms  ${m}`);
const frame = () => new Promise<number>((r) => requestAnimationFrame((t) => r(t)));

function stats(v: number[]) {
  if (!v.length) return null;
  const s = [...v].sort((a, b) => a - b);
  const q = (p: number) => s[Math.min(s.length - 1, Math.floor(p * (s.length - 1)))];
  const r = (x: number) => Math.round(x * 100) / 100;
  return { n: v.length, avg: r(v.reduce((a, b) => a + b, 0) / v.length), p50: r(q(0.5)), p95: r(q(0.95)), max: r(s[s.length - 1]) };
}

async function save(name: string, blob: Blob) {
  await coreBench.benchSave(name, new Uint8Array(await blob.arrayBuffer()));
}

export async function runBench(ctl: SheetController, ws: Workspace) {
  const report: Record<string, unknown> = {};
  report.env = {
    dpr: window.devicePixelRatio,
    viewport: [window.innerWidth, window.innerHeight],
    screen: [screen.width, screen.height],
    userAgent: navigator.userAgent,
    pages: ws.pages.length,
    openMs: Math.round(ws.open_ms),
    error: ws.error,
  };
  await log("Messlauf beginnt");
  await frame();
  await log("erstes Bild");
  ctl.fitWidth();
  const replay = await resources(ctl, ctl.pages[0]?.info.num ?? 0);
  if (replay) {
    report.resources = replay;
    await coreBench.benchDone(JSON.stringify(report, null, 2));
    return;
  }
  const fitZoom = ctl.zoom;
  const dpr = ctl.dpr;

  // 1. Jedes Blatt: holen (Kern baut die Zeichenliste), nochmals holen (Kern hat sie), dekodieren, rendern
  const pages = [];
  for (const p of ctl.pages) {
    const num = p.info.num;
    await log(`Blatt ${num}`);
    let t = performance.now();
    const buf1 = await core.page(num);
    if (num === ctl.pages[0].info.num) await log(`Transport: ${pageTransport}`);
    const fetchCold = performance.now() - t;
    t = performance.now();
    const data = decodePage(buf1);
    await prepareImages(data);
    const decode = performance.now() - t;
    const coreCold = data.coreUs / 1000;
    t = performance.now();
    const buf2 = await core.page(num);
    const fetchWarm = performance.now() - t;
    const coreWarm = Number(new DataView(buf2).getBigUint64(buf2.byteLength - 8, true)) / 1000;
    const rFit = renderPage(data, fitZoom, dpr);
    const r100 = renderPage(data, 1.0, dpr);
    p.data = data;
    pages.push({
      num,
      title: p.info.title,
      items: data.items.length,
      texts: data.items.filter((i) => i.k === 1).length,
      kB: Math.round(data.bytes / 1024),
      coreBuildMs: +coreCold.toFixed(2),
      fetchColdMs: +fetchCold.toFixed(2),
      coreWarmMs: +coreWarm.toFixed(2),
      fetchWarmMs: +fetchWarm.toFixed(2),
      decodeMs: +decode.toFixed(2),
      renderFitMs: +rFit.ms.toFixed(2),
      render100Ms: +r100.ms.toFixed(2),
      totalFitMs: +(fetchCold + decode + rFit.ms).toFixed(2),
    });
  }
  report.pages = pages;
  report.pageTransport = pageTransport;
  report.pagesSummary = {
    totalFitMs: stats(pages.map((p) => p.totalFitMs)),
    fetchColdMs: stats(pages.map((p) => p.fetchColdMs)),
    renderFitMs: stats(pages.map((p) => p.renderFitMs)),
    render100Ms: stats(pages.map((p) => p.render100Ms)),
    decodeMs: stats(pages.map((p) => p.decodeMs)),
  };
  ctl.autoLoad = true;

  // Arbeitsblatt: 11 (Hauptstrom), sonst das Blatt mit den meisten Einträgen
  const work = ctl.pages.find((p) => p.info.num === 11) ?? [...ctl.pages].sort((a, b) => (b.data?.items.length ?? 0) - (a.data?.items.length ?? 0))[0];
  const wnum = work.info.num;
  const slot = ctl.layout().find((s) => s.num === wnum)!;
  ctl.scrollTo(slot.top - 40);
  await log("settle");
  await ctl.settle();

  await log("Hover");
  // 2. Hover: Zeiger über das Blatt, Rundlauf und Zeit bis zum fertigen Overlay
  const frameRect = work.data!.frame;
  // a) Stoss: 300 Aufträge ohne Pause (Belastungsprobe), b) ein Auftrag pro Bild (so sendet die Blattansicht)
  for (const mode of ["burst", "perFrame"] as const) {
  const hover = { rtt: [] as number[], core: [] as number[], ipc: [] as number[], overlay: [] as number[], toPixels: [] as number[] };
  for (let i = 0; i < 300; i++) {
    if (mode === "perFrame") await frame();
    const ev: InputEv = {
      kind: "move",
      page: wnum,
      x: frameRect[0] + ((i % 20) / 20) * frameRect[2] + 3,
      y: frameRect[1] + (Math.floor(i / 20) / 15) * frameRect[3] + 3,
      tol: 5 / ctl.zoom,
    };
    const t0 = performance.now();
    const out = await core.input(ev);
    const t1 = performance.now();
    await ctl.apply(ev, out);
    ctl.drawOverlay();
    const t2 = performance.now();
    hover.rtt.push(t1 - t0);
    hover.core.push(out.core_us / 1000);
    hover.ipc.push(t1 - t0 - out.core_us / 1000);
    hover.overlay.push(t2 - t1);
    hover.toPixels.push(t2 - t0);
  }
  report[mode === "burst" ? "hoverBurst" : "hover"] = { rttMs: stats(hover.rtt), coreMs: stats(hover.core), ipcMs: stats(hover.ipc), overlayMs: stats(hover.overlay), inputToPixelsMs: stats(hover.toPixels) };
  }

  await log("Ziehen");
  // 3. Gerät ziehen (Leitungen folgen), loslassen, neuer Stand sichtbar
  const target = await coreBench.benchTarget(wnum);
  if (target) {
    const drag = { rtt: [] as number[], core: [] as number[], overlay: [] as number[], toPixels: [] as number[] };
    let baseRerender = 0;
    const down: InputEv = { kind: "down", page: wnum, x: target[0], y: target[1], tol: 5 / ctl.zoom };
    await ctl.apply(down, await core.input(down));
    for (let k = 1; k <= 80; k++) {
      const ev: InputEv = { kind: "move", page: wnum, x: target[0] + k, y: target[1] + k * 0.5, tol: 5 / ctl.zoom };
      const t0 = performance.now();
      const out = await core.input(ev);
      const t1 = performance.now();
      await ctl.apply(ev, out);
      if (ctl.dirty) {
        const tb = performance.now();
        ctl.drawBase();
        baseRerender += performance.now() - tb;
      }
      ctl.drawOverlay();
      const t2 = performance.now();
      drag.rtt.push(t1 - t0);
      drag.core.push(out.core_us / 1000);
      drag.overlay.push(t2 - t1);
      drag.toPixels.push(t2 - t0);
      await frame();
    }
    await save(`ziehen-blatt${wnum}.png`, await canvasBlob(ctl));
    const up: InputEv = { kind: "up", page: wnum, x: target[0] + 80, y: target[1] + 40, tol: 5 / ctl.zoom };
    const t0 = performance.now();
    const outUp = await core.input(up);
    const t1 = performance.now();
    await ctl.apply(up, outUp);
    const t2 = performance.now();
    ctl.drawBase();
    ctl.drawOverlay();
    const t3 = performance.now();
    report.drag = {
      target,
      moveRttMs: stats(drag.rtt),
      moveCoreMs: stats(drag.core),
      overlayMs: stats(drag.overlay),
      inputToPixelsMs: stats(drag.toPixels),
      baseRerenderAtStartMs: +baseRerender.toFixed(2),
      commit: { committedGen: outUp.committed, rttMs: +(t1 - t0).toFixed(2), refetchMs: +(t2 - t1).toFixed(2), rerenderMs: +(t3 - t2).toFixed(2), totalMs: +(t3 - t0).toFixed(2) },
    };
    await save(`nach-ziehen-blatt${wnum}.png`, await canvasBlob(ctl));
  } else {
    report.drag = "kein Gerät mit Anschlüssen gefunden";
  }

  // 4. Fliessend durch alle Blätter scrollen (6 s), kalt (leerer Bild-Speicher) und warm
  const scrollPass = async (cold: boolean) => {
    ctl.setZoom(fitZoom);
    if (cold) ctl.clearCache();
    ctl.scrollY = 0;
    ctl.drawBase();
    await frame();
    const max = Math.max(0, ctl.contentHeight() - ctl.vh);
    const intervals: number[] = [];
    const work: number[] = [];
    let missingFrames = 0;
    const t0 = await frame();
    let last = t0;
    for (;;) {
      const t = await frame();
      intervals.push(t - last);
      last = t;
      const prog = Math.min(1, (t - t0) / 6000);
      ctl.scrollY = prog * max;
      const w0 = performance.now();
      if (ctl.drawBase()) missingFrames++;
      work.push(performance.now() - w0);
      if (prog >= 1) break;
    }
    const iv = stats(intervals)!;
    return { frames: intervals.length, fps: +(1000 / iv.avg).toFixed(1), intervalMs: iv, workMs: stats(work), over20ms: intervals.filter((x) => x > 20).length, over33ms: intervals.filter((x) => x > 33.4).length, framesWithBlankSheet: missingFrames };
  };
  await log("Scrollen kalt");
  report.scrollCold = await scrollPass(true);
  await log("Scrollen warm");
  report.scrollWarm = await scrollPass(false);

  await log("Zoom");
  // 5. Zoomschritt auf 100 % (alle sichtbaren Blätter neu rendern)
  ctl.scrollTo(slot.top - 40);
  ctl.rendersPerFrame = 99;
  const tz = performance.now();
  ctl.setZoom(1.0, { x: ctl.vw / 2, y: ctl.vh / 2 });
  ctl.drawBase();
  report.zoomTo100Ms = +(performance.now() - tz).toFixed(2);
  ctl.rendersPerFrame = 1;

  await log("Zoomfahrt");
  // 5b. Rad-Zoom als Animation (wie das Mausrad): das Blatt wird gestreckt statt neu gerastert, der Punkt unter dem Zeiger bleibt fest,
  // nach Ruhe kommt genau ein scharfes Bild je sichtbares Blatt
  {
    ctl.setZoom(fitZoom);
    ctl.scrollTo(slot.top - 40);
    await ctl.settle();
    const ax = ctl.vw * 0.6;
    const ay = ctl.vh * 0.4;
    const p0 = ctl.pageAt(ax, ay);
    const r0 = ctl.perf.rendered;
    const s0 = ctl.perf.scaled;
    const intervals: number[] = [];
    let drift = 0;
    const tStart = await frame();
    let last = tStart;
    ctl.zoomBy(1.16, { x: ax, y: ay });
    ctl.zoomBy(1.16, { x: ax, y: ay });
    ctl.zoomBy(1.16, { x: ax, y: ay });
    let frames = 0;
    while (ctl.cam.busy && frames < 240) {
      const t = await frame();
      intervals.push(t - last);
      last = t;
      frames++;
      const q = ctl.pageAt(ax, ay);
      if (p0 && q && q.num === p0.num) drift = Math.max(drift, Math.hypot(q.x - p0.x, q.y - p0.y) * ctl.zoom);
    }
    const tEnd = last;
    const rendersDuring = ctl.perf.rendered - r0;
    await new Promise((r) => setTimeout(r, 260));
    await ctl.settle();
    report.zoomAnim = {
      frames,
      durationMs: Math.round(tEnd - tStart),
      intervalMs: stats(intervals),
      over20ms: intervals.filter((x) => x > 20).length,
      scaledBlits: ctl.perf.scaled - s0,
      rendersDuringZoom: rendersDuring,
      rendersAfterRest: ctl.perf.rendered - r0 - rendersDuring,
      maxAnchorDriftPx: +drift.toFixed(2),
      finalZoom: +ctl.zoom.toFixed(4),
    };
    await save(`zoomfahrt-blatt${wnum}.png`, await canvasBlob(ctl));
    // Kamerafahrt zum Blatt und zurück: Dauer und Bildabstand
    const fly: number[] = [];
    const tf0 = await frame();
    let lf = tf0;
    ctl.scrollToPage(ctl.pages[0].info.num);
    let fframes = 0;
    while (ctl.cam.busy && fframes < 120) {
      const t = await frame();
      fly.push(t - lf);
      lf = t;
      fframes++;
    }
    report.flyToFirst = { frames: fframes, durationMs: Math.round(lf - tf0), intervalMs: stats(fly) };
    ctl.setZoom(fitZoom);
    ctl.scrollTo(slot.top - 40);
    await ctl.settle();
  }

  await log("Bilder");
  // 6. Bilder zur Prüfung der Schärfe
  const r100 = renderPage(work.data!, 1.0, dpr);
  await save(`blatt${wnum}-zoom100-dpr${dpr}.png`, await r100.canvas.convertToBlob({ type: "image/png" }));
  const rFit = renderPage(work.data!, fitZoom, dpr);
  await save(`blatt${wnum}-fit-dpr${dpr}.png`, await rFit.canvas.convertToBlob({ type: "image/png" }));
  ctl.setZoom(fitZoom);
  ctl.scrollTo(slot.top - 40);
  ctl.drawBase();
  ctl.drawOverlay();
  await save(`fenster-dpr${dpr}.png`, await canvasBlob(ctl));

  const mem = (performance as unknown as { memory?: { usedJSHeapSize: number } }).memory;
  report.jsHeapMB = mem ? Math.round(mem.usedJSHeapSize / 1048576) : null;
  report.cacheMB = Math.round((ctl.cachePx * 4) / 1048576);
  await log("fertig");
  await coreBench.benchDone(JSON.stringify(report, null, 2));
}

/** Grundebene und Overlay zusammen als PNG */
async function canvasBlob(ctl: SheetController): Promise<Blob> {
  const c = new OffscreenCanvas(ctl.base.width, ctl.base.height);
  const x = c.getContext("2d")!;
  x.drawImage(ctl.base, 0, 0);
  x.drawImage(ctl.over, 0, 0);
  return c.convertToBlob({ type: "image/png" });
}
