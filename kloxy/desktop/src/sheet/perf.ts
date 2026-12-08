// Entwickler-Anzeige der Blattansicht (Strg+Umschalt+F9 oder Befehl LEISTUNG): Bildzeit, Zeit Zeiger → Overlay, Aufträge an den Kern
// je Sekunde, Bild-Zwischenspeicher. Ausgeschaltet kostet sie nur das Anhängen einer Zahl an einen Ring (kein DOM, kein Timer).

/** Ring fester Grösse: wächst nie, auch nach Stunden nicht. */
export class Ring {
  private a: number[] = [];
  private i = 0;
  constructor(private n = 600) {}
  push(v: number) {
    if (this.a.length < this.n) this.a.push(v);
    else {
      this.a[this.i] = v;
      this.i = (this.i + 1) % this.n;
    }
  }
  clear() {
    this.a = [];
    this.i = 0;
  }
  get length() {
    return this.a.length;
  }
  /** Quantil 0…1 (nächster Rang) */
  q(p: number): number {
    if (!this.a.length) return 0;
    const s = [...this.a].sort((x, y) => x - y);
    return s[Math.min(s.length - 1, Math.floor(p * (s.length - 1)))];
  }
}

export class PerfMeter {
  /** Arbeitszeit eines Bildes (Grundebene + Overlay) in ms */
  frame = new Ring();
  /** Abstand zweier Bilder in ms (nur während Bewegung) */
  interval = new Ring();
  /** Zeit vom Zeigerereignis bis das Overlay mit der Antwort des Kerns gezeichnet ist */
  pointer = new Ring();
  /** Aufträge an den Kern (Eingaben) mit Zeitstempel der letzten Sekunden */
  private ipc: number[] = [];
  /** Zwischenspeicher: scharfes Bild genutzt / gestrecktes Bild genutzt / neu gerastert / leer */
  hit = 0;
  scaled = 0;
  rendered = 0;
  blank = 0;
  on = false;
  private el: HTMLElement | null = null;
  private timer = 0;

  countIpc(now: number) {
    this.ipc.push(now);
    if (this.ipc.length > 4000) this.ipc.splice(0, this.ipc.length - 2000);
  }

  ipcPerSec(now: number): number {
    while (this.ipc.length && now - this.ipc[0] > 1000) this.ipc.shift();
    return this.ipc.length;
  }

  toggle(host: HTMLElement, extra: () => string) {
    this.on = !this.on;
    if (!this.on) {
      window.clearInterval(this.timer);
      this.el?.remove();
      this.el = null;
      return;
    }
    const el = document.createElement("div");
    // unten links über dem Blatt; feste Breite, Ziffern tabellarisch, springt nicht
    el.style.cssText =
      "position:absolute;left:8px;bottom:8px;z-index:30;pointer-events:none;padding:6px 8px;border-radius:2px;white-space:pre;" +
      "font:11px/14px var(--font-mono);font-variant-numeric:tabular-nums;color:var(--ink);background:var(--surface-raised);" +
      "border:1px solid var(--line);box-shadow:var(--shadow-pop);min-width:290px;";
    host.appendChild(el);
    this.el = el;
    const f = (v: number) => v.toFixed(1).padStart(5);
    const paint = () => {
      const now = performance.now();
      const total = this.hit + this.scaled + this.rendered + this.blank || 1;
      el.textContent =
        `Bildzeit          p50 ${f(this.frame.q(0.5))}  p95 ${f(this.frame.q(0.95))} ms\n` +
        `Bildabstand       p50 ${f(this.interval.q(0.5))}  p95 ${f(this.interval.q(0.95))} ms\n` +
        `Zeiger → Overlay  p50 ${f(this.pointer.q(0.5))}  p95 ${f(this.pointer.q(0.95))} ms\n` +
        `Kern-Aufträge     ${String(this.ipcPerSec(now)).padStart(4)} /s\n` +
        `Bilder  scharf ${Math.round((100 * this.hit) / total)} %  gestreckt ${Math.round((100 * this.scaled) / total)} %  neu ${this.rendered}\n` +
        extra();
    };
    paint();
    this.timer = window.setInterval(paint, 500);
  }

  reset() {
    this.frame.clear();
    this.interval.clear();
    this.pointer.clear();
    this.ipc = [];
    this.hit = this.scaled = this.rendered = this.blank = 0;
  }
}
