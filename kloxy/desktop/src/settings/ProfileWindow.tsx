import { useEffect, useState } from "react";
import { desktopClient } from "../desktopClient";
import type { CommandOut } from "../ipc";
import { afterChange, Btn, Win, useAction } from "../project/projectUi";

const invoke = desktopClient<{
  "settings :: profiles :: Preview": Preview;
  "settings :: profiles :: Profile": Profile;
  "kxcore :: CommandOut": CommandOut;
}>();

type Profile = {
  id: string; title: string; version: string; client: boolean; source: string;
  values: Record<string, unknown>; refs: string[];
};
type Preview = {
  profile: Profile; conflict: boolean; company_active: boolean; active: boolean; blocked: boolean; findings: string[]; affected: string[];
  targets: { page: number; object: string; from: string; to: string }[];
  changes: { key: string; label: string; from: unknown; to: unknown; origin: string; locked: boolean }[];
};
const show = (v: unknown) => typeof v === "string" ? v : JSON.stringify(v, null, 2);
export function ProfileWindow({ leave, manager }: { leave: () => void; manager: boolean }) {
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [preview, setPreview] = useState<Preview>();
  const [query, search] = useState("");
  const [note, setNote] = useState("");
  const { busy, err, run } = useAction();
  const select = async (id: string) => {
    setPreview(undefined);
    setPreview(await invoke("profile_preview", { id }));
  };
  useEffect(() => { void run(async () => {
    const list = await invoke("setting_profiles");
    setProfiles(list);
    if (list.length) await select(list.find(p => p.client)?.id ?? list[0].id);
  }); }, []);
  const apply = () => run(async () => {
    if (!preview) return;
    if (preview.conflict && !window.confirm("Kundenprofil für dieses Projekt trotz abweichender Firmensperre anwenden? Die Firmeneinstellung bleibt unverändert.")) return;
    const r = await invoke("profile_apply", { preview, clear: preview.active, confirmLock: preview.conflict });
    if (!r.ok) throw Error(r.message);
    await afterChange(r);
    setNote(r.message);
    await select(preview.profile.id);
  });
  const company = () => run(async () => {
    if (!preview || !window.confirm("Firmenstandard für " + preview.profile.title + " ändern? Projekte mit festgelegtem Versionsstand folgen erst nach einer Aktualisierung.")) return;
    const result = await invoke("company_profile_set", { preview });
    if (!result.ok) throw Error(result.message);
    await afterChange(result);
    setNote(result.message);
    await select(preview.profile.id);
  });
  const canApply = preview && !preview.blocked && !(preview.active && "standard.tag_profile" in preview.profile.values);
  return <Win title="Einstellungen · Projektprofile" width={1040} height={680} room={140} hint={note} error={err}
    onClose={() => { if (!busy) leave(); }} bare footer={<>
      <Btn disabled={busy} onClick={leave}>Zurück</Btn>
      <Btn disabled={busy || !preview} onClick={() => { if (preview) void run(() => select(preview.profile.id)); }}>Erneut prüfen</Btn>
      <span style={{ flex: 1 }} />
      {manager && preview && !preview.profile.client && <Btn disabled={busy} onClick={() => void company()}>{preview.company_active ? "Firmenprofil entfernen" : "Als Firmenprofil setzen"}</Btn>}
      <Btn primary disabled={!canApply || busy} onClick={() => void apply()}>{preview?.active ? "Profil entfernen" : "Vorschlag übernehmen"}</Btn>
    </>}>
    <div style={{ display: "grid", gridTemplateColumns: "260px minmax(0,1fr)", minHeight: 0 }}>
      <aside style={{ overflow: "auto", padding: 14 }}>
        <label>Profil oder Regel suchen<input type="search" className="sg-input" value={query} onChange={e => search(e.target.value)} placeholder="z. B. Klemmen" /></label>
        {[true, false].map(client => <section key={String(client)}>
          <h3>{client ? "Kundenprofile" : "Standardprofile"}</h3>
          {profiles.filter(p => p.client === client && [p.title, p.source, ...p.refs, ...Object.keys(p.values)].join(" ").toLowerCase().includes(query.trim().toLowerCase())).map(p => <div key={p.id} style={{ marginBottom: 6 }}>
            <Btn disabled={busy} primary={preview?.profile.id === p.id} onClick={() => void run(() => select(p.id))}>{p.title}</Btn>
          </div>)}
        </section>)}
      </aside>
      <article style={{ overflow: "auto", padding: 18 }}>
        {preview && <>
          <h2>{preview.profile.title} · {preview.profile.version} {preview.active && "· aktiv"}</h2>
          <p style={{ overflowWrap: "anywhere", userSelect: "text" }}>Quelle · {preview.profile.source}</p>
          <p>Referenzen · {preview.profile.refs.join(", ")}</p>
          <p>Projektvorschlag für die aufgeführten Regeln. Bestehende Projektwerte und Firmensperren bleiben erhalten. Die Prüfung deckt nur diese Regeln ab.</p>
          {preview.changes.map(c => <section key={c.key}>
            <h3>{c.label} · {c.origin}</h3>
            <div style={{ display: "grid", gap: 12, gridTemplateColumns: "repeat(2,minmax(0,1fr))" }}>
              <div>Bisher<pre style={{ whiteSpace: "pre-wrap" }}>{show(c.from)}</pre></div>
              <div>{preview.active && canApply ? "Nach Entfernen" : "Mit Profil"}<pre style={{ whiteSpace: "pre-wrap" }}>{show(c.to)}</pre></div>
            </div>
            {c.origin !== preview.profile.title && <details><summary>Wert der Vorlage</summary><pre>{show(preview.profile.values[c.key])}</pre></details>}
          </section>)}
          {preview.changes.some(c => c.key === "numbering.terminal_insert") && <p>Gilt für neu eingefügte Klemmen. Bestehende Nummern bleiben erhalten.</p>}
          {preview.changes.some(c => c.key === "norm.document_order") && <p>Prüft die Reihenfolge. Die Blattnummern bleiben erhalten.</p>}
          {preview.targets.length > 0 && <details open><summary>Zeichnungsänderungen · {preview.targets.length}</summary>
            {preview.targets.map((t,i) => <div key={i}>Blatt {t.page} · {t.object} · {t.from} → {t.to}</div>)}
          </details>}
          <details open><summary>Abweichungen · {preview.findings.length}</summary>
            {preview.findings.map((f, i) => <p key={i}>{f}</p>)}
          </details>
          <details><summary>Betroffene Objekte · {preview.affected.length}</summary>
            {preview.affected.map((f, i) => <div key={i}>{f}</div>)}
          </details>
        </>}
      </article>
    </div>
  </Win>;
}
