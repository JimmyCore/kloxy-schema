// Checks docs/ and code comments against the rules in docs/README.md and generates docs/STATUS.md.
//
//   node kloxy/tools/docs.mjs           check only, exit code 1 on any problem
//   node kloxy/tools/docs.mjs --write   also rewrite docs/STATUS.md

import { readFileSync, writeFileSync, readdirSync, existsSync, statSync } from "node:fs";
import { join, dirname, resolve, relative, basename } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const docs = join(root, "docs");
const write = process.argv.includes("--write");
const problems = [];
const problem = (file, msg) => problems.push(`${relative(root, file).replaceAll("\\", "/")}: ${msg}`);

const PLAN_STATUS = ["active", "ready", "idea", "done"];
const STAGE_STATUS = ["done", "active", "open", "dropped", "unclear", "idea"];
const workKinds = new Map([
  ["code", "Implementation"],
  ["check", "Automated verification"],
  ["data", "Engineering inputs"],
  ["review", "Manual acceptance"],
  ["live", "Live model evaluation"],
  ["hardware", "Release measurements"],
  ["idea", "Deferred"],
]);
const DECISION_STATUS = ["accepted", "open", "superseded", "rejected"];

function mdFiles(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => f.endsWith(".md"))
    .sort()
    .map((f) => join(dir, f));
}

function frontMatter(file) {
  const text = readFileSync(file, "utf8").replace(/\r\n/g, "\n");
  const m = text.match(/^---\n([\s\S]*?)\n---\n/);
  if (!m) return { meta: null, body: text };
  const meta = {};
  for (const line of m[1].split("\n")) {
    const kv = line.match(/^([a-z-]+):\s*(.*?)\s*(#.*)?$/);
    if (kv) meta[kv[1]] = kv[2];
  }
  return { meta, body: text.slice(m[0].length) };
}

function section(body, title) {
  const m = body.match(new RegExp(`^## ${title}\\s*\\n([\\s\\S]*?)(?=^## |(?![\\s\\S]))`, "m"));
  return m ? m[1] : "";
}

function tableRows(text) {
  const rows = [];
  let heading = "Stages";
  for (const line of text.split("\n")) {
    if (line.startsWith("### ")) heading = line.slice(4).trim();
    if (!line.startsWith("|") || /^\|\s*(?:-|Id\s*\|)/.test(line)) continue;
    const fields = line.split("|").slice(1, -1).map((c) => c.trim());
    rows.push({ heading, fields });
  }
  return rows;
}

// Headings like "Stand E2 (2026-12-05)" turn a plan into a logbook.
function noLogbook(file, body) {
  for (const line of body.split("\n")) {
    if (/^#+\s.*\b(Stand|Status|Ergebnis|Result|Progress)\b.*\d{4}/.test(line)) problem(file, `logbook heading: ${line.trim()}`);
  }
}

function slug(text) {
  return text.toLowerCase().trim().replace(/[^\p{L}\p{N}_ -]/gu, "").replaceAll(" ", "-");
}

function checkLinks(file, body) {
  for (const m of body.matchAll(/\]\(([^)#\s]+)(#[^)]*)?\)/g)) {
    const target = m[1];
    if (/^[a-z]+:/.test(target)) continue;
    if (!existsSync(resolve(dirname(file), target))) problem(file, `broken link ${target}`);
  }
}

// ---------------------------------------------------------------- plans

const plans = [];
const stageIds = new Map();
for (const file of mdFiles(join(docs, "plans"))) {
  const { meta, body } = frontMatter(file);
  if (!meta) {
    problem(file, "missing front matter");
    continue;
  }
  if (meta.redirect) {
    checkLinks(file, body);
    const target = meta.redirect;
    const path = resolve(dirname(file), target);
    if (dirname(path) !== dirname(file) || path === file || !existsSync(path) ||
        !target.endsWith(".md") || !frontMatter(path).meta?.id ||
        !body.includes(`](${target})`) || /^\|/m.test(body)) {
      problem(file, "invalid plan redirect");
    }
    continue;
  }
  for (const key of ["id", "title", "status"]) if (!meta[key]) problem(file, `missing ${key}`);
  if (meta.status && !PLAN_STATUS.includes(meta.status)) problem(file, `status must be one of ${PLAN_STATUS.join(", ")}`);
  if (meta.status === "done") problem(file, "a done plan belongs in docs/archive/");
  if (meta.id && !/^[A-Z]+$/.test(meta.id)) problem(file, "id must be upper-case letters");
  const stages = [];
  const prefixes = new Set([meta.id, ...(meta.prefixes || "").split(/\s+/).filter(Boolean)]);
  for (const { heading, fields } of tableRows(section(body, "Stages"))) {
    const [id, stage, acceptance, status = ""] = fields;
    if (fields.length !== 4 || !id || !stage || !acceptance) problem(file, "each stage needs an id, title, acceptance criteria and status");
    if (!id || !/^[A-Z]+-[\w-]+$/.test(id) || !prefixes.has(id.split("-")[0])) problem(file, `invalid stage or undeclared prefix: ${id}`);
    if (stageIds.has(id)) problem(file, `stage ${id} also in ${stageIds.get(id)}`);
    stageIds.set(id, basename(file));
    const word = status.split(/[\s;,(]/)[0];
    if (!STAGE_STATUS.includes(word)) problem(file, `stage ${id}: status must start with one of ${STAGE_STATUS.join(", ")}`);
    const label = status.match(/^(?:open|active|unclear)\s+\(([a-z]+)\)$/)?.[1];
    const kind = word === "idea" ? "idea" : label;
    const matches = kind === "code" ? /^Agent [12]$/.test(heading) : heading === workKinds.get(kind);
    if (word !== "done" && word !== "dropped" && (!matches || label === "idea")) {
      problem(file, `${id} does not belong under ${heading} with status ${status}`);
    }
    stages.push({ id, heading, kind, word });
  }
  if (!stages.length) problem(file, "no stages (## Stages with a table)");
  noLogbook(file, body);
  checkLinks(file, body);
  plans.push({ file, meta, stages });
}
if (plans.length !== 1) problem(join(docs, "plans"), "expected one work plan");

// ---------------------------------------------------------------- decisions

const decisions = [];
const decisionDir = join(docs, "decisions");
for (const file of mdFiles(decisionDir)) {
  const name = basename(file);
  const { meta, body } = frontMatter(file);
  if (!/^\d{4}-\d{2}-\d{2}-[a-z0-9-]+\.md$/.test(name)) problem(file, "name must be YYYY-MM-DD-slug.md");
  if (!meta) {
    problem(file, "missing front matter");
    continue;
  }
  for (const key of ["title", "status"]) if (!meta[key]) problem(file, `missing ${key}`);
  if (meta.status && !DECISION_STATUS.includes(meta.status)) problem(file, `status must be one of ${DECISION_STATUS.join(", ")}`);
  if (meta.status === "superseded" && !meta["superseded-by"]) problem(file, "superseded needs superseded-by");
  for (const key of ["supersedes", "superseded-by"]) {
    if (meta[key] && !existsSync(join(decisionDir, meta[key]))) problem(file, `${key}: ${meta[key]} does not exist`);
  }
  noLogbook(file, body);
  checkLinks(file, body);
  decisions.push({ file, name, meta });
}

// ---------------------------------------------------------------- archive, guides, reference, README

for (const file of mdFiles(join(docs, "archive"))) {
  const { meta } = frontMatter(file);
  if (!meta || meta.status !== "archived" || !meta.summary) problem(file, "archive files start with status: archived and a summary");
}
const allowed = new Set(["README.md", "STATUS.md"]);
for (const entry of readdirSync(docs)) {
  const path = join(docs, entry);
  if (statSync(path).isFile() && !allowed.has(entry)) problem(path, "loose file in docs/: use plans/, decisions/, guides/, reference/ or archive/");
}
for (const file of [join(docs, "README.md"), ...mdFiles(join(docs, "guides")), ...mdFiles(join(docs, "reference"))]) {
  if (existsSync(file)) checkLinks(file, frontMatter(file).body);
}

// ---------------------------------------------------------------- code comments

// Comments say what code does, not where a plan describes it. A date counts only where it reads like a log entry;
// example values (a price date, a manual edition) are fine.
const LOG_DATE = /\b(seit|Stand|Begutachtung|Fehleranalyse|Fehlersuche|Bugjagd|Entscheid|Nutzer|Umbau|Nachtrag|Überarbeitung|gilt|since|decided)\b[^.]{0,20}20\d\d-\d\d-\d\d|, 20\d\d-\d\d-\d\d\)/;
const REFERENCE = new RegExp(/docs\/(plans|decisions|archive|guides)|[A-Za-z]+-plan(\.md)?\b|-Plan\b|\bEtappe\b|\bSchleife \d|\bstage [A-Z]+-/.source + "|" + LOG_DATE.source);
const codeRoots = ["kloxy/crates", "kloxy/desktop/src", "kloxy/desktop/src-tauri/src", "kloxy/desktop/tests", "kloxy/tools"].map((p) => join(root, p));
const skipDirs = new Set(["node_modules", "target", "dist", "testdata", "gen"]);

function* codeFiles(dir) {
  if (!existsSync(dir)) return;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (!skipDirs.has(entry.name)) yield* codeFiles(join(dir, entry.name));
    } else if (/\.(rs|ts|tsx|mjs|ps1)$/.test(entry.name) && !entry.name.endsWith(".d.ts")) {
      yield join(dir, entry.name);
    }
  }
}

function commentOf(line, ps1) {
  const t = line.trim();
  if (ps1) return t.startsWith("#") ? t : null;
  if (t.startsWith("//") || t.startsWith("/*") || t.startsWith("*")) return t;
  const at = line.search(/\s\/\/\s/);
  return at >= 0 ? line.slice(at) : null;
}

let commentRefs = 0;
for (const file of [...codeRoots].flatMap((r) => [...codeFiles(r)])) {
  if (file.endsWith("docs.mjs")) continue;
  const ps1 = file.endsWith(".ps1");
  readFileSync(file, "utf8")
    .split("\n")
    .forEach((line, i) => {
      const c = commentOf(line, ps1);
      if (c && REFERENCE.test(c)) {
        commentRefs++;
        if (commentRefs <= 40) problem(file, `line ${i + 1}: comment refers to a plan, stage or date: ${c.slice(0, 120)}`);
      }
    });
}
if (commentRefs > 40) problems.push(`... ${commentRefs - 40} more comments with references`);

// ---------------------------------------------------------------- STATUS.md

const link = (file) => relative(docs, file).replaceAll("\\", "/");
const lines = [
  "# Work summary",
  "",
  "Generated by `node kloxy/tools/docs.mjs --write`. Edit the linked work plan.",
];
for (const plan of plans) {
  const path = link(plan.file);
  const pending = plan.stages.filter((s) => !["done", "dropped", "idea"].includes(s.word));
  const count = (kind) => pending.filter((s) => s.kind === kind).length;
  const heading = (name) => `[${name}](${path}#${slug(name)})`;
  lines.push("", `## [${plan.meta.title}](${path})`);
  if (plan.meta.status === "idea") {
    lines.push("", "Deferred.");
    continue;
  }
  lines.push("", `**${count("code")} implementation packages** and **${pending.length - count("code")} evidence items** remain.`,
    "", "| Section | Remaining |", "|---|---:|");
  const sections = new Set(plan.stages.filter((s) => s.heading !== "Deferred").map((s) => s.heading));
  for (const name of sections) {
    lines.push(`| ${heading(name)} | ${pending.filter((s) => s.heading === name).length} |`);
  }
  if (plan.stages.some((s) => s.heading === "Deferred")) {
    lines.push("", heading("Deferred") + " work is excluded from the totals.");
  }
}
lines.push("", "## Open decisions", "");
const open = decisions.filter((d) => d.meta.status === "open");
if (!open.length) lines.push("None.");
for (const d of open) lines.push(`- [${d.meta.title}](${link(d.file)})`);
const count = (s) => decisions.filter((d) => d.meta.status === s).length;
lines.push("", "## Decisions", "", `${count("accepted")} accepted, ${count("open")} open, ${count("superseded")} superseded, ${count("rejected")} rejected, in [decisions/](decisions/).`, "");
const status = lines.join("\n");

const statusFile = join(docs, "STATUS.md");
if (write) writeFileSync(statusFile, status);
else if (!existsSync(statusFile) || readFileSync(statusFile, "utf8").replace(/\r\n/g, "\n") !== status) problem(statusFile, "out of date: run node kloxy/tools/docs.mjs --write");

if (problems.length) {
  console.log(problems.join("\n"));
  console.log(`\n${problems.length} problem(s) in docs. Rules: docs/README.md`);
  process.exit(1);
}
console.log(`docs ok: ${plans.length} plan, ${decisions.length} decisions, no references in comments`);
