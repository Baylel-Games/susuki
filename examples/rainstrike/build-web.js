// From the repository root: node examples/rainstrike/build-web.js [--zip]
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const { bakeWeb } = require("../../tools/smart-build.js");

const root = path.resolve(__dirname, "../..");
const out = path.join(root, process.argv.includes("--site") ? "web/rainstrike" : "out/rainstrike-web");
const target = "wasm32-unknown-unknown";
const run = (cmd, args, cwd = root) => execFileSync(cmd, args, { cwd, stdio: "inherit" });
fs.mkdirSync(out, { recursive: true });

// Use the checked-in sheets. Regenerate only when explicitly requested or missing.
if (process.argv.includes("--art") || !fs.existsSync(path.join(__dirname, "art/objects.json"))) {
  run(process.execPath, [path.join(__dirname, "art.js")]);
}
const parts = bakeWeb("rainstrike", out);
run("cargo", ["build", "--release", "--locked", "--target", target, "--example", "rainstrike"]);
run("wasm-bindgen", ["--target", "web", "--no-typescript", "--out-dir", out,
  path.join(process.env.CARGO_TARGET_DIR || "target", target, "release/examples/rainstrike.wasm")]);

// Relative URLs allow a domain root, a project path or an embedded game page.
fs.copyFileSync(path.join(root, "web/gpu.js"), path.join(out, "gpu.js"));
fs.copyFileSync(path.join(root, "web/prepared.js"), path.join(out, "prepared.js"));
const assets = ["rainstrike.js", "rainstrike_bg.wasm", "gpu.js", "prepared.js", ...parts];
const hash = createHash("sha256");
for (const name of assets) hash.update(fs.readFileSync(path.join(out, name)));
const rev = hash.digest("hex").slice(0, 12);
const html = fs.readFileSync(path.join(__dirname, "web.html"), "utf8")
  .replaceAll("__BUILD_ID__", rev);
fs.writeFileSync(path.join(out, "index.html"), html);
console.log("Rainstrike web", rev, out);

if (process.argv.includes("--zip")) {
  // Always create a fresh archive with index.html at the root and no editor or OS files.
  const archive = path.join(root, "out/rainstrike-web.zip");
  fs.mkdirSync(path.dirname(archive), { recursive: true });
  run("cargo", ["run", "--release", "--locked", "--manifest-path", "tools/foley/Cargo.toml",
    "--example", "rainstrike-zip", "--", out, archive, "index.html", ...assets]);
  console.log("Upload", archive);
}
