// Schaltzeichen der Bauteil-Knöpfe (nach IEC 60617 und DIN EN 12792), 32 × 32, Strich in Schriftfarbe.
// Eigene Zeichnungen statt Vorschau aus der Bibliothek: die Bibliothekssymbole tragen Kontaktspiegel und Anschlusstexte,
// die bei 32 px zu Strichen zerfallen.

const S = { fill: "none", stroke: "currentColor", strokeWidth: 1.5, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };

/** Schliesser: Zuleitung oben, Messer von unten schräg nach links oben. */
const NO = "M16 3v8M16 29v-7l-6-11";

const DRAW: Record<string, React.ReactNode> = {
  sicherung: (
    <>
      <path d="M16 3v26" />
      <rect x="12" y="9" width="8" height="14" />
    </>
  ),
  ls: (
    <>
      <path d={NO} />
      <path d="M14 9l4 4M18 9l-4 4" />
    </>
  ),
  fi: (
    <>
      <path d={NO} />
      <path d="M14 9l4 4M18 9l-4 4" />
      <ellipse cx="16" cy="25" rx="6" ry="2.2" />
    </>
  ),
  motorschutz: (
    <>
      <path d="M20 3v8M20 29v-7l-6-11" />
      <path d="M18 9l4 4M22 9l-4 4" />
      <path d="M16.5 17H11" strokeDasharray="1.5 1.8" />
      <rect x="3" y="13.5" width="8" height="7" />
      <path d="M5 18.5h2v-3h2" />
    </>
  ),
  schuetz: (
    <>
      <path d="M9 3v8M9 29v-7l-4-11M7.5 11a1.5 1.5 0 0 0 3 0" />
      <path d="M16 3v8M16 29v-7l-4-11M14.5 11a1.5 1.5 0 0 0 3 0" />
      <path d="M23 3v8M23 29v-7l-4-11M21.5 11a1.5 1.5 0 0 0 3 0" />
      <path d="M7 16.5h17" strokeDasharray="1.5 1.5" />
    </>
  ),
  relais: (
    <>
      <path d="M16 3v8M16 21v8" />
      <rect x="9" y="11" width="14" height="10" />
    </>
  ),
  motor: (
    <>
      <path d="M16 3v4" />
      <circle cx="16" cy="18" r="11" />
      <text x="16" y="22.5" textAnchor="middle" fontSize="12" fontWeight="600" fill="currentColor" stroke="none" fontFamily="var(--font-ui)">M</text>
    </>
  ),
  klemme: (
    <>
      <path d="M16 3v8.5M16 20.5V29" />
      <circle cx="16" cy="16" r="4.5" />
    </>
  ),
  kontakt: <path d={NO} />,
  schalter: (
    <>
      <path d={NO} />
      <path d="M12.5 16.5H7" strokeDasharray="1.5 1.8" />
      <path d="M6 13.5v6" />
    </>
  ),
  lampe: (
    <>
      <path d="M16 3v5M16 24v5" />
      <circle cx="16" cy="16" r="8" />
      <path d="M10.3 10.3l11.4 11.4M21.7 10.3L10.3 21.7" />
    </>
  ),
  netzgeraet: (
    <>
      <rect x="5" y="5" width="22" height="22" />
      <path d="M5 27L27 5" />
      <path d="M8 11.5c1.2-1.6 2.4-1.6 3.6 0s2.4 1.6 3.6 0" />
      <path d="M17.5 20h6M17.5 22.5h6" />
    </>
  ),

  // Prinzip (Lüftung, Heizung)
  ventilator: (
    <>
      <circle cx="16" cy="16" r="10" />
      <path d="M8.5 9.5L26 14M8.5 22.5L26 18" />
    </>
  ),
  pumpe: (
    <>
      <circle cx="16" cy="16" r="10" />
      <path d="M11 7.3L26 16L11 24.7" />
    </>
  ),
  klappe: (
    <>
      <path d="M4 9h24M4 23h24" />
      <path d="M10 22L22 10" />
      <circle cx="16" cy="16" r="1.6" fill="currentColor" />
    </>
  ),
  ventil: (
    <>
      <path d="M6 13v12l20-12v12z" />
      <path d="M16 19V8M12 8h8" />
    </>
  ),
  antrieb: (
    <>
      <rect x="8" y="8" width="16" height="16" />
      <text x="16" y="20.5" textAnchor="middle" fontSize="10" fontWeight="600" fill="currentColor" stroke="none" fontFamily="var(--font-ui)">M</text>
    </>
  ),
  fuehler: (
    <>
      <circle cx="10" cy="16" r="4.5" />
      <path d="M14.5 16H28" />
    </>
  ),
  erhitzer: (
    <>
      <rect x="6" y="6" width="20" height="20" />
      <path d="M6 26L26 6" />
      <path d="M10 18.5h5M12.5 16v5" />
    </>
  ),
  kuehler: (
    <>
      <rect x="6" y="6" width="20" height="20" />
      <path d="M6 26L26 6" />
      <path d="M17 13.5h5" />
    </>
  ),
  filter: (
    <>
      <rect x="6" y="6" width="20" height="20" />
      <path d="M16 6l-4 5 8 5-8 5 4 5" />
    </>
  ),
  befeuchter: (
    <>
      <rect x="6" y="6" width="20" height="20" />
      <path d="M11 11v0M16 11v0M21 11v0M13.5 16v0M18.5 16v0M11 21v0M16 21v0M21 21v0" strokeWidth="2.2" />
    </>
  ),
  tauscher: (
    <>
      <rect x="6" y="6" width="20" height="20" />
      <path d="M6 6l20 20M26 6L6 26" />
    </>
  ),
  kessel: (
    <>
      <rect x="8" y="4" width="16" height="24" />
      <path d="M13 24c-2-3 1-5 1-8 2 2 1 4 2 5 1-2 2-3 2-6 2 3 2 6 0 9" />
    </>
  ),
};

export function PartIcon({ id, size = 32 }: { id: string; size?: number }) {
  const d = DRAW[id];
  if (!d) return null;
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true" {...S}>
      {d}
    </svg>
  );
}
