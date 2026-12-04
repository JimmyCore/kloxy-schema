// Prüfstand: jede Blatt-Vorlage nacheinander auf das Blatt setzen, damit man pro Vorlage einen Screenshot machen kann.
//
// Gebrauch (Chrome DevTools Protocol, Zugang `window.__sg` gibt es nur bei Start mit --page):
//   Runtime.evaluate { expression: <Inhalt dieser Datei>, awaitPromise: true, returnByValue: true }
//   Der Ausdruck setzt Leitwarte, Blaupause, Phosphor, Papier, Graphit der Reihe nach, wartet je 1,2 s (Blatt zeichnet neu,
//   Zwischenspeicher wird verworfen) und schreibt den Namen mit console.log. Während der Wartezeit den Screenshot auslösen,
//   z. B. beim Log-Eintrag "[theme-shots] Phosphor".
//   Einzeln: window.__sgThemeShot("phosphor")  (setzt nur diese Vorlage und gibt den Namen zurück)
//   Optionen vorher setzen: window.__sgShotOpts = { major: true, glow: null, wait: 1200, only: ["phosphor", "papier"] }
(async () => {
  const sg = window.__sg;
  if (!sg || !sg.view || !sg.view.sheet) return "Kein window.__sg.view.sheet: die App mit --page starten.";
  const sheet = sg.view.sheet;
  const themes = sg.themes || [];
  const o = Object.assign({ major: true, glow: null, wait: 1200, only: null }, window.__sgShotOpts || {});
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const set = (t) => {
    sheet.setSheetTheme(t, { major: o.major, glow: o.glow });
    console.log("[theme-shots] " + t.name);
    return t.name;
  };
  window.__sgThemeShot = (id) => {
    const t = themes.find((x) => x.id === id);
    return t ? set(t) : "Unbekannte Vorlage: " + id + " (" + themes.map((x) => x.id).join(", ") + ")";
  };
  const done = [];
  for (const t of themes) {
    if (o.only && !o.only.includes(t.id)) continue;
    done.push(set(t));
    await sleep(o.wait);
  }
  return done.join(", ");
})()
