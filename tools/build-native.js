// node tools/build-native.js [field|lab|lamplighter|rainstrike|susuki|your-example]
const fs = require("node:fs");
const path = require("node:path");
const {bake} = require("./smart-build.js");
const game = process.argv[2] || "field";
const folder = path.resolve(__dirname, "..", "out", "native", game);
try {
  const binary = bake(game, path.join(folder, game + ".susuki"));
  fs.copyFileSync(binary, path.join(folder, path.basename(binary)));
  console.log("Prepared native release:", folder);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
