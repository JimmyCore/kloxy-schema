// A local test distribution. Review the manifest digest separately before activation.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFileSync, createReadStream, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { strict as assert } from "node:assert";

const root = fileURLToPath(new URL("../", import.meta.url));
const samples = "crates/kxcore/src/plant/jobs/starter";
const resources = {
  "kloxy.exe": "target/debug/kloxy.exe",
  "kloxy-cli.exe": "target/debug/kloxy-cli.exe",
  "engineering-sdk.md": "../docs/reference/engineering-sdk.md",
  "schema-norms.md": "../docs/reference/schema-norms.md",
  "heating.ts": "crates/kxcore/src/ai/worker/heating.ts",
  "heating.json": "crates/kxcore/tests/it/ki/public_planning/heating.json",
  ...Object.fromEntries(["standard","compact","cooling","rooms","combined","ventilation"].map(name=>[name+".json",samples+"/"+name+".json"])),
};
const files = [...Object.keys(resources), "native.d.ts", "engineering.d.ts"].sort();
const digest = bytes => createHash("sha256").update(bytes).digest("hex");
const json = path => JSON.parse(readFileSync(path, "utf8"));

async function measure(dir, name) {
  const file = join(dir, name);
  const stat = lstatSync(file);
  assert(stat.isFile() && stat.size > 0 && !stat.isSymbolicLink(), "Invalid package file: " + name);
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return {size:stat.size, sha256:hash.digest("hex")};
}

export async function verify(dir, expected) {
  assert.match(expected,/^[a-f0-9]{64}$/);
  assert(!lstatSync(dir).isSymbolicLink());
  assert.deepEqual(readdirSync(dir).sort(),[...files,"manifest.json"].sort());
  const meta = await measure(dir, "manifest.json");
  assert.equal(meta.sha256, expected, "Wrong package identity");
  const manifest = json(join(dir,"manifest.json"));
  assert.equal(manifest.format,1);
  assert.equal(manifest.contract,1);
  assert(["0.1.0","0.1.1"].includes(manifest.version),"Unsupported distribution");
  assert.equal(manifest.worker,"embedded");
  assert.equal(manifest.channel,"test");
  assert.deepEqual(Object.keys(manifest.files).sort(),files);
  for (const name of files) assert.deepEqual(await measure(dir,name),manifest.files[name],"Package mismatch: "+name);
  return manifest;
}

async function build() {
  const version = json(join(root,"desktop/src-tauri/tauri.conf.json")).version;
  assert.match(version,/^\d+\.\d+\.\d+$/);
  assert.equal(json(join(root,"desktop/package.json")).version,version);
  const metadata = JSON.parse(execFileSync("cargo",["metadata","--no-deps","--format-version","1","--locked"],{cwd:root,encoding:"utf8"}));
  for (const name of ["kxdesk","kxcli","kxscript"]) assert.equal(metadata.packages.find(p=>p.name===name)?.version,version);
  const output = join(root,"target","packages");
  mkdirSync(output,{recursive:true});
  const stage = mkdtempSync(join(output,".staging-"));
  for (const [name,source] of Object.entries(resources)) copyFileSync(join(root,source),join(stage,name));
  const cli = (...args) => JSON.parse(execFileSync(join(stage,"kloxy-cli.exe"),[...args,"--json"],{
    cwd:stage, env:{...process.env, PATH:"", KLOXY_KEYRING:"off"},encoding:"utf8",timeout:60000,maxBuffer:4*1024*1024,
  }));
  assert.deepEqual(cli("distribution"),{version,contract:1,worker:"embedded"});
  const api = cli("types");
  assert.equal(api.version,1);
  const normalize = s=>s.replaceAll("\r\n","\n");
  assert.equal(normalize(api.declarations),normalize(readFileSync(join(root,"crates/kxcli/tests/sdk/engineering.d.ts"),"utf8")));
  writeFileSync(join(stage,"engineering.d.ts"),api.declarations);
  const native = cli("native","types");
  assert.match(native.declarations,/interface NativeApi/);
  writeFileSync(join(stage,"native.d.ts"),native.declarations);
  assert.equal(cli("isolation").studioTools,true);
  const manifest = {format:1,version,channel:"test",worker:"embedded",contract:api.version,files:{}};
  for (const name of files) manifest.files[name]=await measure(stage,name);
  const bytes = JSON.stringify(manifest,null,2)+"\n";
  const id = digest(bytes);
  writeFileSync(join(stage,"manifest.json"),bytes,{flag:"wx"});
  await verify(stage,id);
  const destination = join(output,"Kloxy "+version+" "+id.slice(0,16));
  if (existsSync(destination)) {
    await verify(destination,id);
    // Only these known files in our fresh, verified staging directory are disposable.
    const {unlinkSync,rmdirSync} = await import("node:fs");
    for (const file of [...files,"manifest.json"]) unlinkSync(join(stage,file));
    rmdirSync(stage);
  } else {
    renameSync(stage,destination);
  }
  console.log(JSON.stringify({directory:destination,id,version,channel:"test"}));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  if (!args.length) await build();
  else {
    assert(args.length===3 && args[0]==="--verify");
    const manifest = await verify(resolve(args[1]),args[2]);
    console.log(JSON.stringify({verified:true,version:manifest.version,id:args[2]}));
  }
}
