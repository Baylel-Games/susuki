// Builds the browser demo into web/: a landing page, Field, Viraj and Rainstrike.
//   node tools/build-web.js   then   node tools/serve-web.js   (or upload web/ to any static host)
// One-time setup:  rustup target add wasm32-unknown-unknown   and   cargo install wasm-bindgen-cli --version <the
// wasm-bindgen version in Cargo.lock>
const { execFileSync } = require("child_process");
const path = require("path");
const root = path.join(__dirname, "..");
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit" });
require("./smart-build.js").bakeWeb("field", path.join(root, "web/pkg"));
for (const game of ["field", "viraj"]) {
  run("cargo", ["build", "--release", "--locked", "--target", "wasm32-unknown-unknown", "--example", game]);
  run("wasm-bindgen", ["--target", "web", "--no-typescript", "--out-dir", "web/pkg", path.join(process.env.CARGO_TARGET_DIR || "target", "wasm32-unknown-unknown", "release", "examples", `${game}.wasm`)]);
}
run(process.execPath, ["tools/pack-viraj.js"]);
run(process.execPath, ["examples/rainstrike/build-web.js", "--site"]);
require("./build-docs.js");
console.log("built web/: index.html, play.html, pkg/, img/, rainstrike/");
