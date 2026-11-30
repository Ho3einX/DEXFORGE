#!/usr/bin/env node
import { readdirSync, readFileSync, statSync } from "node:fs";
import { extname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const skipDirs = new Set(["node_modules", "target", "dist", ".git", "gen", "icons"]);
const skipFiles = new Set(["package-lock.json", "Cargo.lock"]);
const codeExtensions = new Set([".rs", ".ts", ".tsx", ".js", ".mjs", ".cjs", ".css", ".html"]);
const configExtensions = new Set([".toml", ".yml", ".yaml", ".json", ".ps1", ".sh"]);

function walk(dir, files = []) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      if (!skipDirs.has(name)) walk(path, files);
    } else if (!skipFiles.has(name)) {
      files.push(path);
    }
  }
  return files;
}

function stripStrings(line) {
  return line.replace(/"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`(?:[^`\\]|\\.)*`/g, '""');
}

const problems = [];
for (const file of walk(root)) {
  const extension = extname(file);
  const rel = relative(root, file);
  if (rel.startsWith("docs/") && extension === ".md") continue;
  if (!codeExtensions.has(extension) && !configExtensions.has(extension)) continue;
  const lines = readFileSync(file, "utf8").split(/\r?\n/);
  lines.forEach((raw, index) => {
    const trimmed = raw.trim();
    const where = `${rel}:${index + 1}`;
    if (index === 0 && trimmed.startsWith("#!")) return;
    if (configExtensions.has(extension)) {
      if (stripStrings(raw).includes("#")) problems.push(`${where}: '#' outside a string in a config file`);
      return;
    }
    if (extension === ".rs" && trimmed.startsWith("#") && !trimmed.startsWith("#[") && !trimmed.startsWith("#![")) {
      problems.push(`${where}: '#' line that is not an attribute`);
    }
    if (trimmed.startsWith("//") || trimmed.startsWith("/*") || trimmed.startsWith("<!--")) {
      problems.push(`${where}: comment`);
    }
    if ([".ts", ".tsx", ".js", ".mjs"].includes(extension) && /(^|\s)#\s/.test(stripStrings(raw))) {
      problems.push(`${where}: '#' comment marker`);
    }
  });
}

if (problems.length > 0) {
  console.error(`Found ${problems.length} comment rule violation(s):\n${problems.join("\n")}`);
  process.exit(1);
}
console.log("No comment rule violations found.");
