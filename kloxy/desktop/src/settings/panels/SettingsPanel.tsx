// Settings window (Ctrl+,): generated from the registry. Search over everything, the scope (user, company, project), the tree
// of the areas, the simple mode (basic level only), the differences from the level above, and a deep link to one setting.
// What a setting is comes from its definition; plug-ins (`plugins.tsx`) draw what a plain control cannot.

import { MagnifyingGlass, X } from "@phosphor-icons/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { VoiceDialog } from "../../ai/VoiceDialog";
import { onSettings } from "../../commands/settings";
import { showFinding } from "../../commands/check";
import { afterChange, Btn, Win } from "../../project/projectUi";
import { closePanel } from "../../shell/panels/index";
import { useUi } from "../../state";
import { AreaTree } from "../AreaTree";
import { EffectDialog } from "../EffectDialog";
import { needsAnswer, touchesSheets } from "../effectLogic";
import { settingsIpc, type EffectPreview, type Existing, type SettingDef, type SettingScope, type StandardStatus } from "../ipc";
import { COVERED } from "../covered";
import { BLOCKS, EXTRAS } from "../plugins";
import { rowDomId, SettingRow } from "../SettingRow";
import { footerNotice } from "../standardLogic";
import { onTarget, takeTarget } from "../target";
import { writeUser } from "../userWrites";
import { areaEntries, deviationCount, firstArea, groupRows, openHit, resetValue, resolveTarget, rowsOf, SCOPES, scopeNote, searchHits, stepIndex, type Hit, type Target, type View, type Who } from "../windowLogic";

/** What the window remembers while the program runs: the scope and the mode. */
const memory: { scope: SettingScope; simple: boolean } = { scope: "user", simple: true };

const message = (e: unknown): string => (e instanceof Error ? e.message : String(e));
const scopeLabels = (scopes: SettingScope[]) => scopes.map((s) => SCOPES.find((x) => x.id === s)?.label ?? s).join(", ");

export function SettingsPanel() {
  const [defs, setDefs] = useState<SettingDef[] | null>(null);
  const [status, setStatus] = useState<StandardStatus | null>(null);
  const [err, setErr] = useState("");
  const [scope, setScope] = useState<SettingScope>(memory.scope);
  const [simple, setSimple] = useState(memory.simple);
  const [deviations, setDeviations] = useState(false);
  // `undefined`: nothing chosen yet, the first area that shows something
  const [chosen, setChosen] = useState<string | null | undefined>(undefined);
  const [query, setQuery] = useState("");
  const [cur, setCur] = useState(0);
  const [focusKey, setFocusKey] = useState<string | null>(null);
  const [voice, setVoice] = useState(false);
  // a change that touches sheets that exist waits here for the answer
  const [asked, setAsked] = useState<{ def: SettingDef; value: unknown; effect: EffectPreview } | null>(null);
  const [busy, setBusy] = useState(false);
  const search = useRef<HTMLInputElement>(null);
  const scrolled = useRef("");
  const project = useUi((u) => !!u.docName);
  const docPath = useUi((u) => u.docPath);

  const load = useCallback(async () => {
    try {
      setDefs(await settingsIpc.list(false, ""));
      // which version the project follows; a folder that cannot be read says so in the block
      setStatus(await settingsIpc.standardStatus().catch(() => null));
    } catch (e) {
      setErr(message(e));
    }
  }, []);
  useEffect(() => {
    void load();
    const again = () => void load();
    window.addEventListener("kloxy-project", again);
    const off = onSettings(again);
    return () => {
      window.removeEventListener("kloxy-project", again);
      off();
    };
  }, [load, docPath]);

  useEffect(() => {
    memory.scope = scope;
    memory.simple = simple;
  }, [scope, simple]);

  // what is listed: the settings a block covers show in that block
  const listed = useMemo(() => (defs ?? []).filter((d) => !COVERED[d.key]), [defs]);
  const who: Who = { manager: defs?.find((d) => d.key === "paths.standard_manager")?.value === true, project };
  const base: Omit<View, "area"> = { scope, simple, deviations };
  const entries = areaEntries(listed, { ...base, area: null }, EXTRAS);
  const area = chosen === undefined ? firstArea(entries) : chosen;
  const view: View = { ...base, area };
  const rows = rowsOf(listed, view);
  const hits = query.trim() ? searchHits(defs ?? [], EXTRAS, query) : null;
  const extras = area !== null && !deviations ? EXTRAS.filter((x) => x.area === area && x.scope === scope) : [];

  /** An area that shows nothing in the new view gives way to the first one that does. */
  const settle = (next: Partial<Omit<View, "area">>, keep: string | null) => {
    const entriesNext = areaEntries(listed, { ...base, ...next, area: null }, EXTRAS);
    setChosen(keep === null || entriesNext.find((e) => e.id === keep)?.count ? keep : firstArea(entriesNext));
    setFocusKey(null);
  };
  const changeScope = (next: SettingScope) => {
    setScope(next);
    settle({ scope: next }, area);
  };
  const changeSimple = (next: boolean) => {
    setSimple(next);
    settle({ simple: next }, area);
  };
  const changeDeviations = (next: boolean) => {
    setDeviations(next);
    if (next) {
      setChosen(null);
      setFocusKey(null);
    } else settle({ deviations: false }, firstArea(areaEntries(listed, { ...base, deviations: false, area: null }, EXTRAS)));
  };

  /** Goes to a setting: scope and area follow it, expert settings end the simple mode, the row is highlighted. */
  const goTo = useCallback((r: { scope: SettingScope; area: string | null; key: string | null; simple: boolean | null }) => {
    setScope(r.scope);
    setChosen(r.area);
    if (r.simple !== null) setSimple(r.simple);
    setDeviations(false);
    setQuery("");
    setFocusKey(r.key);
  }, []);
  const defsRef = useRef<SettingDef[] | null>(null);
  defsRef.current = defs;
  const scopeRef = useRef(scope);
  scopeRef.current = scope;
  const deepLink = useCallback(
    (t: Target) => {
      if (defsRef.current) goTo(resolveTarget(defsRef.current, t, scopeRef.current));
    },
    [goTo],
  );
  const loaded = defs !== null;
  useEffect(() => {
    const t = loaded ? takeTarget() : null;
    if (t) deepLink(t);
  }, [loaded, deepLink]);
  useEffect(
    () =>
      onTarget(() => {
        const t = takeTarget();
        if (t) deepLink(t);
      }),
    [deepLink],
  );

  const open = (hit: Hit) => {
    const r = openHit(hit, scope);
    goTo({ scope: r.scope, area: r.area, key: COVERED[r.key] ?? r.key, simple: r.simple });
  };

  // bring the highlighted row into view once per target
  useEffect(() => {
    const id = `${focusKey}|${area}|${scope}`;
    if (!focusKey || !defs || scrolled.current === id) return;
    scrolled.current = id;
    requestAnimationFrame(() => document.getElementById(rowDomId(focusKey))?.scrollIntoView({ block: "nearest" }));
  }, [focusKey, area, scope, defs]);

  const run = async (f: () => Promise<unknown>) => {
    setErr("");
    try {
      await f();
    } catch (e) {
      setErr(message(e));
    }
    await load();
  };
  /** `null` takes the value of the company or the project layer away. A change that touches sheets that exist is shown first. */
  const write = (d: SettingDef, value: unknown) =>
    run(async () => {
      if (scope === "user") return writeUser(d.key, value);
      if (touchesSheets(d, scope)) {
        const effect = await settingsIpc.effect(d.key, value);
        if (effect && needsAnswer(effect)) return setAsked({ def: d, value, effect });
      }
      const r = await settingsIpc.setValue(d.key, scope, value, `Einstellungen: ${d.label}`);
      if (!r.ok) throw new Error(r.message);
      await afterChange(r);
    });
  const answer = (existing: Existing) => {
    if (!asked) return;
    setBusy(true);
    void run(async () => {
      try {
        const r = await settingsIpc.apply(asked.def.key, asked.value, existing);
        if (!r.ok) throw new Error(r.message);
        setAsked(null);
        await afterChange(r);
      } finally {
        setBusy(false);
      }
    });
  };
  const jump = (to: { page: number; objs: number[] }) => {
    setAsked(null);
    closePanel();
    showFinding({ page: to.page, objs: to.objs, at: null });
  };
  const valueOf = (key: string) => defs?.find((x) => x.key === key)?.value;
  const lock = (d: SettingDef, on: boolean) =>
    run(async () => {
      const r = await settingsIpc.lock(d.key, on);
      if (!r.ok) throw new Error(r.message);
      await afterChange(r);
    });

  const searchKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape" && query) {
      e.stopPropagation();
      setQuery("");
    } else if (e.key === "Enter" && hits?.[cur]) {
      e.preventDefault();
      open(hits[cur]);
    } else if (hits) {
      const next = stepIndex(cur, e.key, hits.length);
      if (next !== null && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
        e.preventDefault();
        setCur(next);
      }
    }
  };
  const windowKey = (e: React.KeyboardEvent) => {
    const typing = e.target instanceof HTMLElement && ["INPUT", "TEXTAREA", "SELECT"].includes(e.target.tagName);
    if ((e.ctrlKey && e.key.toLowerCase() === "f") || (e.key === "/" && !typing)) {
      e.preventDefault();
      search.current?.focus();
      search.current?.select();
    }
  };

  const note = scopeNote(scope, who) || footerNotice(status);
  const footer = (
    <>
      <div className={`st-status${err ? " is-error" : ""}`} role={err ? "alert" : undefined} title={err || note}>
        {err || note}
      </div>
      <Btn onClick={closePanel}>Schliessen</Btn>
    </>
  );
  if (!defs) {
    return (
      <Win title="Einstellungen" width={980} height={600} footer={footer} onClose={closePanel} bare>
        <div className="st-empty">Lädt …</div>
      </Win>
    );
  }

  const groups = groupRows(rows, area === null);
  const empty = rows.length === 0 && extras.length === 0;
  const total = entries.reduce((n, e) => n + e.count, 0);
  const blockFor = (d: SettingDef) => BLOCKS[d.key];
  const isHit = (key: string) => focusKey === key || (focusKey !== null && COVERED[focusKey] === key);
  return (
    <Win title="Einstellungen" width={980} height={600} footer={footer} onClose={closePanel} bare>
      <div className="st-win" onKeyDown={windowKey}>
        <div className="st-head">
          <div className="st-search">
            <MagnifyingGlass size={14} aria-hidden />
            <input ref={search} value={query} placeholder="Suchen: Name, Stichwort oder Schlüssel" aria-label="Einstellungen suchen" autoFocus onChange={(e) => (setQuery(e.target.value), setCur(0))} onKeyDown={searchKey} />
            {query && (
              <button type="button" className="st-clear" aria-label="Suche leeren" onClick={() => (setQuery(""), search.current?.focus())}>
                <X size={12} />
              </button>
            )}
          </div>
          <div className="sg-seg" role="group" aria-label="Ebene">
            {SCOPES.map((s) => (
              <span key={s.id} role="button" tabIndex={0} className={`sg-toggle${s.id === scope ? " is-on" : ""}`} aria-pressed={s.id === scope} title={`Werte der Ebene ${s.label}`} onClick={() => changeScope(s.id)} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), changeScope(s.id))}>
                {s.label}
              </span>
            ))}
          </div>
          <div className="sg-seg" role="group" aria-label="Umfang">
            {[true, false].map((on) => (
              <span key={String(on)} role="button" tabIndex={0} className={`sg-toggle${on === simple ? " is-on" : ""}`} aria-pressed={on === simple} title={on ? "Nur die wichtigen Einstellungen, die Suche findet alle" : "Alle Einstellungen"} onClick={() => changeSimple(on)} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), changeSimple(on))}>
                {on ? "Einfach" : "Alle"}
              </span>
            ))}
          </div>
          <div className="sg-seg" role="group" aria-label="Abweichungen">
            <span role="button" tabIndex={0} className={`sg-toggle${deviations ? " is-on" : ""}`} aria-pressed={deviations} title="Nur, was von der Ebene darüber abweicht" onClick={() => changeDeviations(!deviations)} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), changeDeviations(!deviations))}>
              Abweichungen
              <span className="st-dev-count">{deviationCount(defs, scope) || ""}</span>
            </span>
          </div>
        </div>
        <div className="st-body">
          <AreaTree entries={entries} total={total} area={area} onPick={(a) => (setChosen(a), setFocusKey(null))} />
          <div className="st-main">
            {hits ? (
              <div className="st-hits" role="listbox" aria-label="Treffer">
                {hits.map((h, i) => (
                  <div key={h.id} role="option" aria-selected={i === cur} className={`st-hit${i === cur ? " is-cur" : ""}`} onMouseMove={() => i !== cur && setCur(i)} onClick={() => open(h)}>
                    <span className="st-hit-label">{h.label}</span>
                    <span className="st-hit-where">{h.where}</span>
                    <span className="st-hit-scopes">{scopeLabels(h.scopes)}{h.level === "experte" ? ", Experte" : ""}</span>
                  </div>
                ))}
                {hits.length === 0 && <div className="st-empty">Nichts gefunden</div>}
              </div>
            ) : (
              <div className="st-rows">
                {empty && <div className="st-empty">{deviations ? "Keine Abweichungen" : simple ? "Keine einfachen Einstellungen, unter „Alle“ gibt es mehr" : "Keine Einstellungen in dieser Ebene"}</div>}
                {groups.map((g) => (
                  <section key={g.key}>
                    {g.title && <div className="st-sec">{g.title}</div>}
                    {g.defs.map((d) =>
                      blockFor(d) ? (
                        <div key={d.key} id={rowDomId(d.key)} className={`st-block${isHit(d.key) ? " is-hit" : ""}`}>
                          {blockFor(d)()}
                        </div>
                      ) : (
                        <SettingRow key={d.key} def={d} scope={scope} who={who} hit={isHit(d.key)} other={valueOf} onChange={(v) => void write(d, v)} onReset={() => void write(d, resetValue(d, scope))} onLock={(on) => void lock(d, on)} />
                      ),
                    )}
                  </section>
                ))}
                {extras.map((x) => (
                  <div key={x.id} id={rowDomId(x.id)} className={`st-block${focusKey === x.id ? " is-hit" : ""}`}>
                    {x.render({ openVoice: () => setVoice(true), defs, status, reload: () => void load() })}
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
      {voice && <VoiceDialog onClose={() => setVoice(false)} />}
      {asked && <EffectDialog label={asked.def.label} effect={asked.effect} busy={busy} error={err} onChoose={answer} onCancel={() => setAsked(null)} onJump={jump} />}
    </Win>
  );
}
