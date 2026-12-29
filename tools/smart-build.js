// Bake through the actual game binary so its pack order and sprite overrides agree
// with development. No engine-specific asset list lives in JavaScript.
const child = require("node:child_process");
const {createHash} = require("node:crypto");
const {gzipSync} = require("node:zlib");
const fs = require("node:fs");
const path = require("node:path");
const root = path.join(__dirname, "..");
const target = path.resolve(root, process.env.CARGO_TARGET_DIR || "target");
const run = (cmd, args) => child.execFileSync(cmd, args, {cwd: root, stdio: "inherit"});
const streams = ["slices.bin", "sprites.bin", "files.pack"];

function checkName(game) {
  if (typeof game !== "string" || !/^[\w-]+$/.test(game)) throw new Error("Expected an example name");
}

function bake(game, dir) {
  checkName(game);
  // These examples have their own command line. Launching them to bake would
  // open the rally or run the save example against the user's real storage.
  if (game === "viraj" || game === "save") throw new Error(game + " does not support --bake");
  const args = game === "susuki" ? ["--bin", game] : ["--example", game];
  run("cargo", ["build", "--release", "--locked", ...args]);
  const binary = path.join(target, "release", game === "susuki" ? "" : "examples",
    game + (process.platform === "win32" ? ".exe" : ""));
  // A custom example can exit successfully without understanding --bake.
  // Require a complete fresh set, even if a previous release already exists.
  fs.mkdirSync(dir, {recursive:true});
  const destination = fs.realpathSync(dir);
  const staging = fs.mkdtempSync(path.join(destination, ".bake-"));
  const outputs = [...streams, "index.bin"];
  try {
    run(binary, ["--bake", staging]);
    for (const name of outputs) {
      const file = fs.lstatSync(path.join(staging, name), {throwIfNoEntry:false});
      if (!file?.isFile() || !file.size) throw new Error(game + " did not bake " + name);
    }
    // Install the index last, after all its streams.
    for (const name of outputs) fs.renameSync(path.join(staging, name), path.join(destination, name));
  } finally {
    if (path.dirname(fs.realpathSync(staging)) === destination) fs.rmSync(staging, {recursive:true, force:true});
  }
  return binary;
}

// Never scan the output directory for chunks. It can contain unrelated games
// and hand-authored files. A broken or missing manifest owns no old names.
function oldChunks(game, manifest) {
  let old;
  try {
    old = JSON.parse(fs.readFileSync(manifest, "utf8"));
  } catch (e) {
    if (e.code === "ENOENT" || e instanceof SyntaxError) return [];
    throw e;
  }
  if (old?.format !== 1 || !Array.isArray(old.parts)) return [];
  const owned = new RegExp("^" + game + "\\.[0-9a-f]{20}\\.bin$");
  return new Set(old.parts.map(p => p?.file).filter(file => typeof file === "string" && owned.test(file)));
}

// The index is metadata only. Both textures and auxiliary files are compressed
// independently in bounded chunks. A manifest always refers to immutable parts.
function packageWeb(game, dir, out) {
  checkName(game);
  fs.mkdirSync(out, {recursive:true});
  const manifest = game + ".art.json";
  const file = path.join(out, manifest);
  const previous = oldChunks(game, file);
  const parts = [];
  function send(stream, raw) {
    const data = gzipSync(raw, {level:6});
    const id = createHash("sha256").update(data).digest("hex").slice(0, 20);
    const file = game + "." + id + ".bin";
    fs.writeFileSync(path.join(out, file), data);
    parts.push({stream, file, length:raw.length});
  }
  const index = fs.readFileSync(path.join(dir, "index.bin"));
  if (index.length > 64 * 1024 * 1024) throw new Error("Oversized Susuki asset index");
  send(-1, index);
  const buffer = Buffer.allocUnsafe(16 * 1024 * 1024);
  streams.forEach((name, stream) => {
    const fd = fs.openSync(path.join(dir, name), "r");
    try {
      for (;;) {
        const n = fs.readSync(fd, buffer, 0, buffer.length, null);
        if (!n) break;
        send(stream, buffer.subarray(0, n));
      }
    } finally { fs.closeSync(fd); }
  });
  const current = new Set(parts.map(p => p.file));
  fs.writeFileSync(file, JSON.stringify({format:1, parts}));
  for (const name of previous) {
    if (current.has(name)) continue;
    const chunk = path.join(out, name);
    if (fs.lstatSync(chunk, {throwIfNoEntry:false})?.isFile()) fs.unlinkSync(chunk);
  }
  return [manifest, ...current];
}

function bakeWeb(game, out) {
  const dir = path.join(target, "prepared", game);
  bake(game, dir);
  return packageWeb(game, dir, out);
}

module.exports = { bake, bakeWeb, packageWeb };
