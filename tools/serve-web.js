// Serves web/ at http://localhost:8080 (or the port given), for the browser build: node tools/serve-web.js [port]
const http = require("http"), fs = require("fs"), path = require("path");
const root = fs.realpathSync(path.join(__dirname, "..", "web"));
const types = {
  ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript",
  ".wasm": "application/wasm", ".json": "application/json", ".mp3": "audio/mpeg",
  ".txt": "text/plain; charset=utf-8", ".xml": "application/xml; charset=utf-8",
  ".md": "text/markdown; charset=utf-8", ".yaml": "application/yaml",
  ".png": "image/png", ".svg": "image/svg+xml",
};
const inside = file => file === root || file.startsWith(root + path.sep);

const server = http.createServer(async (req, res) => {
  const raw = req.url.split("?")[0];
  let name;
  try { name = decodeURIComponent(raw); }
  catch { return res.writeHead(400).end(); }
  if (!name.startsWith("/") || name.startsWith("//") || /[\\:\0]/.test(name)) return res.writeHead(400).end();

  let file = path.resolve(root, "." + name);
  if (!inside(file)) return res.writeHead(403).end();
  const info = name.endsWith("/") ? null : await fs.promises.stat(file).catch(() => null);
  if (name.endsWith("/") || info?.isDirectory()) file = path.join(file, "index.html");
  else if (!info && !path.extname(file)) file += ".html";

  res.setHeader("Cache-Control", "no-store");
  try {
    const real = await fs.promises.realpath(file);
    if (!inside(real)) return res.writeHead(403).end();
    // Keep relative links working on nested pages and preserve the original query.
    if (info?.isDirectory()) return res.writeHead(308, { Location: raw + "/" + req.url.slice(raw.length) }).end();
    const data = await fs.promises.readFile(real);
    res.writeHead(200, { "Content-Type": types[path.extname(file)] || "application/octet-stream" }).end(data);
  } catch {
    const page = await fs.promises.readFile(path.join(root, "404.html")).catch(() => "Not found");
    res.writeHead(404, { "Content-Type": types[".html"] }).end(page);
  }
});

module.exports = server;
if (require.main === module) {
  const port = Number(process.argv[2] || process.env.PORT || 8080);
  server.listen(port, "127.0.0.1", () => console.log("http://localhost:" + server.address().port));
}
