#!/usr/bin/env python3
"""Symbol-Inventar (docs/symbol-inventar.md): prüft die MacSchema-Bibliotheken gegen die Wunschliste der ersten Typicals.
Aufruf: python -X utf8 tools/symbol-inventar.py ../vendor/macschema/referenz/MacSchema_Data > Tabellen.md
"""
import os, sys, re
base = sys.argv[1]  # MacSchema_Data
libs = []
for n in sorted(os.listdir(os.path.join(base, 'Bibliotheken'))):
    if n.endswith('.ewl'):
        libs.append((n[:-4], os.path.join(base, 'Bibliotheken', n)))
syms = []
for lib, root in libs:
    for dp, dn, fn in os.walk(root):
        for f in fn:
            if not f.endswith('.ews'):
                continue
            d = open(os.path.join(dp, f), 'rb').read().decode('latin-1')
            m = re.search(r'^symbol (\S+)', d, re.M)
            nm = re.search(r'^name (.*)$', d, re.M)
            if not m:
                continue
            name = nm.group(1).strip() if nm else ''
            try:
                name = name.encode('latin-1').decode('utf-8')
            except Exception:
                pass
            syms.append((lib, m.group(1), name, d.count('Obj sPnt'), d.count('Obj sAns'), '\nObj sKen' in d))

# what the first typicals need: (group, wanted, search words (any), note)
want = [
 ('Rohrnetz', 'Pumpe', ['pumpe'], 'Prinzip: Saug/Druck'),
 ('Rohrnetz', 'Doppelpumpe', ['doppelpumpe', 'zwillingspumpe'], ''),
 ('Rohrnetz', 'Absperrarmatur', ['absperr', 'kugelhahn', 'schieber'], ''),
 ('Rohrnetz', 'Rückschlagventil', ['rückschlag'], ''),
 ('Rohrnetz', 'Strangregulierventil', ['strangreg', 'regulierventil'], ''),
 ('Rohrnetz', 'Durchgangsventil mit Antrieb', ['durchgangsventil', '2-wege', 'zweiwege'], ''),
 ('Rohrnetz', 'Dreiwegventil mit Antrieb', ['dreiweg', '3-wege'], ''),
 ('Rohrnetz', 'Schmutzfänger', ['schmutzfänger', 'filter'], ''),
 ('Rohrnetz', 'Sicherheitsventil', ['sicherheitsventil'], ''),
 ('Rohrnetz', 'Ausdehnungsgefäss', ['ausdehnung'], ''),
 ('Rohrnetz', 'Wärmetauscher', ['wärmetauscher', 'wärmeübertrager'], ''),
 ('Rohrnetz', 'Speicher', ['speicher'], ''),
 ('Rohrnetz', 'Heizkessel', ['heizkessel', 'kessel'], ''),
 ('Rohrnetz', 'Wärmepumpe', ['wärmepumpe'], ''),
 ('Rohrnetz', 'Kältemaschine / Verdichter', ['kältemaschine', 'kompressor', 'verdichter'], ''),
 ('Rohrnetz', 'Manometer', ['manometer'], ''),
 ('Rohrnetz', 'Thermometer', ['thermometer'], ''),
 ('Rohrnetz', 'Wärmemengenzähler', ['wärmemengen', 'wärmezähler', 'zähler'], ''),
 ('Luft', 'Luftklappe', ['klappe'], ''),
 ('Luft', 'Brandschutzklappe', ['brandschutz'], ''),
 ('Luft', 'Ventilator', ['ventilator'], ''),
 ('Luft', 'Luftfilter', ['luftfilter'], ''),
 ('Luft', 'Lufterhitzer', ['lufterhitzer'], ''),
 ('Luft', 'Luftkühler', ['luftkühler'], ''),
 ('Luft', 'Wärmerückgewinnung (Platten, Rotor)', ['rückgewinnung', 'rotor', 'plattentausch', 'wrg'], ''),
 ('Luft', 'Befeuchter', ['befeuchter'], ''),
 ('Luft', 'Schalldämpfer', ['schalldämpfer'], ''),
 ('Fühler/Geber', 'Temperaturfühler', ['temperaturfühler', 'fühler'], 'Messstelle'),
 ('Fühler/Geber', 'Feuchtefühler', ['feuchtefühler'], ''),
 ('Fühler/Geber', 'Druckfühler / Druckschalter', ['pressostat', 'druckfühler', 'drucktransmitter', 'druckschalter'], ''),
 ('Fühler/Geber', 'Differenzdruck', ['diff. druck', 'differenzdruck'], ''),
 ('Fühler/Geber', 'Durchflussmessung', ['durchfluss'], ''),
 ('Fühler/Geber', 'CO2 / Luftqualität', ['co2', 'luftqualität', 'voc'], ''),
 ('Fühler/Geber', 'Frostschutzthermostat', ['frostschutz', 'frost'], ''),
 ('Antriebe', 'Stellantrieb', ['antrieb'], ''),
 ('SPS', 'SPS-Modul / Kanal', ['sps'], ''),
]
company = {  # our own (company library, principle group)
 'Pumpe': 'FHP001', 'Absperrarmatur': 'FHP002', 'Rückschlagventil': 'FHP003', 'Strangregulierventil': 'FHP004',
 'Durchgangsventil mit Antrieb': 'FHP005', 'Dreiwegventil mit Antrieb': 'FHP006', 'Ausdehnungsgefäss': 'FHP007', 'Luftklappe': 'FHP008',
 'Doppelpumpe': 'FHP009', 'Sicherheitsventil': 'FHP010', 'Wärmepumpe': 'FHP011', 'Brandschutzklappe': 'FHP012',
 'Wärmerückgewinnung (Platten, Rotor)': 'FHP013, FHP014', 'CO2 / Luftqualität': 'FHP015',
}
out = []
cur = None
for grp, w, words, note in want:
    hits = [s for s in syms if any(x in s[2].lower() for x in words)]
    # seen once per name
    seen, uniq = set(), []
    for s in hits:
        key = (s[0], s[2])
        if key in seen:
            continue
        seen.add(key)
        uniq.append(s)
    if grp != cur:
        out.append(f"\n### {grp}\n\n| Gebraucht | MacSchema-Bibliotheken | Firmenbibliothek | Befund |\n|---|---|---|---|")
        cur = grp
    def fmt(s):
        extra = []
        if s[3]:
            extra.append(f"{s[3]} sPnt")
        if s[4]:
            extra.append(f"{s[4]} sAns")
        if s[5]:
            extra.append("BMK")
        return f"{s[1]} {s[2]}" + (f" ({', '.join(extra)})" if extra else '')
    lst = ', '.join(fmt(s) for s in uniq[:3]) + (f" … (+{len(uniq)-3})" if len(uniq) > 3 else '')
    mine = company.get(w, '')
    if mine:
        befund = 'in der Firmenbibliothek' + (' (zusätzlich MacSchema)' if uniq else '')
    elif uniq:
        befund = 'vorhanden' + (', nur Grafik ohne Felder' if not any(s[5] for s in uniq) else '')
    else:
        befund = '**fehlt**'
    out.append(f"| {w} | {lst or '–'} | {mine or '–'} | {befund} |")
print('\n'.join(out))
print(f"\n<!-- {len(syms)} Symbole in {len(libs)} Bibliotheken -->")
