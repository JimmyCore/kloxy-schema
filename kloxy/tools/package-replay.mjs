// Host-side offline replay. The installed CLI gets no developer search path.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { createHash } from "node:crypto";
import { lstatSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { verify } from "./package.mjs";

const [directory, id, output] = process.argv.slice(2);
assert(directory && id && output && process.argv.length === 5, "Expected package, digest and fresh output directory");
const pkg = resolve(directory);
const root = resolve(output);
const manifest = await verify(pkg, id);
mkdirSync(root);
const started = performance.now();
const attempt = {mode:"offlineReplay",build:id,path:"coding",tools:manifest.version,profile:hashProfile(),
  task:"public-h01",attempt:1,model:null,usage:null,reviewed:false,failures:[],corrections:0};
function hashProfile() {return manifest.files["standard.json"].sha256;}
const report = {attempt,
  format: 1, kind: "scriptedReplay", package: id, version: manifest.version,
  release: "open", status: "failed", steps: [],
  omitted: ["humanReview", "liveAgent", "studio", "installation"],
};
const read = file => readFileSync(join(pkg,file),"utf8");
const hash = data => createHash("sha256").update(data).digest("hex");
const job = "Heizung Zürich";
const script = join(root,job,"main.ts");
function tree(path) {
  const stat = lstatSync(path);
  assert(!stat.isSymbolicLink());
  if (stat.isFile()) return hash(readFileSync(path));
  assert(stat.isDirectory());
  return readdirSync(path).sort().map(name => [name,tree(join(path,name))]);
}
const snapshot = () => ["Project.kxp","Project.kxs"].map(file => tree(join(root,job,file)));

const environment = Object.fromEntries(Object.entries(process.env).filter(([key]) =>
      /^(systemroot|windir|temp|tmp|userprofile|appdata|localappdata|programdata)$/i.test(key)).concat([["PATH",""],["KLOXY_KEYRING","off"]]));

async function stopReview(args, discard) {
  const child = spawn(join(pkg,"kloxy-cli.exe"), [...args,"--review","--json"], {
    cwd:root, env:environment, windowsHide:true, timeout:90000,
  });
  const done = once(child,"close");
  const lines = createInterface({ input:child.stdout });
  try {
    const next = await lines[Symbol.asyncIterator]().next();
    assert(!next.done);
    const response = JSON.parse(next.value);
    assert.equal(response.status,"awaitingApproval");
    if (discard) child.stdin.end('{"action":"discard"}\n');
    else child.kill();
    const [code,signal] = await done;
    if (discard) assert.equal(code,6);
    else assert(signal || code!==0);
    report.steps.push({command:discard?"discard":"interrupt",exit:code,signal});
  } finally {
    lines.close();
    if (child.exitCode===null && !child.killed) child.kill();
  }
}

function run(args, expected = 0, input, capture) {
  const start = performance.now();
  const result = spawnSync(join(pkg,"kloxy-cli.exe"), [...args,"--json"], {
    cwd: root, windowsHide: true, encoding: "utf8", maxBuffer: 16*1024*1024,
    timeout: 90000, input: JSON.stringify(input),
    env: environment,
  });
  const step = {command:args[0], exit:result.status, expected, ms:Math.round(performance.now()-start)};
  report.steps.push(step);
  if (result.error) throw result.error;
  const response = JSON.parse(result.stdout);
  step.outcome = response.code ?? response.status;
  step.digest = hash(result.stdout);
  if (result.status) attempt.failures.push({operation:step.command,code:response.code,exit:result.status});
  assert.equal(result.status, expected, JSON.stringify(step));
  if (capture) capture(result.stdout);
  return response;
}

try {
  assert.equal(run(["types"]).declarations,read("engineering.d.ts"));
  assert.equal(run(["native","types"]).declarations,read("native.d.ts"));
  assert.equal(run(["isolation"]).studioTools,true);
  const {jobs} = run(["capabilities"]);
  assert.deepEqual(jobs,run(["help"]).jobs);
  for (const operation of jobs) {
    const spec = run(["describe",operation]);
    assert.deepEqual(spec,run(["help",operation]));
    const check = ["check-input",operation];
    assert.equal(run(check,0,{version:1,input:spec.example}).executed,false);
    assert.equal(run(check,2,{version:2,input:spec.example}).code,"incompatibleVersion");
  }
  const blank = run(["init",job,"--profile","Kloxy-CH"],0,{
    version:1,profile:JSON.parse(read("standard.json")),brief:JSON.parse(read("heating.json")),
  });
  assert.deepEqual(blank.items,[]);
  const initial = snapshot();
  const restore = run(["restore","--job",job,"--revision",blank.revision,"--copy","Basis"]);
  const source = read("heating.ts");
  const entry = ["--job",job,"--entry","main.ts"];
  const draft = ["run",...entry,"--draft"];
  writeFileSync(script,source.replace("group.pump(","group.missingPump("),{flag:"wx"});
  attempt.script = hash(readFileSync(script));
  assert.equal(run(draft,2).code,"typeError");
  assert.deepEqual(snapshot(),initial);
  attempt.initial = report.steps.at(-1).digest;
  writeFileSync(script,source);
  attempt.corrections++;
  attempt.correctedScript=hash(source);
  assert.equal(run(["check",...entry]).checked,true);
  const preview = run(["run",...entry,"--preview"]);
  assert.deepEqual(snapshot(),initial);
  attempt.displayed=report.steps.at(-1).digest;
  const saved = run(draft);
  assert.deepEqual(saved.affected,preview.affected);
  assert.equal(saved.pump.pump,"H01.PU001");
  const committed = snapshot();
  const repeated = run(draft);
  assert.deepEqual(repeated.affected,[]);
  assert.equal(repeated.revision,saved.revision);
  assert.deepEqual(snapshot(),committed);
  const pinned = ["--job",job,"--revision",saved.revision];
  assert.equal(run(["resume",...pinned]).executed,false);
  for (const op of ["trace","explain"]) {
    const result=run(["query",...entry.slice(0,2),"--scope","project","--revision",saved.revision],0,{op,key:"H01.PU001"});
    assert.equal(result.items[0].id,"H01.PU001");
  }
  run(["test",...pinned],0,{version:1,assertions:[{pointer:"/revision",equals:saved.revision}]});
  assert.equal(run(["validate","--job",job],5).checks.engineeringRelease,false);
  const changes = run(["diff",...pinned,"--against","Basis","--base",restore.revision]);
  assert(changes.objects.some(item => item.id==="H01.PU001" && item.change==="added"));
  const file = join(job,"Project.kxp");
  const original = run(["open",file]);
  const copy = ["copy",file,"--job","Umbau","--rename",String(original.drawings[0].id),"Heizung Süd"];
  const receipt = run(copy);
  const expected = structuredClone(original);
  expected.drawings[0].label = "Heizung Süd";
  assert.deepEqual(run(["open",receipt.project]),expected);
  assert.equal(run(copy,4).code,"targetExists");
  assert.deepEqual(run(["open",file]),original);
  assert.deepEqual(snapshot(),committed);
  const brief = JSON.parse(read("heating.json"));
  const profile = JSON.parse(read("standard.json"));
  Object.assign(brief.rows[2],{key:"actuation",value:"2-10V"});
  Object.assign(brief.rows[4],{key:"communication",value:"wired"});
  brief.rows.push({id:"H01.PU001",key:"power",value:450,unit:"W",input:"data_sheet",
    document:"Synthetic",version:"1",location:"1",author:"Fixture"});
  const create = (name,content) => writeFileSync(join(root,name),content,{flag:"wx"});
  create("input.json",JSON.stringify({version:1,profile,brief}));
  create("drawing.json",JSON.stringify({version:1,entry:"main.ts",files:["main.ts"],profile:"Kloxy-CH",inputs:"input.json"}));
  create("main.ts",`export function main(kx: HeatingApi) {
    const source=kx.inputs.require("heating",{version:"1"});
    const group=kx.plant.ensure({key:"heating/main",label:"H01",type:"mixedHeating",source});
    group.assembly({key:"circulation",connection:"wired",power:{state:"known",unit:"W",value:450},source});
    return kx.drawMixed({title:"Nord",feedback:"independentContact",input:"E0"});
  }`);
  const draw = ["run","--manifest","drawing.json"];
  for (const discard of [false,true]) {
    await stopReview(draw,discard);
    assert(!readdirSync(root).includes("drawing.draft"));
    assert.equal(run(["resume",...pinned]).executed,false);
    assert.deepEqual(snapshot(),committed);
  }
  const proposed = run([...draw,"--preview"]);
  assert.equal(proposed.drawing.ready,true);
  assert.equal(run([...draw,"--draft"],4).code,"previewRequired");
  const published = run([...draw,"--draft","--expect",proposed.previewId]);
  assert.deepEqual(published.drawing,proposed.drawing);
  assert.equal(published.drawing.verified,false);
  assert.equal(published.drawing.input.point,"H01.PU001.R01");
  assert.equal(published.drawing.sheets.principle,101);
  const rendered=run(["render","--job","drawing.draft","--revision",published.revision,"--page","101"]);
  assert.equal(hash(rendered.asset.svg),rendered.asset.sha256);
  const review=["review","--job","drawing.draft","--revision",published.revision,"--page","101","--expect"];
  assert.equal(run([...review,"stale"],4).code,"staleImage");
  const bundle=run([...review,rendered.asset.sha256],0,undefined,raw=>create("review.json",raw));
  assert.equal(bundle.revision,published.revision);
  assert.equal(bundle.current.page,101);
  assert.deepEqual(bundle.current.asset,rendered.asset);
  assert.equal(bundle.issued,false);
  assert.equal(bundle.engineeringRelease,false);
  assert.equal(bundle.before,undefined);
  assert(Object.keys(bundle.current.regions).length>0);
  assert(Array.isArray(bundle.current.print.findings));
  assert.equal(bundle.current.print.pdfSha256.length,64);
  report.review={revision:bundle.revision,image:rendered.asset.sha256,digest:report.steps.at(-1).digest,
    file:hash(readFileSync(join(root,"review.json")))};
  assert.equal(report.review.file,report.review.digest);
  const delivery = run(["copy",join("drawing.draft","Project.kxp"),"--job","Delivery"]);
  assert.equal(run(["open",delivery.project]).drawings.length,1);
  report.drawing = {revision:published.revision,previewId:proposed.previewId,review:"required"};
  await verify(pkg,id);
  report.revision = saved.revision;
  report.status = "passed";
} finally {
  attempt.final_revision=report.revision;
  attempt.elapsedMs=Math.round(performance.now()-started);
  attempt.calls=report.steps.length;
  const file = join(root,"replay.json");
  writeFileSync(file,JSON.stringify(report,null,2)+"\n",{flag:"wx"});
  console.log(JSON.stringify({file,status:report.status,steps:report.steps.length}));
}
