// Collects the licences of everything shipped in the app into public/licences.txt.
// Usage: npm run licences [-- <rust target>]
import process from "node:process";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const target = process.argv[2] ?? "x86_64-pc-windows-msvc";
const LICENCE = /^(licen[cs]e|copying|notice|unlicense)/i;
const texts = new Map();

function add(name, version, licence, dir) {
  const files = existsSync(dir) ? readdirSync(dir).filter((f) => LICENCE.test(f) && !/\.(rs|js|ts|json)$/.test(f)) : [];
  const body = files.map((f) => join(dir, f)).flatMap((f) => { try { return [readFileSync(f, "utf8").replace(/\r/g, "").trim()]; } catch { return []; } });
  const text = body.join("\n\n") || `Licensed under ${licence}. The package contains no licence file.`;
  if (!texts.has(text)) texts.set(text, []);
  texts.get(text).push(`${name} ${version} (${licence ?? "see text"})`);
}

const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", target, "--manifest-path", "src-tauri/Cargo.toml"], { maxBuffer: 1 << 28 }));
// Walk normal dependencies only: build and test tools are not shipped.
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const seen = new Set();
const visit = (id) => {
  if (seen.has(id)) return;
  seen.add(id);
  for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) visit(d.pkg);
};
visit(meta.resolve.root);
for (const p of meta.packages) if (seen.has(p.id) && p.id !== meta.resolve.root) add(p.name, p.version, p.license, dirname(p.manifest_path));

const lock = JSON.parse(readFileSync("package-lock.json", "utf8"));
for (const [path, p] of Object.entries(lock.packages)) if (path && !p.dev && !p.optional) add(path.split("node_modules/").pop(), p.version, p.license, path);

const out = [...texts].sort((a, b) => a[1][0].localeCompare(b[1][0])).map(([text, who]) => `${who.sort().join("\n")}\n\n${text}`);
mkdirSync("public", { recursive: true });
writeFileSync("public/licences.txt", `EmberHost includes the following open-source software.\n\n${out.join(`\n\n${"=".repeat(72)}\n\n`)}\n`);
console.log(`${[...texts.values()].flat().length} packages, ${texts.size} licence texts`);
