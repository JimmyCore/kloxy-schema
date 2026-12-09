// Fenster „Symbole einlesen“: Quelle (Paket.kloxysym, Bibliotheksordner.ewl, Symbol.ews oder die Symbole im
// offenen Projekt), Ziel (neue Bibliothek im Firmenordner oder eine Firmenbibliothek, wahlweise eine Gruppe darin), dann
// die Vorschau mit Konflikten: je Symbol übernehmen (neue Nummer, wenn die Kennung besetzt ist), ersetzen oder
// überspringen. Die Fachlogik liegt im Kern (`kxcore::symbol_io`); Ausgeben läuft ohne Fenster über das Kontextmenü.

import { DownloadSimple } from "@phosphor-icons/react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useState } from "react";
import { sym, type SymExportScope, type SymImportAction, type SymImportPlan, type SymImportSource } from "../catalog/ipc";
import { symbolsIpc, type TreeLib } from "./ipc";
import { store } from "../state";
import { Seg } from "../settings/controls";
import { Row } from "../project/PageDialogs";
import { ICONS } from "../shell/icons";
import { closePanel, openPanel } from "../shell/panels/index";
import { Btn, Note, useAction, Win } from "../project/projectUi";

Object.assign(ICONS, { "sym.import": DownloadSimple });

const cell = { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" } as const;

/** Womit das Fenster öffnet: Quelle (null: erst wählen) und Zielbibliothek (leer: neue). */
let pending: { source: SymImportSource | null; library: string } = { source: null, library: "" };

/** Fenster „Symbole einlesen“ öffnen, optional mit Quelle und Zielbibliothek. */
export function openSymbolImport(source: SymImportSource | null = null, library = "") {
  pending = { source, library };
  openPanel("sym.import");
}

/** Datei oder Ordner für das Einlesen wählen; null: abgebrochen. */
export async function pickImportSource(folder: boolean): Promise<SymImportSource | null> {
  const p = folder
    ? await open({ directory: true, title: "Bibliotheksordner (.ewl) wählen" })
    : await open({ title: "Symbolpaket oder Symbol wählen", filters: [{ name: "Symbole", extensions: ["kloxysym", "ews"] }] });
  return typeof p === "string" && p ? { datei: { path: p } } : null;
}

const baseName = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
const label = (s: SymImportSource | null) => (!s ? "" : s === "projekt" ? "Symbole im offenen Projekt" : s.datei.path);

/** Ausgeben aus dem Kontextmenü des Explorers: Paket (Datei wählen) oder .ewl-Ordner (Ordner wählen). */
export async function exportSymbols(scope: SymExportScope, title: string, asFolder: boolean) {
  try {
    const name = title.replace(/[\\/:*?"<>|]/g, "").trim() || "Symbole";
    const to = asFolder ? await open({ directory: true, title: "Ordner für die Bibliothek wählen" }) : await save({ title: "Symbole als Paket ausgeben", defaultPath: `${name}.kloxysym`, filters: [{ name: "Symbolpaket", extensions: ["kloxysym"] }] });
    if (typeof to !== "string" || !to) return;
    const r = await sym.exportSymbols(scope, to);
    store.set({ message: r.message });
  } catch (e) {
    store.set({ message: String(e) });
  }
}

const ACTIONS: { value: SymImportAction; label: string }[] = [
  { value: "neu", label: "Übernehmen" },
  { value: "ersetzen", label: "Ersetzen" },
  { value: "ueberspringen", label: "Überspringen" },
];

export function SymbolImportPanel() {
  const [source, setSource] = useState<SymImportSource | null>(pending.source);
  const [mode, setMode] = useState<"neu" | "vorhanden">(pending.library ? "vorhanden" : "neu");
  const [name, setName] = useState("");
  const [library, setLibrary] = useState(pending.library);
  const [libs, setLibs] = useState<TreeLib[]>([]);
  const [group, setGroup] = useState("");
  const [groupName, setGroupName] = useState("");
  const [plan, setPlan] = useState<SymImportPlan | null>(null);
  const [choice, setChoice] = useState<Record<string, SymImportAction>>({});
  const { err, setErr, busy, run } = useAction();

  useEffect(() => {
    void symbolsIpc
      .tree()
      .then((t) => {
        const own = t.libs.filter((l) => l.company);
        setLibs(own);
        if (!pending.library && own.length && !library) setLibrary(own[0].path);
      })
      .catch(() => undefined);
  }, []);

  const target = useMemo(
    () => (mode === "neu" ? { library: name.trim(), group: "", group_name: "" } : { library, group: group.trim().toUpperCase(), group_name: groupName.trim() }),
    [mode, name, library, group, groupName],
  );

  // Vorschau bei jeder Änderung von Quelle oder Ziel (kurz verzögert, Tippen im Namen)
  useEffect(() => {
    if (!source || (mode === "vorhanden" && !library)) {
      setPlan(null);
      return;
    }
    let alive = true;
    const t = setTimeout(() => {
      setErr("");
      sym
        .importPreview(source, target)
        .then((p) => {
          if (!alive) return;
          setPlan(p);
          setChoice({});
          if (mode === "neu" && !name.trim()) setName(p.library_name);
        })
        .catch((e) => alive && (setPlan(null), setErr(String(e))));
    }, 200);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [source, target]);

  const actionOf = (id: string, d: SymImportAction) => choice[id] ?? d;
  const taken = plan ? plan.rows.filter((r) => actionOf(r.id, r.action) !== "ueberspringen").length : 0;

  const choose = async (folder: boolean) => {
    const s = await pickImportSource(folder).catch((e) => (setErr(String(e)), null));
    if (s) {
      setSource(s);
      if (mode === "neu") setName("");
    }
  };

  const apply = () =>
    run(async () => {
      if (!source || !plan) return;
      const choices = Object.entries(choice).map(([id, action]) => ({ id, action }));
      const r = await sym.importApply(source, target, choices);
      store.set({ message: r.message });
      closePanel();
    });

  const status = (r: SymImportPlan["rows"][number]) => (r.same ? "gleich vorhanden" : r.conflict ? "Kennung besetzt" : r.known ? "schon geladen" : "neu");
  const shown = (r: SymImportPlan["rows"][number]) => {
    const a = actionOf(r.id, r.action);
    if (a === "ueberspringen") return "";
    if (a === "ersetzen") return r.target_id || r.id;
    return r.target_id || "neue Nummer";
  };

  return (
    <Win
      title="Symbole einlesen"
      width={820}
      height={560}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || !plan || taken === 0} onClick={() => void apply()}>{taken === 1 ? "1 Symbol einlesen" : `${taken} Symbole einlesen`}</Btn>
        </>
      }
    >
      <Row label="Quelle">
        <div style={{ display: "flex", gap: 8, alignItems: "center", minWidth: 0 }}>
          <input className="sg-input sg-mono" readOnly value={label(source)} placeholder="Paket, Bibliotheksordner oder Symbol wählen" aria-label="Quelle" title={label(source)} style={{ flex: 1, minWidth: 0 }} />
          <Btn onClick={() => void choose(false)} title="Symbolpaket (.kloxysym) oder einzelnes Symbol (.ews)">Datei …</Btn>
          <Btn onClick={() => void choose(true)} title="Bibliotheksordner (.ewl), z. B. die Bibliothek eines Kunden">Ordner …</Btn>
          <Btn onClick={() => setSource("projekt")} title="Die Zeichnungen der Geräte im offenen Projekt (Kundenschema ohne Bibliothek)">Projekt</Btn>
        </div>
      </Row>
      <Row label="Ziel">
        <Seg
          label="Ziel"
          value={mode}
          options={[
            { value: "neu", label: "Neue Bibliothek" },
            { value: "vorhanden", label: "Firmenbibliothek" },
          ]}
          onChange={setMode}
        />
      </Row>
      {mode === "neu" ? (
        <Row label="Name">
          <input className="sg-input" value={name} aria-label="Name der neuen Bibliothek" placeholder="Name der Bibliothek" onChange={(e) => setName(e.target.value)} />
        </Row>
      ) : (
        <>
          <Row label="Bibliothek">
            <select className="sg-input" value={library} aria-label="Bibliothek" onChange={(e) => setLibrary(e.target.value)}>
              {libs.map((l) => (
                <option key={l.path} value={l.path}>
                  {l.label}
                </option>
              ))}
              {library && !libs.some((l) => l.path === library) && <option value={library}>{baseName(library)}</option>}
            </select>
          </Row>
          <Row label="Gruppe">
            <div style={{ display: "flex", gap: 8 }}>
              <input className="sg-input sg-mono" style={{ width: 80 }} value={group} maxLength={3} aria-label="Gruppe (Code)" placeholder="wie Quelle" onChange={(e) => setGroup(e.target.value.toUpperCase())} />
              <input className="sg-input" value={groupName} aria-label="Name der Gruppe" placeholder="Name der Gruppe" disabled={!group.trim()} onChange={(e) => setGroupName(e.target.value)} />
            </div>
          </Row>
        </>
      )}
      {plan && (
        <>
          <Note>
            {`${plan.rows.length} Symbole nach ${plan.library_name}${plan.new_library ? " (neu)" : ""}, Sektor ${plan.sector[0]}`}
            {plan.unreadable.length > 0 ? `, ${plan.unreadable.length} Dateien unlesbar` : ""}
          </Note>
          <div style={{ flex: 1, minHeight: 0, maxHeight: 280, overflow: "auto" }}>
            <table className="sg-table" style={{ tableLayout: "fixed" }}>
              <colgroup>
                <col style={{ width: 100 }} />
                <col />
                <col style={{ width: 130 }} />
                <col style={{ width: 110 }} />
                <col style={{ width: 150 }} />
              </colgroup>
              <thead>
                <tr>
                  <th style={{ paddingLeft: "var(--form-pad)" }}>Kennung</th>
                  <th>Name</th>
                  <th>Stand</th>
                  <th>Im Ziel</th>
                  <th style={{ paddingRight: "var(--form-pad)" }}>Handlung</th>
                </tr>
              </thead>
              <tbody>
                {plan.rows.map((r) => (
                  <tr key={r.id}>
                    <td className="mono" style={{ ...cell, paddingLeft: "var(--form-pad)" }}>{r.id}</td>
                    <td style={cell} title={r.name}>{r.name}</td>
                    <td style={cell}>{status(r)}</td>
                    <td className="mono" style={cell}>{shown(r)}</td>
                    <td style={{ paddingRight: "var(--form-pad)" }}>
                      <select className="sg-input" value={actionOf(r.id, r.action)} aria-label={`Handlung für ${r.id}`} onChange={(e) => setChoice({ ...choice, [r.id]: e.target.value as SymImportAction })}>
                        {ACTIONS.filter((a) => a.value !== "ersetzen" || r.conflict).map((a) => (
                          <option key={a.value} value={a.value}>
                            {a.label}
                          </option>
                        ))}
                      </select>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </Win>
  );
}

export const SYMBOL_IO_PANELS = { "sym.import": SymbolImportPanel };
