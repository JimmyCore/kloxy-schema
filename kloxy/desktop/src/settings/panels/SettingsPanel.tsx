// Settings window (Ctrl+,): generated from the registry. A tree with a root per scope (Programm, Firmenstandard, Projekt)
// and its pages, a search over everything, and the page of the chosen node. Changes wait until "Übernehmen".
// What a setting is comes from its definition; plug-ins (`plugins.tsx`) draw what a plain control cannot.

import { GearSix, Info, LockSimple, MagnifyingGlass, X } from "@phosphor-icons/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { VoiceDialog } from "../../ai/VoiceDialog";
import { showFinding } from "../../commands/check";
import { onSettings } from "../../commands/settings";
import { afterChange, Btn, Win } from "../../project/projectUi";
import { closePanel } from "../../shell/panels/index";
import { store, useUi } from "../../state";
import { usersIpc, type User } from "../../users/ipc";
import { has, sameUsers, usersProblem } from "../../users/usersLogic";
import { COVERED } from "../covered";
import { ProfileWindow } from "../ProfileWindow";
import { EffectDialog } from "../EffectDialog";
import { needsAnswer, touchesSheets } from "../effectLogic";
import { settingsIpc, type EffectPreview, type Existing, type SettingDef, type SettingScope, type StandardStatus } from "../ipc";
import { BLOCKS, EXTRAS, type ExtraDef } from "../plugins";
import { rowDomId, SettingRow } from "../SettingRow";
import { useColorDraft } from "../SheetColorsEditor";
import { SettingsTree } from "../SettingsTree";
import { done, isStaged, pageStaged, pendingInOrder, resettable, shownStaged, stage, stageReset, stageResetAll, type Pending, type Staged } from "../staging";
import { footerNotice } from "../standardLogic";
import { onTarget, takeTarget } from "../target";
import { writeUser } from "../userWrites";
import { editable, firstPage, pageDefs, pageId, pageLayout, readOnlyNote, resolveTarget, rootLabel, searchHits, splitGroup, treeOf, type Group, type Page, type Target, type Who } from "../windowLogic";

/** What the window remembers while the program runs: the node of the tree and the folded roots. */
const memory: { cursor: string | null; closed: Set<SettingScope> } = { cursor: null, closed: new Set() };

const message = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/** The page a node of the tree shows: a root shows its first page. */
function pageOf(tree: ReturnType<typeof treeOf>, cursor: string | null): Page | null {
  if (cursor?.startsWith("root:")) return firstPage(tree, cursor.slice(5) as SettingScope);
  for (const r of tree) for (const p of r.pages) if (pageId(p) === cursor) return p;
  return firstPage(tree);
}

export function SettingsPanel() {
  const [profiles, setProfiles] = useState(false);
  const [defs, setDefs] = useState<SettingDef[] | null>(null);
  const [status, setStatus] = useState<StandardStatus | null>(null);
  const [err, setErr] = useState("");
  const [cursor, setCursor] = useState<string | null>(memory.cursor ?? "user/drawing");
  const [closed, setClosed] = useState<Set<SettingScope>>(memory.closed);
  const [query, setQuery] = useState("");
  const [focusKey, setFocusKey] = useState<string | null>(null);
  const [staged, setStaged] = useState<Staged>(new Map());
  const [voice, setVoice] = useState(false);
  const [discard, setDiscard] = useState(false);
  // a change that touches sheets that exist waits here for the answer
  const [asked, setAsked] = useState<{ p: Pending; effect: EffectPreview; answer: (e: Existing | null) => void } | null>(null);
  const [busy, setBusy] = useState(false);
  const search = useRef<HTMLInputElement>(null);
  const scrolled = useRef("");
  const project = useUi((u) => !!u.docName);
  const docPath = useUi((u) => u.docPath);
  const me = useUi((u) => u.user);
  // the users of the company: what is saved and what the table edits, staged like the settings
  const [userList, setUserList] = useState<User[] | null>(null);
  const [userDraft, setUserDraft] = useState<User[] | null>(null);

  const load = useCallback(async () => {
    try {
      setDefs(await settingsIpc.list(false, ""));
      // which version the project follows; a folder that cannot be read says so in the block
      setStatus(await settingsIpc.standardStatus().catch(() => null));
      setUserList(await usersIpc.list().catch(() => []));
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
    memory.cursor = cursor;
    memory.closed = closed;
  }, [cursor, closed]);

  // what is listed: the settings a block covers show in that block
  const listed = useMemo(() => (defs ?? []).filter((d) => !COVERED[d.key]), [defs]);
  const hits = useMemo(() => (query.trim() && defs ? new Set(searchHits(defs, EXTRAS, query).map((h) => COVERED[h.id] ?? h.id)) : null), [defs, query]);
  const tree = useMemo(() => treeOf(listed, EXTRAS, hits), [listed, hits]);
  const page = pageOf(tree, cursor);
  const who: Who = { manager: has(me, "standard"), project };
  const usersDirty = userDraft !== null && userList !== null && !sameUsers(userDraft, userList);
  const colors = useColorDraft();
  const pending = staged.size + Number(usersDirty) + Number(colors.dirty);

  /** Goes to a setting or a plug-in: its root opens and its page shows. */
  const goTo = useCallback((r: { scope: SettingScope; area: string | null; key: string | null }) => {
    setQuery("");
    setFocusKey(r.key);
    setClosed((c) => (c.has(r.scope) ? new Set([...c].filter((s) => s !== r.scope)) : c));
    setCursor(r.area ? pageId({ scope: r.scope, area: r.area }) : `root:${r.scope}`);
  }, []);
  const defsRef = useRef<SettingDef[] | null>(null);
  defsRef.current = defs;
  const scopeRef = useRef<SettingScope>(page?.scope ?? "user");
  scopeRef.current = page?.scope ?? "user";
  const deepLink = useCallback(
    (t: Target) => {
      if (!defsRef.current || (!t.area && !t.scope && !t.key)) return;
      const key = t.key && COVERED[t.key] ? COVERED[t.key] : t.key;
      goTo(resolveTarget(defsRef.current, EXTRAS, { ...t, key }, scopeRef.current));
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

  // bring the row of a deep link into view once
  useEffect(() => {
    const id = `${focusKey}|${cursor}`;
    if (!focusKey || !defs || scrolled.current === id) return;
    scrolled.current = id;
    requestAnimationFrame(() => document.getElementById(rowDomId(focusKey))?.scrollIntoView({ block: "nearest" }));
  }, [focusKey, cursor, defs]);

  const typed = (q: string) => {
    setQuery(q);
    setFocusKey(null);
    // the first page with a hit
    const found = q.trim() && defs ? new Set(searchHits(defs, EXTRAS, q).map((h) => COVERED[h.id] ?? h.id)) : null;
    const first = firstPage(treeOf(listed, EXTRAS, found));
    if (found && first) setCursor(pageId(first));
  };

  const change = (d: SettingDef, scope: SettingScope, value: unknown) => setStaged((s) => stage(s, d, scope, value));
  const lock = async (d: SettingDef, on: boolean) => {
    setErr("");
    try {
      const r = await settingsIpc.lock(d.key, on);
      if (!r.ok) throw new Error(r.message);
      await afterChange(r);
    } catch (e) {
      setErr(message(e));
    }
    await load();
  };

  /** Writes the staged changes in tree order; a change that touches sheets that exist asks first, cancelling stops there. */
  const apply = async (): Promise<boolean> => {
    if (!defs || busy) return false;
    if (pending === 0) return true;
    setErr("");
    setBusy(true);
    let left: Staged = staged;
    try {
      for (const p of pendingInOrder(defs, left)) {
        if (p.scope === "user") await writeUser(p.def.key, p.value);
        else {
          const effect = touchesSheets(p.def, p.scope) ? await settingsIpc.effect(p.def.key, p.value) : null;
          const existing = effect && needsAnswer(effect) ? await new Promise<Existing | null>((answer) => setAsked({ p, effect, answer })) : undefined;
          setAsked(null);
          if (existing === null) return false;
          const r = existing ? await settingsIpc.apply(p.def.key, p.value, existing) : await settingsIpc.setValue(p.def.key, p.scope, p.value, `Einstellungen: ${p.def.label}`);
          if (!r.ok) throw new Error(r.message);
          await afterChange(r);
        }
        left = done(left, p);
        setStaged(left);
      }
      if (usersDirty && userDraft) {
        const problem = usersProblem(userDraft);
        if (problem) throw new Error(problem);
        store.set({ user: await usersIpc.save(userDraft) });
        setUserList(userDraft);
        setUserDraft(null);
      }
      colors.save();
      return true;
    } catch (e) {
      setErr(message(e));
      return false;
    } finally {
      setAsked(null);
      setBusy(false);
      await load();
    }
  };
  /** Abbrechen, Esc and the close button: staged changes are thrown away, after one question. */
  const leave = () => {
    if (asked || busy) return;
    if (discard) return setDiscard(false);
    if (pending > 0) return setDiscard(true);
    closePanel();
  };
  const jump = (to: { page: number; objs: number[] }) => {
    asked?.answer(null);
    closePanel();
    showFinding({ page: to.page, objs: to.objs, at: null });
  };

  const searchKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape" && query) {
      e.stopPropagation();
      typed("");
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      document.querySelector<HTMLElement>('.st-tree [aria-selected="true"]')?.focus();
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

  const footer = (
    <>
      <div className={`st-status${err ? " is-error" : ""}`} role={err ? "alert" : undefined} title={err || footerNotice(status)}>
        {err || footerNotice(status)}
      </div>
      <Btn disabled={busy || !project || pending > 0} onClick={() => setProfiles(true)}>Projektprofile</Btn>
      <Btn onClick={leave} disabled={busy}>Schliessen</Btn>
      <Btn primary onClick={() => void apply()} disabled={busy || !pending}>Übernehmen</Btn>
    </>
  );
  const frame = (body: React.ReactNode) => (
    <Win title="Einstellungen" icon={<GearSix size={16} />} width={1040} height={612} room={150} footer={footer} onClose={leave} bare>
      {body}
    </Win>
  );
  if (profiles) return <ProfileWindow manager={who.manager} leave={() => { setProfiles(false); void load(); }} />;
  if (!defs) return frame(<div className="st-empty">Lädt …</div>);

  const scope = page?.scope ?? "user";
  const layout: Group<ExtraDef>[] = page ? pageLayout(listed, EXTRAS, page, hits) : [];
  const usersPage = page?.scope === "company" && page.area === "users";
  const mayUsers = has(me, "admin") && !me?.alone;
  const note = !page ? "" : usersPage ? (me?.alone ? "Ohne Firmenordner gibt es keine Benutzerliste" : mayUsers ? "" : "Nur lesbar: die Benutzer verwaltet, wer dafür eingetragen ist") : readOnlyNote(page.scope, who);
  const toReset = page ? resettable(pageDefs(listed, page), scope, staged, who) : [];
  const valueOf = (key: string) => {
    const d = defs.find((x) => x.key === key);
    return d ? shownStaged(d, "user", staged).value : undefined;
  };
  const isHit = (key: string) => focusKey === key;

  const renderItem = (it: Group<ExtraDef>["items"][number]) => {
    if (it.kind === "extra") {
      const x = it.extra;
      return (
        <div key={x.id} id={rowDomId(x.id)} className={`st-block${isHit(x.id) ? " is-hit" : ""}`}>
          {x.render({ colors: colors.editor, openVoice: () => setVoice(true), defs, status, reload: () => void load(), who: me, users: { saved: userList, draft: userDraft, may: mayUsers, set: setUserDraft } })}
        </div>
      );
    }
    const d = it.def;
    const block = BLOCKS[d.key];
    if (block)
      return (
        <div key={d.key} id={rowDomId(d.key)} className={`st-block${isHit(d.key) ? " is-hit" : ""}`}>
          {block()}
        </div>
      );
    return (
      <SettingRow
        key={d.key}
        def={d}
        scope={scope}
        who={who}
        s={shownStaged(d, scope, staged)}
        can={editable(d, scope, who)}
        staged={isStaged(staged, scope, d.key)}
        hit={isHit(d.key)}
        query={query}
        other={valueOf}
        onChange={(v) => change(d, scope, v)}
        onReset={() => setStaged((s) => stageReset(s, d, scope))}
        onLock={(on) => void lock(d, on)}
      />
    );
  };
  const groups = (gs: Group<ExtraDef>[]) =>
    gs.map((g) => {
      const direct = g.items.some((it) => it.kind === "def" && isHit(it.def.key));
      const { main, advanced } = splitGroup(g.items, !!hits || direct, !!g.key && gs.length > 1);
      if (!main.length) return (
        <details className="st-advanced st-extra-group" key={`${scope}:${page?.area}:${g.key}`}>
          <summary>{g.title} ({advanced.length})</summary>
          {advanced.map(renderItem)}
        </details>
      );
      return (
        <section key={`${scope}:${page?.area}:${g.key}`} className="st-group">
          {g.key && <div className="st-sec">{g.title}</div>}
          {main.map(renderItem)}
          {advanced.length > 0 && (
            <details className="st-advanced">
              <summary>Erweitert ({advanced.length})</summary>
              {advanced.map(renderItem)}
            </details>
          )}
        </section>
      );
    });

  return frame(
    <div className="st-win" onKeyDown={windowKey}>
      <div className="st-side">
        <div className="st-search">
          <MagnifyingGlass size={14} aria-hidden />
          <input ref={search} value={query} placeholder="Einstellungen suchen" aria-label="Einstellungen suchen" autoFocus onChange={(e) => typed(e.target.value)} onKeyDown={searchKey} />
          {query && (
            <button type="button" className="st-clear" aria-label="Suche leeren" onClick={() => (typed(""), search.current?.focus())}>
              <X size={12} />
            </button>
          )}
        </div>
        <SettingsTree
          tree={tree}
          cursor={cursor && (cursor.startsWith("root:") || (page && cursor === pageId(page))) ? cursor : page ? pageId(page) : ""}
          closed={closed}
          marked={(p) => pageStaged(staged, listed, p) || (colors.dirty && p.area === "sheet_colors") || (usersDirty && p.scope === "company" && p.area === "users")}
          onRoot={(s, keyboard) => {
            setFocusKey(null);
            const first = firstPage(tree, s);
            setCursor(keyboard || !first ? `root:${s}` : pageId(first));
          }}
          onPage={(p) => (setCursor(pageId(p)), setFocusKey(null))}
          onFold={(s, open) => setClosed((c) => (open ? new Set([...c].filter((x) => x !== s)) : new Set(c).add(s)))}
        />
      </div>
      <div className="st-page">
        <div className="st-title">
          <div className="st-crumb">
            {page && <span className="st-crumb-page" title={rootLabel(page.scope)}>{page.label}</span>}
          </div>
          {page?.area !== "sheet_colors" && <button type="button" className="st-link" disabled={toReset.length === 0} title={toReset.length ? "Alle Werte dieser Seite auf die Ebene darüber zurücksetzen" : undefined} onClick={() => page && setStaged((s) => stageResetAll(s, toReset, page.scope))}>
            Zurücksetzen
          </button>}
        </div>
        <div className="st-scroll">
          <div className="st-content">
            {note && (
              <div className="st-note" role="note">
                {note.startsWith("Nur lesbar") ? <LockSimple size={14} aria-hidden /> : <Info size={14} aria-hidden />}
                <span>{note}</span>
              </div>
            )}
            {!page && <div className="st-empty">{hits ? "Nichts gefunden" : ""}</div>}
            {page && groups(layout)}
          </div>
        </div>
      </div>
      {voice && <VoiceDialog onClose={() => setVoice(false)} />}
      {asked && <EffectDialog label={asked.p.def.label} effect={asked.effect} busy={false} error="" onChoose={(x) => asked.answer(x)} onCancel={() => asked.answer(null)} onJump={jump} />}
      {discard && (
        <div className="st-fx-scrim">
          <div className="st-ask" role="alertdialog" aria-label="Änderungen verwerfen?" onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), setDiscard(false))}>
            <div className="st-ask-head">Änderungen verwerfen?</div>
            <div className="st-ask-text">{pending === 1 ? "Eine Änderung ist noch nicht übernommen." : `${pending} Änderungen sind noch nicht übernommen.`}</div>
            <div className="st-fx-foot">
              <Btn onClick={() => setDiscard(false)}>Zurück</Btn>
              <button type="button" className="sg-btn sg-btn--primary" autoFocus onClick={closePanel}>
                Verwerfen
              </button>
            </div>
          </div>
        </div>
      )}
    </div>,
  );
}
