
kx.run_command({ id: "insert.net", target: "24 V DC (L+ / M)" });
const s = kx.place_symbol({ symbol_id: "ETS003", x: 300, y: 700 }) as { tag: string };
const k = kx.place_symbol({ symbol_id: "ETK001", x: 300, y: 500 }) as { tag: string };
kx.connect({ links: [
  { from: "L+", to: `${s.tag}:1` },
  { from: `${s.tag}:2`, to: `${k.tag}:A1` },
  { from: `${k.tag}:A2`, to: "M" },
] });
return { schalter: s.tag, relais: k.tag };
