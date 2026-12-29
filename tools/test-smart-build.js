// node --test tools/test-smart-build.js. No Cargo build or art required.
const test = require("node:test");
const assert = require("node:assert/strict");
const child = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {bake, packageWeb} = require("./smart-build.js");
const files = ["index.bin", "slices.bin", "sprites.bin", "files.pack"];

function fixture(t) {
  const tmp = fs.realpathSync(os.tmpdir());
  const root = fs.mkdtempSync(path.join(tmp, "susuki-smart-"));
  t.after(() => {
    if (path.dirname(fs.realpathSync(root)) === tmp) fs.rmSync(root, {recursive:true, force:true});
  });
  const dir = path.join(root, "baked");
  const out = path.join(root, "web");
  fs.mkdirSync(dir);
  for (const name of files) fs.writeFileSync(path.join(dir, name), name);
  return {dir, out, manifest:path.join(out, "field.art.json")};
}

test("rebuild prunes only obsolete chunks from this game's previous manifest", t => {
  const {dir, out, manifest} = fixture(t);
  const original = packageWeb("field", dir, out);
  const old = JSON.parse(fs.readFileSync(manifest, "utf8"));
  const stale = old.parts.find(p => p.stream === 0).file;
  const hex = "a".repeat(20);
  const keep = [
    "other." + hex + ".bin", "field." + hex.toUpperCase() + ".bin",
    "field." + hex + "0.bin", "field-" + hex + ".bin",
    "field." + hex + ".bin.bak", "../field." + hex + ".bin"
  ];
  for (const file of keep) {
    fs.writeFileSync(path.join(out, file), "keep");
    old.parts.push({file});
  }
  const unlisted = "field." + "b".repeat(20) + ".bin";
  fs.writeFileSync(path.join(out, unlisted), "keep");
  old.parts.push(null, {file:42}, {file:stale});
  fs.writeFileSync(manifest, JSON.stringify(old));
  fs.writeFileSync(path.join(dir, "slices.bin"), "changed");
  const current = packageWeb("field", dir, out);
  assert.equal(fs.existsSync(path.join(out, stale)), false);
  assert.equal(current.includes(stale), false);
  for (const file of original) if (file !== stale) assert.ok(current.includes(file));
  for (const file of current) assert.ok(fs.existsSync(path.join(out, file)));
  for (const file of [...keep, unlisted]) assert.equal(fs.readFileSync(path.join(out, file), "utf8"), "keep");
});

test("a failed manifest write keeps every old chunk", t => {
  const {dir, out, manifest} = fixture(t);
  const previous = packageWeb("field", dir, out);
  fs.writeFileSync(path.join(dir, "sprites.bin"), "changed");
  const write = fs.writeFileSync;
  t.mock.method(fs, "writeFileSync", (file, ...args) => {
    if (file === manifest) throw new Error("manifest write failed");
    return write(file, ...args);
  });
  assert.throws(() => packageWeb("field", dir, out), /manifest write failed/);
  for (const file of previous) assert.ok(fs.existsSync(path.join(out, file)));
});

test("native releases skip unsupported games and require fresh output from custom examples", t => {
  const {dir} = fixture(t);
  let skip = "files.pack";
  const run = t.mock.method(child, "execFileSync", (command, args) => {
    if (command === "cargo") return;
    assert.equal(args[0], "--bake");
    for (const name of files) if (name !== skip) fs.writeFileSync(path.join(args[1], name), "fresh");
  });
  for (const game of ["viraj", "save"]) assert.throws(() => bake(game, dir), /does not support --bake/);
  assert.equal(run.mock.callCount(), 0);
  assert.throws(() => bake("my-game", dir), /did not bake files.pack/);
  for (const name of files) assert.equal(fs.readFileSync(path.join(dir, name), "utf8"), name);
  skip = null;
  const binary = bake("my-game", dir);
  assert.equal(path.parse(binary).name, "my-game");
  assert.deepEqual(fs.readdirSync(dir).sort(), [...files].sort());
  for (const name of files) assert.equal(fs.readFileSync(path.join(dir, name), "utf8"), "fresh");
});
