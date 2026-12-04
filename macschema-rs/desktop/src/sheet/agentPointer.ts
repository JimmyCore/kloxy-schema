// Agenten-Zeiger auf dem Blatt (aus swarm.rs von msedit): jeder Agent, der arbeitet, hat einen farbigen Zeiger mit Namen.
// Der Kern führt die Werkzeuge sofort aus und meldet nur die Orte (Blatt, Rahmen, Punkt, Leitungsweg). Hier gleitet der
// Zeiger der Reihe nach zu diesen Orten, "klickt" (Ring), umrahmt, was sich geändert hat, und blendet sich nach der Arbeit aus.
// Die Ansicht folgt dem Zeiger nie; liegt er auf einem Blatt ausserhalb des Bildes, steht ein Schild am unteren Rand.

import type { AiPointer, AiPointerStep } from "../ipc";

type P = [number, number];

/** Farben nach Agent, kräftig genug auf weissem Papier und nicht das Grün des Vorschlags. */
const AGENT_COLORS = ["#7c3aed", "#0284c7", "#ea580c", "#db2777", "#ca8a04", "#0d9488"];

/** Umrechnung eines Blatts auf den Bildschirm (wie `Cam` in render.ts, ohne Pixeldichte). */
export interface Place {
  zoom: number;
  ox: number;
  oy: number;
  paperH: number;
  /** das Blatt liegt (zum Teil) im Bild */
  on: boolean;
}

type Fx =
  | { k: "trail"; page: number; path: P[]; t0: number; dur: number; gone: number }
  | { k: "ripple"; page: number; p: P; t0: number }
  | { k: "pop"; page: number; r: [number, number, number, number]; t0: number };

interface State {
  session: number;
  name: string;
  color: string;
  active: boolean;
  thinking: boolean;
  lastSeq: number;
  queue: AiPointerStep[];
  /** Blatt, auf dem der Zeiger steht */
  page: number;
  from: P;
  to: P;
  t0: number;
  dur: number;
  along: { path: P[]; t0: number; dur: number } | null;
  /** Schritt, zu dem der Zeiger gerade gleitet, und wann er klickt */
  going: { step: AiPointerStep; at: number } | null;
  /** zuletzt bearbeiteter Rahmen (bleibt als dünner Rahmen stehen, solange der Zeiger da ist) */
  mark: { page: number; r: [number, number, number, number] } | null;
  fx: Fx[];
  /** Zeit der letzten Bewegung oder des Endes der Arbeit (Ausblenden beginnt 1,8 s danach) */
  quiet: number;
  placed: boolean;
}

const FADE_AFTER = 1800;
const FADE_FOR = 800;
const ease = (e: number) => (e < 0.5 ? 4 * e * e * e : 1 - Math.pow(-2 * e + 2, 3) / 2);
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));
const dist = (a: P, b: P) => Math.hypot(b[0] - a[0], b[1] - a[1]);

function pointAlong(path: P[], f: number): P {
  let total = 0;
  for (let i = 1; i < path.length; i++) total += dist(path[i - 1], path[i]);
  let left = total * f;
  for (let i = 1; i < path.length; i++) {
    const l = dist(path[i - 1], path[i]);
    if (left <= l && l > 0) {
      const k = left / l;
      return [path[i - 1][0] + (path[i][0] - path[i - 1][0]) * k, path[i - 1][1] + (path[i][1] - path[i - 1][1]) * k];
    }
    left -= l;
  }
  return path[path.length - 1];
}

function pathUntil(path: P[], f: number): P[] {
  let total = 0;
  for (let i = 1; i < path.length; i++) total += dist(path[i - 1], path[i]);
  let left = total * f;
  const out: P[] = [path[0]];
  for (let i = 1; i < path.length; i++) {
    const l = dist(path[i - 1], path[i]);
    if (left >= l) {
      out.push(path[i]);
      left -= l;
    } else {
      if (l > 0) out.push([path[i - 1][0] + ((path[i][0] - path[i - 1][0]) * left) / l, path[i - 1][1] + ((path[i][1] - path[i - 1][1]) * left) / l]);
      break;
    }
  }
  return out;
}

export class AgentPointers {
  private states = new Map<number, State>();

  get any(): boolean {
    return this.states.size > 0;
  }

  /** Neues Zustandsbild des Kerns: neue Schritte in die Warteschlange, Zeiger ohne Meldung gelten als fertig. */
  update(list: AiPointer[], now: number) {
    const seen = new Set<number>();
    for (const p of list) {
      seen.add(p.session);
      let s = this.states.get(p.session);
      const top = p.steps.length ? p.steps[p.steps.length - 1].seq : 0;
      if (!s) {
        // erst jetzt gesehen: nur einen arbeitenden Agenten zeigen, und nur seine letzten Schritte abspielen
        if (!p.active) continue;
        s = { session: p.session, name: p.name, color: AGENT_COLORS[p.color % AGENT_COLORS.length], active: true, thinking: p.thinking, lastSeq: 0, queue: [], page: -1, from: [0, 0], to: [0, 0], t0: now, dur: 0, along: null, going: null, mark: null, fx: [], quiet: now, placed: false };
        s.lastSeq = Math.max(0, (p.steps[Math.max(0, p.steps.length - 4)]?.seq ?? 1) - 1);
        this.states.set(p.session, s);
      }
      if (top < s.lastSeq) {
        // neues Gespräch: von vorn
        s.lastSeq = 0;
        s.queue = [];
        s.going = null;
      }
      for (const st of p.steps) {
        if (st.seq > s.lastSeq) {
          s.queue.push(st);
          s.lastSeq = st.seq;
        }
      }
      s.name = p.name;
      s.color = AGENT_COLORS[p.color % AGENT_COLORS.length];
      s.thinking = p.thinking;
      if (s.active && !p.active) s.quiet = now;
      s.active = p.active;
    }
    for (const [id, s] of this.states) {
      if (!seen.has(id) && s.active) {
        s.active = false;
        s.thinking = false;
        s.quiet = now;
      }
    }
  }

  private pos(s: State, now: number): P {
    if (s.along && now >= s.along.t0) return pointAlong(s.along.path, clamp((now - s.along.t0) / s.along.dur, 0, 1));
    const e = s.dur <= 0 ? 1 : clamp((now - s.t0) / s.dur, 0, 1);
    const k = ease(e);
    const [dx, dy] = [s.to[0] - s.from[0], s.to[1] - s.from[1]];
    // ein leichter Bogen, wie eine Hand die Maus führt
    const bow = Math.sin(Math.PI * e) * 0.08;
    return [s.from[0] + dx * k - dy * bow, s.from[1] + dy * k + dx * bow];
  }

  /** Nächsten Schritt beginnen: zum Ort gleiten, bei Leitungen danach den Weg entlang. */
  private go(s: State, st: AiPointerStep, now: number) {
    const here: P = s.placed && s.page === st.page ? this.pos(s, now) : [st.point[0] - 60, st.point[1] - 40];
    // wartet viel, geht es schneller (der Zeiger soll nicht hinterherhinken)
    const pace = s.queue.length > 6 ? 0.25 : s.queue.length > 2 ? 0.5 : 0.8;
    s.from = here;
    s.to = st.point;
    s.page = st.page;
    s.t0 = now;
    s.dur = clamp(0.2 + dist(here, st.point) / 1400, 0.22, 0.7) * pace * 1000;
    s.along = null;
    s.placed = true;
    let end = now + s.dur;
    if (st.path.length >= 2) {
      let len = 0;
      for (let i = 1; i < st.path.length; i++) len += dist(st.path[i - 1], st.path[i]);
      const draw = clamp(len / 1000, 0.2, 0.8) * pace * 1000;
      s.fx.push({ k: "trail", page: st.page, path: st.path, t0: end, dur: draw, gone: Infinity });
      s.along = { path: st.path, t0: end, dur: draw };
      end += draw;
    }
    s.going = { step: st, at: end + 80 * pace };
  }

  /** Der Zeiger ist angekommen: Ring, Rahmen um das Neue, die Leitungsspur verblasst. */
  private click(s: State, st: AiPointerStep, now: number) {
    const at = this.pos(s, now);
    s.from = at;
    s.to = at;
    s.dur = 0;
    s.along = null;
    for (const f of s.fx) if (f.k === "trail" && !isFinite(f.gone)) f.gone = now + 450;
    s.fx.push({ k: "ripple", page: st.page, p: at, t0: now }, { k: "pop", page: st.page, r: st.rect, t0: now });
    s.mark = { page: st.page, r: st.rect };
    s.quiet = now;
    s.going = null;
  }

  private tick(now: number) {
    for (const s of this.states.values()) {
      for (let guard = 0; guard < 40; guard++) {
        if (s.going) {
          if (now < s.going.at) break;
          this.click(s, s.going.step, s.going.at);
        } else if (s.queue.length) {
          this.go(s, s.queue.shift()!, now);
        } else break;
      }
      s.fx = s.fx.filter((f) => (f.k === "trail" ? now < f.gone : f.k === "ripple" ? now < f.t0 + 500 : now < f.t0 + 700));
    }
    // fertig und ausgeblendet: weg
    for (const [id, s] of this.states) {
      const idle = !s.active && !s.going && !s.queue.length;
      if (idle && now > s.quiet + FADE_AFTER + FADE_FOR) this.states.delete(id);
    }
  }

  /** Zeichnet alle Zeiger. `place` rechnet ein Blatt auf den Bildschirm um. Liefert true, solange etwas in Bewegung ist. */
  draw(ctx: CanvasRenderingContext2D, dpr: number, place: (page: number) => Place | null, vw: number, vh: number, font: string, now: number): boolean {
    if (!this.states.size) return false;
    this.tick(now);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const chips: { s: State; alpha: number }[] = [];
    let moving = false;
    for (const s of this.states.values()) {
      const idle = !s.active && !s.going && !s.queue.length;
      const alpha = idle ? 1 - clamp((now - s.quiet - FADE_AFTER) / FADE_FOR, 0, 1) : 1;
      if (alpha <= 0) continue;
      // Bild für Bild nur, solange sich etwas ändert: Gleiten, Wirkungen, "denkt …", Warten und Ausblenden nach der Arbeit
      if (s.going || s.queue.length || s.fx.length || (s.thinking && s.active) || idle) moving = true;
      const scr = (page: number, p: P): P | null => {
        const c = place(page);
        return c ? [c.ox + p[0] * c.zoom, c.oy + (c.paperH - p[1]) * c.zoom] : null;
      };
      ctx.save();
      ctx.strokeStyle = s.color;
      ctx.fillStyle = s.color;
      // bleibender Rahmen um das zuletzt Bearbeitete
      if (s.mark) {
        const a = scr(s.mark.page, [s.mark.r[0], s.mark.r[3]]);
        const b = scr(s.mark.page, [s.mark.r[2], s.mark.r[1]]);
        if (a && b) {
          ctx.globalAlpha = 0.7 * alpha;
          ctx.lineWidth = 1.5;
          ctx.setLineDash([4, 3]);
          ctx.strokeRect(a[0] - 2, a[1] - 2, b[0] - a[0] + 4, b[1] - a[1] + 4);
          ctx.setLineDash([]);
        }
      }
      for (const f of s.fx) {
        if (f.k === "trail") {
          if (now < f.t0) continue;
          const part = pathUntil(f.path, clamp((now - f.t0) / f.dur, 0, 1)).map((p) => scr(f.page, p));
          if (part.length < 2 || part.some((p) => !p)) continue;
          ctx.globalAlpha = 0.9 * alpha * (isFinite(f.gone) ? clamp((f.gone - now) / 450, 0, 1) : 1);
          ctx.lineWidth = 2.4;
          ctx.lineJoin = "round";
          ctx.beginPath();
          part.forEach((p, i) => (i ? ctx.lineTo(p![0], p![1]) : ctx.moveTo(p![0], p![1])));
          ctx.stroke();
        } else if (f.k === "ripple") {
          const e = clamp((now - f.t0) / 500, 0, 1);
          const c = scr(f.page, f.p);
          if (!c) continue;
          ctx.globalAlpha = (1 - e) * alpha;
          ctx.lineWidth = 2;
          ctx.beginPath();
          ctx.arc(c[0], c[1], 4 + 16 * e, 0, Math.PI * 2);
          ctx.stroke();
        } else {
          const e = clamp((now - f.t0) / 700, 0, 1);
          const a = scr(f.page, [f.r[0], f.r[3]]);
          const b = scr(f.page, [f.r[2], f.r[1]]);
          if (!a || !b) continue;
          const g = 3 + 8 * (1 - e);
          ctx.globalAlpha = (1 - e) * alpha;
          ctx.lineWidth = 2;
          ctx.strokeRect(a[0] - g, a[1] - g, b[0] - a[0] + 2 * g, b[1] - a[1] + 2 * g);
        }
      }
      ctx.restore();
      if (!s.placed) continue;
      const c = place(s.page);
      const tip = c && scr(s.page, this.pos(s, now));
      if (c && tip && c.on && tip[0] > -40 && tip[0] < vw + 40 && tip[1] > -40 && tip[1] < vh + 40) this.arrow(ctx, tip, s, font, now, alpha);
      else chips.push({ s, alpha });
    }
    // Zeiger auf einem Blatt, das nicht im Bild ist: Schild unten links, die Ansicht bleibt stehen
    let x = 12;
    for (const { s, alpha } of chips) {
      ctx.save();
      ctx.font = `600 12px ${font}`;
      const text = `${s.name}, Blatt ${s.page}`;
      const w = ctx.measureText(text).width + 26;
      ctx.globalAlpha = alpha;
      ctx.fillStyle = s.color;
      ctx.fillRect(x, vh - 72, w, 22);
      ctx.fillStyle = "#fff";
      ctx.beginPath();
      ctx.arc(x + 9, vh - 61, 3, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillText(text, x + 17, vh - 57);
      ctx.restore();
      x += w + 8;
    }
    return moving;
  }

  private arrow(ctx: CanvasRenderingContext2D, tip: P, s: State, font: string, now: number, alpha: number) {
    const a: P[] = [[0, 0], [0, 17], [4.6, 13.2], [7.8, 20.4], [10.6, 19.2], [7.5, 12.2], [12.8, 12.2]];
    const path = (dx: number, dy: number) => {
      ctx.beginPath();
      a.forEach(([x, y], i) => (i ? ctx.lineTo(tip[0] + x + dx, tip[1] + y + dy) : ctx.moveTo(tip[0] + x + dx, tip[1] + y + dy)));
      ctx.closePath();
    };
    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.fillStyle = "rgba(0,0,0,0.24)";
    path(1.2, 2);
    ctx.fill();
    ctx.fillStyle = s.color;
    ctx.strokeStyle = "#fff";
    ctx.lineWidth = 1.4;
    ctx.lineJoin = "round";
    path(0, 0);
    ctx.fill();
    ctx.stroke();
    const label = s.thinking && s.active ? `${s.name} denkt${".".repeat(1 + (Math.floor(now / 330) % 3))}` : s.name;
    ctx.font = `600 12px ${font}`;
    const w = ctx.measureText(label).width + 12;
    ctx.fillStyle = s.color;
    ctx.fillRect(tip[0] + 12, tip[1] + 18, w, 20);
    ctx.fillStyle = "#fff";
    ctx.fillText(label, tip[0] + 18, tip[1] + 32);
    ctx.restore();
  }
}
