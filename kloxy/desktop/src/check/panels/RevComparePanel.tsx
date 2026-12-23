import { activateRow } from "../../shell/access";
import { useEffect, useRef, useState } from "react";
import { core } from "../../ipc";
import { check, type RevCompare } from "../ipc";
import { proj, type RevRow } from "../../project/ipc";
import { checkUi, cloudPath, decodePage, LIGHT_LOOK, prepareImages, renderPage, REV_COLORS, type PageData } from "../../sheet";
import { aimScroll, cloudRadius, cloudRect, compareZoom, fmtDate, hasOwnBox, isPageInput, parsePage, revLabel, sideBox, type CompareMode } from "../checkLogic";
import { store, view } from "../../state";
import { closePanel } from "../../shell/panels/index";
import { Btn, Win } from "../../project/projectUi";

type Box = [number, number, number, number];

export function RevComparePanel() {
  const start = checkUi.get().compare;
  const [rows, setRows] = useState<RevRow[]>([]);
  const [id, setId] = useState(start?.id ?? "");
  const [page, setPage] = useState(start?.page ?? store.get().page);
  const [pageText, setPageText] = useState(String(start?.page ?? store.get().page));
  const [mode, setMode] = useState<CompareMode>("fit");
  const [res, setRes] = useState<RevCompare | null>(null);
  const [msg, setMsg] = useState("");
  const [ver, setVer] = useState(0);
  const oldCv = useRef<HTMLCanvasElement>(null);
  const curCv = useRef<HTMLCanvasElement>(null);
  const oldBox = useRef<HTMLDivElement>(null);
  const curBox = useRef<HTMLDivElement>(null);
  const data = useRef<{ old: PageData | null; cur: PageData | null }>({ old: null, cur: null });
  const aim = useRef<Box | null>(null);
  const zoomRef = useRef(1);
  const syncing = useRef(false);
  const [sel, setSel] = useState(-1);
  useEffect(() => {
    void proj.revisions().then((i) => {
      const fr = i.revisions.filter((r) => r.frozen);
      setRows(fr);
      if (!id && fr.length) setId(fr[fr.length - 1].id);
    });
  }, []);
  useEffect(() => {
    if (!id || !page) return;
    let alive = true;
    setMsg("");
    void (async () => {
      try {
        const [oldBuf, curBuf, cmp] = await Promise.all([check.revOldPage(id, page).catch(() => null), core.page(page), check.revCompare(id, page)]);
        const o = oldBuf ? decodePage(oldBuf) : null;
        const c = decodePage(curBuf);
        if (o) await prepareImages(o);
        await prepareImages(c);
        if (!alive) return;
        data.current = { old: o, cur: c };
        setRes(cmp);
        setSel(-1);
        setMsg(cmp.existed ? "" : `Das Blatt ${page} gab es in Index ${cmp.index} noch nicht.`);
        setVer((v) => v + 1);
      } catch (e) {
        if (alive) setMsg(String(e));
      }
    })();
    return () => {
      alive = false;
    };
  }, [id, page]);
  // draw: both pages at the same scale, changes as clouds
  useEffect(() => {
    const { old, cur } = data.current;
    if (!cur || !curBox.current) return;
    const z = compareZoom(mode, curBox.current.clientWidth, cur.paper[2]);
    zoomRef.current = z;
    const look = view.sheet?.look ?? LIGHT_LOOK;
    const draw = (cv: HTMLCanvasElement | null, d: PageData | null, side: "old" | "cur") => {
      if (!cv) return;
      const ph = cur.paper[3];
      cv.width = Math.ceil(cur.paper[2] * z);
      cv.height = Math.ceil(ph * z);
      const ctx = cv.getContext("2d")!;
      ctx.fillStyle = look.paper;
      ctx.fillRect(0, 0, cv.width, cv.height);
      if (d) ctx.drawImage(renderPage(d, z, 1, undefined, look).canvas, 0, 0);
      else {
        ctx.fillStyle = "#888";
        ctx.font = "14px sans-serif";
        ctx.fillText("Dieses Blatt gab es damals nicht.", 16, 28);
      }
      ctx.lineWidth = 1.6;
      (res?.changes ?? []).forEach((c, i) => {
        const b = sideBox(c, side);
        if (!b || (side === "old" && !d)) return;
        const r = cloudRect(b, ph, z);
        ctx.strokeStyle = REV_COLORS[c.kind] ?? REV_COLORS["geändert"];
        ctx.lineWidth = i === sel ? 3 : 1.6;
        ctx.setLineDash(hasOwnBox(c, side) ? [] : [5, 3]);
        cloudPath(ctx, r.x0, r.y0, r.x1, r.y1, cloudRadius(r));
        ctx.stroke();
      });
      ctx.setLineDash([]);
    };
    draw(oldCv.current, old, "old");
    draw(curCv.current, cur, "cur");
    if (aim.current) {
      const b = aim.current;
      aim.current = null;
      const ph = cur.paper[3];
      for (const box of [oldBox.current, curBox.current]) {
        if (!box) continue;
        box.scrollTo(aimScroll(b, ph, z, box.clientWidth, box.clientHeight));
      }
    }
  }, [ver, mode, res, sel]);
  const link = (from: React.RefObject<HTMLDivElement | null>, to: React.RefObject<HTMLDivElement | null>) => () => {
    if (syncing.current || !from.current || !to.current) return;
    syncing.current = true;
    to.current.scrollLeft = from.current.scrollLeft;
    to.current.scrollTop = from.current.scrollTop;
    requestAnimationFrame(() => {
      syncing.current = false;
    });
  };
  const showChange = (i: number) => {
    const c = res?.changes[i];
    setSel(i);
    const b = c && (c.new_box ?? c.old_box);
    if (!b) return;
    aim.current = b;
    if (mode === "fit") setMode("1");
    else setVer((v) => v + 1);
  };
  const go = () => {
    const n = parsePage(pageText);
    if (n !== null) setPage(n);
  };
  const idx = rows.find((r) => r.id === id);
  const boxStyle: React.CSSProperties = { height: 360, overflow: "auto", border: "1px solid var(--line)", background: "var(--surface-0)", minWidth: 0 };
  return (
    <Win
      title="Revisionsvergleich"
      width={1240}
      height={620}
      hint={msg || undefined}
      onClose={closePanel}
      footer={
        <>
          <span className="sg-muted" style={{ marginRight: "auto" }}>Beide Blätter scrollen zusammen. Gestrichelt: die Änderung liegt nur auf der anderen Seite.</span>
          <Btn onClick={closePanel}>Schliessen</Btn>
        </>
      }
    >
      <div style={{ display: "flex", gap: 8, alignItems: "center", padding: "0 var(--form-pad)", flexWrap: "wrap" }}>
        <span className="sg-muted">Früherer Stand</span>
        <select className="sg-input" style={{ width: 280 }} value={id} id="compare-version" aria-label="Früherer Stand" onChange={(e) => setId(e.target.value)}>
          {rows.map((r) => (
            <option key={r.id} value={r.id}>{revLabel(r)}</option>
          ))}
        </select>
        <span className="sg-muted">Blatt</span>
        <input className="sg-input sg-mono" style={{ width: 72 }} value={pageText} aria-label="Blatt" onChange={(e) => isPageInput(e.target.value) && setPageText(e.target.value)} onKeyDown={(e) => e.key === "Enter" && go()} onBlur={go} />
        <span className="sg-muted">Ansicht</span>
        <select className="sg-input" style={{ width: 130 }} value={mode} aria-label="Ansicht" onChange={(e) => setMode(e.target.value as CompareMode)}>
          <option value="fit">Ganzes Blatt</option>
          <option value="1">100 %</option>
          <option value="2">200 %</option>
        </select>
      </div>
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8, padding: "0 var(--form-pad)" }}>
        <div className="sg-muted" style={{ fontWeight: 600 }}>{idx ? `Index ${idx.index} (${fmtDate(idx.date)})` : "Früherer Stand"}</div>
        <div className="sg-muted" style={{ fontWeight: 600 }}>Heute</div>
        <div ref={oldBox} style={boxStyle} onScroll={link(oldBox, curBox)}><canvas ref={oldCv} /></div>
        <div ref={curBox} style={boxStyle} onScroll={link(curBox, oldBox)}><canvas ref={curCv} /></div>
      </div>
      <div style={{ maxHeight: 96, overflow: "auto", padding: "0 var(--form-pad)" }}>
        {res && res.existed && res.changes.length === 0 && <span className="sg-muted">Keine Änderungen auf diesem Blatt.</span>}
        {(res?.changes ?? []).map((c, i) => (
          <div key={i} className={`sg-row${i === sel ? " is-selected" : ""}`} id={`compare-change-${i}`} role="button" tabIndex={0} onKeyDown={activateRow} aria-pressed={i===sel} onClick={() => showChange(i)} style={{ padding: 0 }}>
            <span style={{ color: REV_COLORS[c.kind], minWidth: 84 }}>{c.kind}</span>
            <span className="label">{c.what}</span>
          </div>
        ))}
      </div>
    </Win>
  );
}
