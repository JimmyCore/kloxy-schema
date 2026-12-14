// Settings window (Ctrl+,): a category list and the pane of the chosen category.

import { useEffect, useState } from "react";
import { effectiveTheme, useSheetPref } from "../../sheet";
import { useUi } from "../../state";
import { closePanel } from "../../shell/panels/index";
import { Btn, Note, Win } from "../../project/projectUi";
import { VoiceDialog } from "../../ai/VoiceDialog";
import { LibrariesPane } from "../../symbols/LibrariesPane";
import { useSettings } from "../controls";
import { settingsIpc, type Resolved } from "../ipc";
import { AiCategory } from "../categories/AiCategory";
import { DrawCategory } from "../categories/DrawCategory";
import { LookCategory } from "../categories/LookCategory";
import { NumberingCategory } from "../categories/NumberingCategory";
import { PathsCategory } from "../categories/PathsCategory";
import { KeysList } from "./KeysPanel";

type Cat = "numbering" | "look" | "draw" | "ki" | "libs" | "folders" | "keys";
const CATS: { id: Cat; label: string }[] = [
  { id: "look", label: "Darstellung" },
  { id: "draw", label: "Zeichnen" },
  { id: "numbering", label: "Nummerierung" },
  { id: "ki", label: "KI" },
  { id: "libs", label: "Bibliotheken" },
  { id: "folders", label: "Ordner" },
  { id: "keys", label: "Tastenkürzel" },
];

export function SettingsPanel() {
  const [s, change, err] = useSettings();
  const [cat, setCat] = useState<Cat>("look");
  const [res, setRes] = useState<Resolved | null>(null);
  const [voiceDlg, setVoiceDlg] = useState(false);
  const pref = useSheetPref();
  const autoDark = useUi((u) => u.paperDark);
  const theme = effectiveTheme(pref, autoDark);
  // fetch the folders that really apply after every change
  useEffect(() => {
    void settingsIpc.resolved().then(setRes).catch(() => undefined);
  }, [s?.paths]);
  if (!s) {
    return (
      <Win title="Einstellungen" width={640} onClose={closePanel} footer={<Btn onClick={closePanel}>Schliessen</Btn>}>
        <Note>Lädt …</Note>
      </Win>
    );
  }
  return (
    <Win title="Einstellungen" width={820} height={560} error={err} onClose={closePanel} footer={<Btn onClick={closePanel}>Schliessen</Btn>} bare>
      <div className="sg-split">
      <div className="sg-split-nav" role="tablist" aria-orientation="vertical" aria-label="Kategorien">
        {CATS.map((c) => (
          <div key={c.id} role="tab" tabIndex={0} aria-selected={c.id === cat} onClick={() => setCat(c.id)} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && setCat(c.id)}>{c.label}</div>
        ))}
      </div>
      <div className="sg-split-main sg-dlg-body">
        {cat === "look" && <LookCategory s={s} change={change} pref={pref} theme={theme} />}
        {cat === "draw" && <DrawCategory s={s} change={change} />}
        {cat === "numbering" && <NumberingCategory key={s.paths.company_dir} setting={s.choices["numbering.terminal_insert"]} />}
        {cat === "ki" && <AiCategory s={s} change={change} onVoice={() => setVoiceDlg(true)} />}
        {cat === "folders" && <PathsCategory s={s} change={change} res={res} />}
        {cat === "libs" && <LibrariesPane />}
        {cat === "keys" && <KeysList height={440} />}
      </div>
      </div>
      {voiceDlg && <VoiceDialog onClose={() => setVoiceDlg(false)} />}
    </Win>
  );
}
