// Bewegungssystem: kleine Bausteine für Zoom, Verschieben, Ein- und Ausblenden (exponentielle Annäherung statt Feder:
// kein Überschwingen, nach einem Richtungswechsel keine Nachschwinger). Alles hängt an der Zeit (dt in ms), nie an der
// Bildrate: 60, 120 oder 144 Hz laufen gleich schnell. Die Dauern spiegeln die CSS-Variablen `--dur-*` in design/sg.css.
// `prefers-reduced-motion`: dann sind alle Wechsel sofort (Aufrufer fragen `reducedMotion()`).

/** Dauern in ms: schnell (Hover, Marke), normal (Menüs, Kamerafahrt kurz), langsam (Kamerafahrt weit). */
export const DUR = { fast: 90, base: 140, slow: 220 } as const;

/** Zeitkonstanten (ms) der exponentiellen Annäherung; 95 % des Wegs nach etwa 3 × tau. */
export const TAU = {
  /** Rad-Zoom: 95 % des Wegs nach rund 120 ms, ganz am Ziel nach rund 190 ms */
  zoom: 40,
  /** Rad-Rasten beim Scrollen: rund 150 ms */
  scroll: 50,
  /** Trägheit nach dem Loslassen beim Verschieben */
  inertia: 140,
} as const;

/** Zeit bis das Blatt nach dem Zoomen scharf neu gerastert wird (ms) */
export const SHARP_MS = 110;

/** Easing-Kurven als Funktionen auf 0…1 (gleiche Formen wie die CSS-Kurven in sg.css). */
export const EASE = {
  /** sanft anlaufen, sanft ankommen (Kamerafahrt) */
  inOut: (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2),
  /** schnell los, lang ausklingen (entspricht cubic-bezier(0.2, 0, 0, 1) etwa) */
  out: (t: number) => 1 - Math.pow(1 - t, 3),
  /** wie `out`, noch ruhiger am Ende */
  outQuint: (t: number) => 1 - Math.pow(1 - t, 5),
  /** weiche Stufe für Ein- und Ausblenden */
  smooth: (t: number) => t * t * (3 - 2 * t),
} as const;

let reduced: MediaQueryList | null = null;

/** Der Nutzer will keine Bewegung (Systemeinstellung): Zoom, Fahrt, Trägheit und Blenden laufen sofort. */
export function reducedMotion(): boolean {
  try {
    reduced ??= window.matchMedia("(prefers-reduced-motion: reduce)");
    return reduced.matches;
  } catch {
    return false;
  }
}

export const clamp = (v: number, lo: number, hi: number) => (v < lo ? lo : v > hi ? hi : v);

/** Exponentielle Annäherung an `target`: bildratenunabhängig, ohne Überschwingen. */
export function approach(cur: number, target: number, dtMs: number, tauMs: number): number {
  return target + (cur - target) * Math.exp(-dtMs / tauMs);
}

/** Zeitgeber: liefert dt zwischen aufeinanderfolgenden Bildern einer Bewegung; nach `reset()` beginnt er mit einem Normalbild. */
export class Clock {
  private last = 0;
  /** dt in ms für das Bild zur Zeit `now`; das erste Bild einer Bewegung zählt als 16,7 ms. */
  tick(now: number): number {
    const dt = this.last ? clamp(now - this.last, 1, 50) : 16.7;
    this.last = now;
    return dt;
  }
  reset() {
    this.last = 0;
  }
}

/** Zustand pro Schlüssel, der mit der Zeit zwischen 0 und 1 blendet (Hover, Auswahl). */
export class FadeSet<K> {
  /** Fortschritt 0…1 je Schlüssel (linear in der Zeit; `shown` wendet die Kurve an) */
  readonly p = new Map<K, number>();
  constructor(private durMs: number) {}

  /** Alles sofort setzen (ohne Blenden), z. B. bei Blattwechsel oder reduzierter Bewegung. */
  jump(target: Iterable<K>) {
    this.p.clear();
    for (const k of target) this.p.set(k, 1);
  }

  /**
   * Einen Schritt: Schlüssel in `target` blenden ein, alle anderen aus. Liefert, ob noch etwas blendet.
   * Schlüssel mit Fortschritt 0 und nicht im Ziel fallen heraus.
   */
  step(target: ReadonlySet<K>, dtMs: number, instant = false): boolean {
    if (instant) {
      this.jump(target);
      return false;
    }
    const d = dtMs / this.durMs;
    let moving = false;
    for (const k of target) {
      const v = this.p.get(k) ?? 0;
      if (v < 1) {
        this.p.set(k, Math.min(1, v + d));
        moving = true;
      } else if (!this.p.has(k)) this.p.set(k, 1);
    }
    for (const [k, v] of this.p) {
      if (target.has(k)) continue;
      const n = v - d;
      if (n <= 0) this.p.delete(k);
      else {
        this.p.set(k, n);
        moving = true;
      }
    }
    return moving;
  }

  /** Deckkraft von `k` (mit weicher Kurve). */
  alpha(k: K): number {
    return EASE.smooth(this.p.get(k) ?? 0);
  }

  /** Voll sichtbare Schlüssel und die gerade blendenden mit ihrer Deckkraft. */
  split(): { full: Set<K>; part: [K, number][] } {
    const full = new Set<K>();
    const part: [K, number][] = [];
    for (const [k, v] of this.p) {
      if (v >= 1) full.add(k);
      else part.push([k, EASE.smooth(v)]);
    }
    return { full, part };
  }

  clear() {
    this.p.clear();
  }
  get size() {
    return this.p.size;
  }
}
