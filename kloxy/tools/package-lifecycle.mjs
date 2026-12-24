// Run only with independently supplied package IDs. Keep the isolated installation for inspection.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {mkdirSync, readFileSync, writeFileSync, readdirSync, lstatSync, cpSync} from "node:fs";
import {join, resolve} from "node:path";
import {fileURLToPath} from "node:url";
import {verify} from "./package.mjs";

const [before, previous, after, candidate, output] = process.argv.slice(2);
assert(process.platform==="win32" && process.argv.length===7 && previous!==candidate,
  "Expected previous package, previous ID, candidate package, candidate ID, fresh output");
const from=await verify(resolve(before),previous);
const to=await verify(resolve(after),candidate);
assert.deepEqual([from.version,to.version],["0.1.0","0.1.1"],"A supported version upgrade is required");
const root = resolve(output);
mkdirSync(root);
function directory(name) {
  const path = join(root,name);
  mkdirSync(path);
  return path;
}
const profile = directory("Test profile");
const env = {SystemRoot:process.env.SystemRoot, WINDIR:process.env.WINDIR,
  TEMP:directory("Temp"), APPDATA:directory("Settings"), LOCALAPPDATA:directory("Local"),
  USERPROFILE:profile, KLOXY_KEYRING:"off", PATH:"", WEBVIEW2_USER_DATA_FOLDER:join(profile,"WebView")};
env.TMP = env.TEMP;
const install = join(profile,"Kloxy Studio");
const report = {format:1,kind:"scriptedReplay",previous,candidate,steps:[],status:"failed",
  fromVersion:from.version,toVersion:to.version,
  omitted:["humanReview","liveAgent","cleanAccount"],release:"open"};
const tool = name=>fileURLToPath(new URL(name,import.meta.url));
function execute(file,args,cwd=root,environment=env) {
  return execFileSync(file,args,{cwd,windowsHide:true,timeout:300000,encoding:"utf8",env:environment});
}
function activate(action,id,pkg) {
  const args=["-NoProfile","-NonInteractive","-ExecutionPolicy","RemoteSigned","-File",tool("desktop-install.ps1"),
    "-Action",action,"-Root",install,"-Id",id];
  if (pkg) args.push("-Package",resolve(pkg));
  const result=JSON.parse(execute(join(process.env.SystemRoot,"System32/WindowsPowerShell/v1.0/powershell.exe"),args,root,process.env));
  assert.equal(action==="Preview"?result.proposed:result.active,id);
  report.steps.push({action,id});
  return result;
}
function fingerprint(path) {
  const item=lstatSync(path);
  assert(!item.isSymbolicLink());
  if (item.isFile()) return createHash("sha256").update(readFileSync(path)).digest("hex");
  return readdirSync(path).sort().map(name=>[name,fingerprint(join(path,name))]);
}
const jobs=directory("Saved jobs");
const project=join(jobs,"H01","Project.kxp");
const cli=(id,...args)=>JSON.parse(execute(join(install,id,"kloxy-cli.exe"),[...args,"--json"],jobs));
const data=["Library","Settings","History"].map(name=>{
  const path=join(profile,name);
  writeFileSync(path,name,{flag:"wx"});
  return path;
});
try {
  activate("Install",previous,before);
  activate("Verify",previous);
  cli(previous,"example","h01-ch","--job","H01");
  const original=cli(previous,"open",project);
  const snapshot=()=>[jobs,...data].map(fingerprint);
  const saved=snapshot();
  const preview=activate("Preview",candidate,after);
  assert.equal(preview.active,previous);
  assert.equal(preview.fromVersion,from.version);
  assert.equal(preview.version,to.version);
  assert.equal(preview.migration,"none");
  assert.deepEqual(preview.userDataChanges,[]);
  // Interrupted transfers and a not-yet-committed activation must never be selected.
  mkdirSync(join(install,".staging-interrupted"));
  writeFileSync(join(install,".activation-interrupted"),"{",{flag:"wx"});
  activate("Verify",previous);
  const upgrade=activate("Install",candidate,after);
  activate("Verify",candidate);
  assert.deepEqual(cli(candidate,"distribution"),{version:to.version,worker:to.worker,contract:to.contract});
  assert.deepEqual(cli(candidate,"open",project),original);
  const replay=join(root,"SDK replay");
  execute(process.execPath,[tool("package-replay.mjs"),upgrade.directory,candidate,replay]);
  const receipt=JSON.parse(readFileSync(join(replay,"replay.json")));
  assert.equal(receipt.status,"passed");
  assert.equal(receipt.package,candidate);
  report.replay=fingerprint(join(replay,"replay.json"));
  const studio=directory("Cold reopen");
  const copy=join(studio,"Project.kxs");
  cpSync(join(replay,"Delivery"),studio,{recursive:true});
  const result=join(studio,"studio.json");
  execute(join(install,candidate,"kloxy.exe"),[copy,"--bench",result],studio);
  const opened=JSON.parse(readFileSync(result));
  assert(!opened.error && !opened.env.error && opened.env.pages>1);
  report.studio={pages:opened.env.pages,digest:fingerprint(result)};
  activate("Rollback",previous);
  activate("Verify",previous);
  assert.deepEqual(cli(previous,"open",project),original);
  activate("Install",candidate,after);
  activate("Verify",candidate);
  assert.deepEqual(cli(candidate,"open",project),original);
  assert.deepEqual(snapshot(),saved);
  const fresh=directory("Offline reinstall");
  execute(join(process.env.SystemRoot,"System32/WindowsPowerShell/v1.0/powershell.exe"),
    ["-NoProfile","-NonInteractive","-ExecutionPolicy","RemoteSigned","-File",tool("desktop-install.ps1"),
     "-Action","Install","-Root",fresh,"-Id",candidate,"-Package",resolve(after)],root,process.env);
  await verify(join(fresh,candidate),candidate);
  assert.deepEqual(JSON.parse(execute(join(fresh,candidate,"kloxy-cli.exe"),["open",project,"--json"],jobs)),original);
  assert.deepEqual(snapshot(),saved);
  report.reinstalled=true;
  report.status="passed";
} finally {
  writeFileSync(join(root,"delivery.json"),JSON.stringify(report,null,2)+"\n",{flag:"wx"});
}
