#!/usr/bin/env node
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { homedir, platform } from "node:os";
import { dirname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { inflateRawSync } from "node:zlib";

const APP_IDENTIFIER = "com.dexforge.app";
const scriptDir = dirname(fileURLToPath(import.meta.url));
const lock = JSON.parse(readFileSync(join(scriptDir, "tools.lock.json"), "utf8"));

function defaultToolsDir() {
  const home = homedir();
  switch (platform()) {
    case "win32":
      return join(process.env.APPDATA ?? join(home, "AppData", "Roaming"), APP_IDENTIFIER, "tools");
    case "darwin":
      return join(home, "Library", "Application Support", APP_IDENTIFIER, "tools");
    default:
      return join(process.env.XDG_DATA_HOME ?? join(home, ".local", "share"), APP_IDENTIFIER, "tools");
  }
}

function parseArgs(argv) {
  const options = { dest: process.env.DEXFORGE_TOOLS_DIR ?? defaultToolsDir(), only: null, force: false, verifyOnly: false };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--dest") options.dest = argv[++index];
    else if (arg === "--only") options.only = new Set(argv[++index].split(","));
    else if (arg === "--force") options.force = true;
    else if (arg === "--verify-only") options.verifyOnly = true;
    else if (arg === "--help" || arg === "-h") {
      console.log("Usage: node scripts/fetch-tools.mjs [--dest <dir>] [--only jadx,apktool,smali,baksmali] [--force] [--verify-only]");
      process.exit(0);
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }
  if (!options.dest) throw new Error("--dest requires a directory");
  options.dest = resolve(options.dest);
  return options;
}

function sha256(buffer) {
  return createHash("sha256").update(buffer).digest("hex");
}

async function download(url) {
  const response = await fetch(url, { redirect: "follow" });
  if (!response.ok) throw new Error(`Download failed (${response.status} ${response.statusText}): ${url}`);
  return Buffer.from(await response.arrayBuffer());
}

function extractZip(buffer, destination) {
  const eocdSignature = 0x06054b50;
  let eocd = -1;
  for (let offset = buffer.length - 22; offset >= Math.max(0, buffer.length - 65557); offset -= 1) {
    if (buffer.readUInt32LE(offset) === eocdSignature) {
      eocd = offset;
      break;
    }
  }
  if (eocd < 0) throw new Error("Archive is not a valid ZIP file");
  const entryCount = buffer.readUInt16LE(eocd + 10);
  let cursor = buffer.readUInt32LE(eocd + 16);
  const root = resolve(destination) + sep;
  for (let entry = 0; entry < entryCount; entry += 1) {
    if (buffer.readUInt32LE(cursor) !== 0x02014b50) throw new Error("Corrupt ZIP central directory");
    const method = buffer.readUInt16LE(cursor + 10);
    const compressedSize = buffer.readUInt32LE(cursor + 20);
    const nameLength = buffer.readUInt16LE(cursor + 28);
    const extraLength = buffer.readUInt16LE(cursor + 30);
    const commentLength = buffer.readUInt16LE(cursor + 32);
    const localOffset = buffer.readUInt32LE(cursor + 42);
    const name = buffer.toString("utf8", cursor + 46, cursor + 46 + nameLength);
    cursor += 46 + nameLength + extraLength + commentLength;

    const target = resolve(destination, name);
    if (!target.startsWith(root)) throw new Error(`Refusing to extract entry outside destination: ${name}`);
    if (name.endsWith("/")) {
      mkdirSync(target, { recursive: true });
      continue;
    }
    const localNameLength = buffer.readUInt16LE(localOffset + 26);
    const localExtraLength = buffer.readUInt16LE(localOffset + 28);
    const dataStart = localOffset + 30 + localNameLength + localExtraLength;
    const data = buffer.subarray(dataStart, dataStart + compressedSize);
    let content;
    if (method === 0) content = data;
    else if (method === 8) content = inflateRawSync(data);
    else throw new Error(`Unsupported ZIP compression method ${method} for ${name}`);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, content, { mode: name.startsWith("bin/") ? 0o755 : 0o644 });
  }
}

async function install(tool, options) {
  const target = join(options.dest, tool.target);
  const marker = join(options.dest, `.${tool.id}-${tool.version}.sha256`);
  if (!options.force && existsSync(target) && existsSync(marker) && readFileSync(marker, "utf8").trim() === tool.sha256) {
    console.log(`= ${tool.id} ${tool.version} already installed at ${target}`);
    return;
  }
  if (options.verifyOnly) throw new Error(`${tool.id} ${tool.version} is not installed at ${target}`);
  console.log(`> downloading ${tool.id} ${tool.version}`);
  const payload = await download(tool.url);
  const actual = sha256(payload);
  if (actual !== tool.sha256) {
    throw new Error(`Checksum mismatch for ${tool.id} ${tool.version}: expected ${tool.sha256}, got ${actual}`);
  }
  console.log(`  sha256 verified ${actual}`);
  if (tool.kind === "zip") {
    const staging = `${target}.partial`;
    rmSync(staging, { recursive: true, force: true });
    mkdirSync(staging, { recursive: true });
    extractZip(payload, staging);
    rmSync(target, { recursive: true, force: true });
    renameSync(staging, target);
  } else {
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(`${target}.partial`, payload);
    renameSync(`${target}.partial`, target);
  }
  writeFileSync(marker, `${tool.sha256}\n`);
  console.log(`  installed to ${target}`);
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  mkdirSync(options.dest, { recursive: true });
  console.log(`Managed tools directory: ${options.dest}`);
  const selected = lock.tools.filter((tool) => !options.only || options.only.has(tool.id));
  if (selected.length === 0) throw new Error("No tools selected");
  const failures = [];
  for (const tool of selected) {
    try {
      await install(tool, options);
    } catch (error) {
      failures.push(`${tool.id}: ${error.message}`);
      console.error(`! ${tool.id}: ${error.message}`);
    }
  }
  if (failures.length > 0) {
    console.error(`\n${failures.length} tool(s) failed:\n  ${failures.join("\n  ")}`);
    process.exit(1);
  }
  console.log("\nAll tools verified. Point DEXFORGE at this folder in Settings > Toolchain > Managed tools folder if you used --dest.");
}

main().catch((error) => {
  console.error(error.message);
  process.exit(1);
});
