// Functional desktop replay. Only the disposable project and profile below may be edited.
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { cpSync, existsSync, mkdirSync, mkdtempDisposableSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const root = fileURLToPath(new URL("../", import.meta.url));
const exe = resolve(root, "../target/debug/kloxy.exe");
const fixture = resolve(root, "../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord");
const temp = mkdtempDisposableSync(join(tmpdir(), "kloxy-day-"));
const dir = temp.path;
const project = join(dir, "Daily.ewf");
cpSync(fixture + ".ewf", project, { recursive: true });
if (existsSync(fixture + ".kx.json")) cpSync(fixture + ".kx.json", join(dir, "Daily.kx.json"));
const env = { ...process.env, APPDATA: join(dir, "settings"), LOCALAPPDATA: join(dir, "local"), WEBVIEW2_USER_DATA_FOLDER: join(dir, "webview"), KLOXY_KEYRING: "off" };
for (const key of Object.keys(env)) if (/API_KEY|ACCESS_TOKEN|AUTH_TOKEN|WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS/i.test(key)) delete env[key];
mkdirSync(env.APPDATA);
mkdirSync(env.LOCALAPPDATA);
console.log("Private fixture", dir);

async function play(project, previous) {
  const invoke = window.__TAURI_INTERNALS__.invoke;
  const workspace = () => invoke("workspace");
  function check(condition, message) {
    if (!condition) throw Error(message);
  }
  const start = await workspace();
  check(start.path?.includes(project) && !start.error && start.pages.length, "Private fixture missing " + start.error);
  const cmd = async (id, arg) => {
    const result = await invoke(arg === undefined ? "exec" : "exec_arg", { id, arg });
    check(result.ok, id + " " + result.message);
    return result;
  };
  const session = await invoke("ai_new_task", { agent: 1 });
  async function tool(page, name, input) {
    const answer = await invoke("ai_tool_dev", { session, page, name, input: JSON.stringify(input) });
    if (["get_page", "trace_connection", "search_symbols"].includes(name)) {
      return JSON.parse(answer.slice(answer.indexOf(name === "search_symbols" ? "[" : "{")));
    }
    return answer;
  }
  const view = page => tool(page, "get_page", { page });
  if (previous) {
    const { electrical, principle, count } = previous;
    check(start.pages.length === count, "Saved sheet count changed");
    check((await view(principle)).devices.length > 0, "Missing typical after reopening");
    const saved = await view(electrical);
    check(saved.devices.length > 3 && saved.wires.length > 1, "Incomplete feeder after reopening");
    const coil = saved.devices.find(d => d.pins.some(p => p.text === "A1"));
    const terminal = saved.devices.find(d => d.tag.includes("X") && d.pins.some(p => p.text === "1"));
    check(coil && terminal, "Missing coil or terminal after reopening");
    for (const pin of ["A1", "A2"]) {
      const trace = await tool(electrical, "trace_connection", { tag: coil.tag, pin });
      const path = trace.items[0].connections[0];
      check([...path.via, ...path.ends].some(p => p.tag === terminal.tag && p.pin === pin[1]), JSON.stringify(path));
    }
    const card = (await invoke("plc_overview")).stations.find(s=>s.id===previous.station)?.slots.find(s=>s.slot===0)?.module;
    const channel = card?.channels.find(c=>c.name==="E1");
    check(channel?.drawn && !card.channels.find(c=>c.name==="E0")?.drawn, "Missing or incorrect channel after reopening");
    return { reopened: true, channel:channel.name, count, devices: saved.devices.length, wires: saved.wires.length };
  }
  const { view: editor, store } = await import("/src/state.ts");
  const { execKernel } = await import("/src/commands/registry.ts");
  const { drawingQueue } = await import("/src/sheet/inputQueue.ts");
  const sheetView = editor.sheet;
  const button = document.querySelector(".sg-ribbon button:not(:disabled)");
  check(sheetView && button, "Missing sheet or ribbon");
  const original = await view(104);
  for (const x of [68, 155]) {
    check((await execKernel("tool.line")).ok, "Cannot switch to line");
    check(store.get().tool === "line", "Line tool not active");
    const point = { page:104, x, y:80, tol:1 };
    const pending = ["down", "up", "move"].map(kind => sheetView.send({ ...point, kind, x: kind === "move" ? x + 10 : x }));
    button.focus();
    button.dispatchEvent(new KeyboardEvent("keydown", {key:"Escape", bubbles:true, cancelable:true}));
    await Promise.all(pending);
    await drawingQueue.run(async () => {});
    check(store.get().tool === "select", "Escape left the wire active");
    check(!sheetView.lineMarks.length && !sheetView.preview.length, "Stale preview after Escape");
  }
  check(JSON.stringify((await view(104)).wires) === JSON.stringify(original.wires), "Escape changed existing wires");
  const form = (await invoke("structure_info")).default_form;
  check(form, "No default form");
  async function sheet(kind, title) {
    const [, num] = await invoke("page_defaults");
    await invoke("page_new", { num, title, form });
    await cmd("sheet.props", "blatt=" + num + ";titel=" + title + ";anl=L01;ort=TZ01");
    await cmd("sheet.kind", "blatt=" + num + ";art=" + kind);
    const page = (await workspace()).pages.find(p => p.num === num);
    check(page?.kind === kind, "Sheet creation " + kind);
    return page;
  }
  const { num: principle, paper } = await sheet("prinzip", "Prinzip Ost");
  const [typical] = (await invoke("typical_list")).typicals;
  await cmd("pr.typical", "typ=" + typical.id + ";blatt=" + principle + ";anlage=L01;x=" + (paper[0]+paper[2]*0.3) + ";y=" + (paper[1]+paper[3]*0.3));
  check((await view(principle)).devices.length > 0, "Empty typical");
  const { num: electrical } = await sheet("elektro", "Auftrag");
  const emptyWires = (await view(electrical)).wires;
  check(emptyWires.length === 0, "Expected an unwired sheet");
  const pendingEdits = [];
  for (const x of [400, 900]) {
    pendingEdits.push(execKernel("tool.line").then(r => check(r.ok,"Cannot start next wire")));
    const point = { page: electrical, y: 400, tol: 1 };
    const events = [x,x + 200].flatMap(at => ["down","up"].map(kind => sheetView.send({ ...point, x:at, kind })));
    button.dispatchEvent(new KeyboardEvent("keydown", { key:"Escape", bubbles:true, cancelable:true }));
    pendingEdits.push(...events);
  }
  await Promise.all(pendingEdits);
  await drawingQueue.run(async () => {});
  check(store.get().tool === "select", "Wire did not finish");
  const drawn = (await view(electrical)).wires;
  check(drawn.length === 2, "Unexpected segments after Escape: " + JSON.stringify(drawn));
  for (const remaining of [1,0]) {
    await cmd("edit.undo");
    check((await view(electrical)).wires.length === remaining, "Wire undo crossed the gesture boundary");
  }
  const agent = (name, input) => tool(electrical, name, input);
  const [symbol] = await agent("search_symbols", { query: "Schütz" });
  await agent("place_symbol", { symbol_id: symbol.id, path: 2 });
  await agent("place_field_feeder", { device: "Magnetventil", x: 600 });
  const { devices } = await view(electrical);
  const coil = devices.find(d => d.pins.some(p => p.text === "A1"));
  const strip = devices.find(d => d.tag.includes("X") && d.pins.some(p => p.text === "1"));
  check(coil && strip, "Missing coil or strip " + JSON.stringify(devices.map(d=>[d.tag,d.kind])));
  await agent("connect", { links: [1,2].map(n => ({ from: coil.tag + ":A" + n, to: strip.tag + ":" + n })) });
  check(!(await invoke("exec", { id: "file.save" })).ok, "Save allowed during proposal");
  const revision = (await invoke("ai_snapshot")).proposal?.revision;
  check(revision, "Missing proposal revision");
  const rejected = await invoke("ai_decide", { revision: revision + "-stale", accept: true, force: false }).then(() => false, () => true);
  check(rejected && (await invoke("ai_snapshot")).proposal?.revision === revision, "Stale approval changed the pending proposal");
  await invoke("ai_decide", { revision, accept: true, force: false });
  await cmd("edit.undo");
  check((await view(electrical)).devices.length === 0, "Partial proposal undo");
  await cmd("edit.redo");
  // Acceptance renumbers devices by path. Resolve the same terminal by its stable handle.
  const current = (await view(electrical)).devices.find(d => d.handle === strip.handle);
  check(current?.tag, "Terminal lost after redo");
  await cmd("term.number", "leiste=" + current.tag.replace(/^-/, ""));
  const {num: plcPage} = await sheet("elektro", "SPS");
  await invoke("set_page", {num: plcPage});
  async function place(x,y) {
    for (const kind of ["move","down","up","escape"]) {
      await invoke("input",{ev:{kind,page:plcPage,x,y,tol:3,alt:kind!=="escape"}});
    }
  }
  await cmd("plc.station","aktion=neu;kopf=PCD2.M4560");
  await place(300,600);
  const station = (await invoke("plc_overview")).stations.find(s => s.head.typ === "PCD2.M4560");
  check(station,"Missing PLC");
  await cmd("plc.module","aktion=stecken;station=" + station.id + ";steckplatz=0;typ=PCD2.E110;blatt=990;formular=" + form);
  await cmd("plc.module","aktion=stecken;station=" + station.id + ";steckplatz=1;typ=PCD2.W340;blatt=991;formular=" + form);
  await invoke("set_page",{num:plcPage});
  await cmd("tool.place","SPB001");
  await place(800,400);
  const menu = await invoke("context_items",{page:plcPage,x:800,y:400,tol:10});
  const channels = menu.items.find(i=>i.label==="Kanal");
  check(channels, "Missing PLC channel menu: " + menu.title);
  const desired = channels.items.flatMap(i=>i.items).find(i=>i.enabled && i.arg?.includes("kanal=E1;"));
  check(desired,"No E1 channel entry");
  const { openContextMenu } = await import("/src/shell/ContextMenu.tsx");
  openContextMenu(menu,{x:80,y:120});
  const find = async label => {
    for (let i=0; i<60; i++) {
      const element = [...document.querySelectorAll('.sg-menu [role="menuitem"]')].find(row=>row.firstElementChild?.textContent === label);
      if (element) return element;
      await new Promise(r=>setTimeout(r,20));
    }
    throw Error("No visible menu row " + label);
  };
  (await find("Kanal")).click();
  (await find(desired.label)).click();
  await drawingQueue.run(async () => {});
  check((await invoke("plc_overview")).selected?.channel === "E1", "Box is not linked to E1");
  const beforeLists = (await workspace()).pages.length;
  for (const kind of ["klemmen", "kabel"]) await invoke("list_add_sheet", { kind });
  for (const kind of ["geraete", "bauteile"]) await invoke("list_write", { kind });
  const count = (await workspace()).pages.length;
  check(count >= beforeLists + 4, "Missing lists");
  await cmd("file.save");
  return { electrical, principle, count, station:station.id };
}

// Serve the real app with a temporary test module, without modifying its entry point.
async function launch(previous) {
  const nonce = randomUUID();
  const route = "/" + nonce;
  const { promise, resolve: done, reject: fail } = Promise.withResolvers();
  const server = await createServer({
    root, cacheDir: join(dir, "vite"), clearScreen: false, server: { host: "127.0.0.1", port: 15384, strictPort: true, hmr: false },
    plugins: [{
      name: "everyday",
      transformIndexHtml() { return [{ tag: "script", attrs: { type: "module", src: route + ".js" }, injectTo: "body" }]; },
      configureServer(dev) {
        dev.middlewares.use((req, res, next) => {
          if (req.url === route + ".js") {
            res.setHeader("Content-Type", "text/javascript");
            res.end(`
              const send = result => fetch("${route}", {method:"POST", body: JSON.stringify(result)});
              async function start() {
                for (let i=0; i<600 && !document.querySelector("#root canvas"); i++) await new Promise(r=>setTimeout(r,100));
                if (!document.querySelector("#root canvas")) throw Error("No desktop canvas");
                return (${play.toString()})(${JSON.stringify(project)},${JSON.stringify(previous)});
              }
              start().then(value=>send({value}), error=>send({error:String(error), stack:error?.stack}));
            `);
          } else if (req.url === route && req.method === "POST") {
            let data = "";
            req.on("data", part => { data += part; });
            req.on("end", () => {
              res.end("ok");
              try {
                const { error, stack, value } = JSON.parse(data);
                if (error) fail(Error(error + " " + (stack ?? "")));
                else if (value?.count > 0) done(value);
                else fail(Error('Missing replay result'));
              } catch (e) { fail(e); }
            });
          } else next();
        });
      }
    }],
  });
  await server.listen();
  const app = spawn(exe, [project, "--top", "--page", "104"], { env, windowsHide: true, stdio: "inherit" });
  app.once("error", fail);
  app.once("exit", code => fail(Error("Desktop exited " + code)));
  const timer = setTimeout(() => fail(Error("Desktop replay timed out")), 150000);
  try {
    const result = await promise;
    console.log(result);
    return result;
  } finally {
    clearTimeout(timer);
    if (app.pid && app.exitCode === null) {
      const stopped = new Promise(resolve => app.once("exit", resolve));
      app.kill();
      await stopped;
    }
    await server.close();
  }
}
try {
  await launch(await launch());
} finally {
  // Windows can keep the WebView profile locked briefly after the host exits.
  for (let attempt = 0; ; attempt++) {
    try {
      temp.remove();
      break;
    } catch (error) {
      if (attempt >= 10 || !["EPERM", "EBUSY", "ENOTEMPTY"].includes(error.code)) throw error;
      await new Promise(resolve => setTimeout(resolve, 500));
    }
  }
}
