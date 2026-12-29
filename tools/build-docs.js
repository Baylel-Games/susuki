// Stage shared images and the public skill without Rust, WebGPU or the rally checkout.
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

// The skills CLI can install from the site without cloning the example games.
// Publish only these two files, even if the working directory contains other material.
const name = "susuki-game-dev";
const source = path.join(root, "skills", name);
const index = path.join(root, "web", ".well-known", "agent-skills");
const files = ["SKILL.md", "agents/openai.yaml"];
const skill = fs.readFileSync(path.join(source, "SKILL.md"), "utf8");
const frontmatter = skill.split(/^---\s*$/m)[1] || "";
const description = frontmatter.match(/^description: (.+)$/m)?.[1]?.trim();
if (!description || frontmatter.match(/^name: (.+)$/m)?.[1]?.trim() !== name) {
  throw new Error("Expected single-line name and description in " + name + "/SKILL.md");
}
for (const file of files) {
  const dest = path.join(index, name, file);
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  fs.copyFileSync(path.join(source, file), dest);
}
fs.writeFileSync(path.join(index, "index.json"), JSON.stringify({
  skills: [{ name, description, files }],
}, null, 2) + "\n");
