// The site and guides are static HTML. Stage shared images without Rust, WebGPU or the rally checkout.
// Run directly for a docs preview, or as part of either browser build.
const fs = require("node:fs");
const path = require("node:path");
const root = path.join(__dirname, "..");
const images = path.join(root, "web", "img");
fs.mkdirSync(images, { recursive: true });
for (const [source, name] of [
  ["logo.svg", "logo.svg"], ["logo.png", "icon.png"], ["social.png", "social.png"],
  ["field-3.png", "field.png"], ["rainstrike.png", "rainstrike.png"], ["viraj.png", "viraj.png"],
]) {
  fs.copyFileSync(path.join(root, "docs", source), path.join(images, name));
}
