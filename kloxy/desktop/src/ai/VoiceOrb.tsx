// Sprachwolke wie auf der Webseite: eine Kugel aus feinem 3D-Netz (Ikosaeder, dreimal unterteilt), Linien vorne hell,
// hinten leise, nur WebGL-Linien, kein Leuchten. Die Oberfläche wellt sich und färbt sich in Grün, Lindgrün und Blau
// (Farben aus design/feldbus.css).
//   idle    graues Netz, dreht langsam, atmet leise
//   listen  heller, kräuselt sich mit dem Mikrofon
//   think   dreht schneller, eine Welle läuft über die Kugel
//   speak   wellt sich mit der eigenen Stimme und färbt sich nach dem Pegel
// Gezeichnet wird nur, solange das Fenster sichtbar ist; in Ruhe mit halber Bildrate. Ohne WebGL bleibt ein ruhiger Ring.

import { useEffect, useRef } from "react";
import { readLevels, type OrbMode } from "./voiceLevel";

const VS = `
attribute vec3 aP;
uniform mat4 uM;
uniform mat3 uR;
uniform float uT, uLv, uHov, uThink;
varying float vF, vS;
float welle(vec3 p) {
  float h = 0.055 * sin(p.x * 3.1 + uT * 0.9) + 0.045 * sin(p.y * 3.7 - uT * 0.7 + p.z * 1.3)
          + 0.03 * sin((p.x + p.z) * 5.3 + uT * 1.3) + 0.02 * sin(p.y * 7.0 - p.x * 4.0 - uT * 1.7);
  h += uHov * 0.025 * sin(p.y * 9.0 - uT * 4.0);
  h += uThink * 0.05 * sin(p.y * 5.0 + p.x * 2.0 - uT * 5.0);
  h += uLv * (0.085 * sin(p.y * 6.0 - uT * 7.0) + 0.06 * sin(p.x * 8.0 + p.z * 5.0 + uT * 9.0) + 0.04 * sin(p.z * 11.0 - uT * 12.0));
  return h;
}
void main() {
  float w = welle(aP);
  vec3 q = aP * (1.0 + w);
  vec3 n = uR * aP;
  vF = n.z;
  vS = 0.5 + 0.5 * sin(aP.y * 2.4 + aP.x * 1.3 + uT * 0.8) + w * 3.0;
  gl_Position = uM * vec4(q, 1.0);
}`;

const FS = `
precision highp float;
uniform vec3 uGrau, uA, uB, uC;
uniform float uCol, uHov;
varying float vF, vS;
void main() {
  float s = clamp(vS, 0.0, 1.0);
  vec3 bunt = s < 0.5 ? mix(uA, uB, s * 2.0) : mix(uB, uC, (s - 0.5) * 2.0);
  vec3 c = mix(uGrau, bunt, clamp(uCol, 0.0, 1.0));
  float a = mix(0.07, 0.62, smoothstep(-0.75, 0.85, vF)) * (0.85 + 0.3 * uHov);
  gl_FragColor = vec4(c * a, a);
}`;

type Rgb = [number, number, number];

/** CSS-Farbe → RGB 0 … 1 (über ein Hilfselement, damit jede Schreibweise geht). */
function cssColor(name: string, fallback: Rgb): Rgb {
  const raw = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  if (!raw) return fallback;
  const el = document.createElement("span");
  el.style.color = raw;
  el.style.display = "none";
  document.body.appendChild(el);
  const m = getComputedStyle(el).color.match(/[\d.]+/g);
  el.remove();
  return m && m.length >= 3 ? [Number(m[0]) / 255, Number(m[1]) / 255, Number(m[2]) / 255] : fallback;
}

function palette() {
  return {
    grau: cssColor("--ink-muted", [0.6, 0.63, 0.67]),
    a: cssColor("--fb-gruen", [0.12, 0.71, 0.42]),
    b: cssColor("--fb-lind", [0.71, 0.87, 0.3]),
    c: cssColor("--fb-blau", [0.29, 0.55, 0.98]),
  };
}

/** Netz: Ikosaeder, dreimal unterteilt und auf die Kugel gezogen (gleichmässige Dreiecke, keine Pole). */
function mesh(): { pts: Float32Array; lines: Uint16Array } {
  const g = (1 + Math.sqrt(5)) / 2;
  const v0 = [[-1, g, 0], [1, g, 0], [-1, -g, 0], [1, -g, 0], [0, -1, g], [0, 1, g], [0, -1, -g], [0, 1, -g], [g, 0, -1], [g, 0, 1], [-g, 0, -1], [-g, 0, 1]];
  let f = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
  const norm = (p: number[]) => {
    const l = Math.hypot(...p);
    return p.map((x) => x / l);
  };
  const pkt = v0.map(norm);
  for (let stufe = 0; stufe < 3; stufe++) {
    const mitte = new Map<string, number>();
    const neu: number[][] = [];
    const m = (a: number, b: number) => {
      const k = a < b ? `${a},${b}` : `${b},${a}`;
      if (!mitte.has(k)) {
        pkt.push(norm(pkt[a].map((x, i) => (x + pkt[b][i]) / 2)));
        mitte.set(k, pkt.length - 1);
      }
      return mitte.get(k)!;
    };
    for (const [a, b, c] of f) {
      const ab = m(a, b), bc = m(b, c), ca = m(c, a);
      neu.push([a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]);
    }
    f = neu;
  }
  const kanten = new Set<number>();
  const lines: number[] = [];
  for (const [a, b, c] of f)
    for (const [x, y] of [[a, b], [b, c], [c, a]]) {
      const k = x < y ? x * 65536 + y : y * 65536 + x;
      if (!kanten.has(k)) {
        kanten.add(k);
        lines.push(x, y);
      }
    }
  return { pts: new Float32Array(pkt.flat()), lines: new Uint16Array(lines) };
}

function setup(gl: WebGLRenderingContext) {
  const sh = (type: number, src: string) => {
    const s = gl.createShader(type);
    if (!s) return null;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    return gl.getShaderParameter(s, gl.COMPILE_STATUS) ? s : null;
  };
  const vs = sh(gl.VERTEX_SHADER, VS);
  const fs = sh(gl.FRAGMENT_SHADER, FS);
  const prog = gl.createProgram();
  if (!vs || !fs || !prog) return null;
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;
  gl.useProgram(prog);
  const { pts, lines } = mesh();
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, pts, gl.STATIC_DRAW);
  const aP = gl.getAttribLocation(prog, "aP");
  gl.enableVertexAttribArray(aP);
  gl.vertexAttribPointer(aP, 3, gl.FLOAT, false, 0, 0);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, lines, gl.STATIC_DRAW);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  const u: Record<string, WebGLUniformLocation | null> = {};
  for (const n of ["uM", "uR", "uT", "uLv", "uHov", "uThink", "uCol", "uGrau", "uA", "uB", "uC"]) u[n] = gl.getUniformLocation(prog, n);
  return { u, count: lines.length };
}

// Kamera wie auf der Webseite: Abstand 6, Öffnung 30°
const D = 6;
const FOV = (30 * Math.PI) / 180;

/** Projektion × Drehung (um x, dann y) × Grösse; dazu die Drehung allein für „vorne/hinten“. */
function matrices(ax: number, ay: number, s: number, asp: number): { m: Float32Array; r: Float32Array } {
  const t = 1 / Math.tan(FOV / 2), n = 0.1, f = 20;
  const P = [t / asp, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) / (n - f), -1, 0, 0, (2 * f * n) / (n - f), 0];
  const cx = Math.cos(ax), sx = Math.sin(ax), cy = Math.cos(ay), sy = Math.sin(ay);
  const R = [cy, sx * sy, -cx * sy, 0, cx, sx, sy, -sx * cy, cx * cy];
  const Mo = [R[0] * s, R[1] * s, R[2] * s, 0, R[3] * s, R[4] * s, R[5] * s, 0, R[6] * s, R[7] * s, R[8] * s, 0, 0, 0, -D, 1];
  const o = new Float32Array(16);
  for (let c = 0; c < 4; c++)
    for (let r = 0; r < 4; r++) {
      let v = 0;
      for (let k = 0; k < 4; k++) v += P[k * 4 + r] * Mo[c * 4 + k];
      o[c * 4 + r] = v;
    }
  return { m: o, r: new Float32Array(R) };
}

export function VoiceOrb({ mode, size }: { mode: OrbMode; size: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const fallback = useRef<HTMLDivElement>(null);
  const modeRef = useRef(mode);
  modeRef.current = mode;

  useEffect(() => {
    const cv = canvas.current;
    if (!cv) return;
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const gl = cv.getContext("webgl", { premultipliedAlpha: true, antialias: true, alpha: true });
    const g = gl ? setup(gl) : null;
    if (!gl || !g) cv.style.display = "none";
    else if (fallback.current) fallback.current.style.display = "none";

    let colors = palette();
    const watch = new MutationObserver(() => (colors = palette()));
    watch.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "data-scheme", "style", "class"] });

    let raf = 0;
    let frame = 0;
    let level = 0;
    let hov = 0;
    let think = 0;
    let col = 0;
    let spin = 0;
    let time = Math.random() * 50;
    let last = performance.now();
    const draw = (now: number) => {
      raf = requestAnimationFrame(draw);
      const m = modeRef.current;
      // in Ruhe genügt die halbe Bildrate
      if (m === "idle" && hov < 0.01 && think < 0.01 && level < 0.01 && ++frame % 2) return;
      const dt = Math.min((now - last) / 1000, 0.1);
      last = now;
      const lv = readLevels(m).level;
      // schnell hoch, langsam runter: Silben sichtbar, kein Flackern
      level += (lv - level) * (lv > level ? 0.45 : 0.1);
      hov += ((m === "listen" ? 1 : 0) - hov) * 0.08;
      think += ((m === "think" ? 1 : 0) - think) * 0.05;
      // Farbe: beim Sprechen nach dem Pegel, beim Zuhören und Denken ein Hauch
      const want = m === "speak" ? 0.25 + level * 1.6 : m === "listen" ? 0.3 + level * 0.8 : m === "think" ? 0.35 : 0;
      col += (want - col) * 0.08;
      const k = reduced ? 0.15 : 1;
      time += dt * k;
      spin += dt * k * (0.16 + 0.5 * think);
      if (gl && g) {
        const dpr = Math.min(window.devicePixelRatio || 1, 2);
        const pw = Math.max(1, Math.round(cv.clientWidth * dpr));
        const ph = Math.max(1, Math.round(cv.clientHeight * dpr));
        if (cv.width !== pw || cv.height !== ph) {
          cv.width = pw;
          cv.height = ph;
        }
        gl.viewport(0, 0, cv.width, cv.height);
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
        // die Kugel füllt das Feld knapp (Radius 1 ≈ 62 % der halben Höhe, mit Platz für die Wellen)
        const r = 1.1 * (1 + 0.05 * hov + 0.06 * level);
        const { m: mm, r: rr } = matrices(0.35 + 0.12 * Math.sin(time * 0.21), spin, r, cv.width / cv.height);
        gl.uniformMatrix4fv(g.u.uM, false, mm);
        gl.uniformMatrix3fv(g.u.uR, false, rr);
        gl.uniform1f(g.u.uT, time);
        gl.uniform1f(g.u.uLv, level);
        gl.uniform1f(g.u.uHov, hov);
        gl.uniform1f(g.u.uThink, think);
        gl.uniform1f(g.u.uCol, col);
        gl.uniform3fv(g.u.uGrau, colors.grau);
        gl.uniform3fv(g.u.uA, colors.a);
        gl.uniform3fv(g.u.uB, colors.b);
        gl.uniform3fv(g.u.uC, colors.c);
        gl.drawElements(gl.LINES, g.count, gl.UNSIGNED_SHORT, 0);
      } else if (fallback.current) {
        const s = 0.9 + 0.1 * level + 0.03 * Math.sin(time * 1.2);
        fallback.current.style.transform = `scale(${s.toFixed(3)})`;
      }
    };
    const start = () => {
      cancelAnimationFrame(raf);
      if (document.visibilityState === "visible") {
        last = performance.now();
        raf = requestAnimationFrame(draw);
      }
    };
    document.addEventListener("visibilitychange", start);
    start();
    return () => {
      cancelAnimationFrame(raf);
      watch.disconnect();
      document.removeEventListener("visibilitychange", start);
      gl?.getExtension("WEBGL_lose_context")?.loseContext();
    };
  }, []);

  return (
    <div className="vo" style={{ width: size, height: size }} aria-hidden="true">
      <canvas ref={canvas} className="vo-canvas" />
      <div ref={fallback} className="vo-fallback" />
    </div>
  );
}
