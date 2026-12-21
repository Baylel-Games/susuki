#!/usr/bin/env node
// The sculptor: make and change sprite-stack objects by asking for them.
//
//   node tools/sculpt.js [--port 8090]      then open http://127.0.0.1:8090
//   node tools/sculpt.js --pending          lists the requests that wait for an agent
//   node tools/sculpt.js --state            for an agent beside the page: what is open and what is selected
//   node tools/sculpt.js --preview [FILE]   pictures of the open object, or of what the takes in FILE would make
//   node tools/sculpt.js --push FILE        shows the takes in FILE in the page, for the person to keep one
//
// The page (tools/sculptor/) shows one object and one prompt box. A request goes to an agent, which answers with code
// that draws voxels (tools/sculptor/AGENT.md says how). Who the agent is:
//   - with ANTHROPIC_API_KEY set, the Claude API (SCULPT_MODEL names another model than claude-opus-5-5);
//   - with OPENAI_API_KEY set, the OpenAI API (SCULPT_OPENAI_MODEL names another model than gpt-5.5);
//   - always, any coding agent that watches out/sculpt/requests/: each request is a JSON file there, and the answer
//     is a file beside it. The page waits until the answer is there.
// With more than one of these the page shows a switch. --provider claude|openai|files (or SCULPT_PROVIDER) says who is
// asked first. A request can carry up to 4 pictures as visual references.
// Objects are saved as art/sculpts/<id>.json and exported as art/sculpts/<id>.html, a page tools/export.js reads.
// Needs only Node (no packages). Listens on this machine only.
const http = require("http"), fs = require("fs"), path = require("path");
const Vox = require("./sculptor/vox.js");

const ROOT = path.join(__dirname, ".."), PAGE = path.join(__dirname, "sculptor"), SAVED = path.join(ROOT, "art", "sculpts");
const QUEUE = path.join(ROOT, "out", "sculpt", "requests"), ART = path.join(ROOT, "art");
const WANTED = (process.argv.includes("--provider") ? process.argv[process.argv.indexOf("--provider") + 1] : process.env.SCULPT_PROVIDER) || "";
const BRIEF = fs.readFileSync(path.join(PAGE, "AGENT.md"), "utf8");
const ROOM = 4;
const TEMPLATE = path.join(ART, "field-objects.html");   // its renderer is the one every page carries

function pending() {
  if (!fs.existsSync(QUEUE)) return [];
  return fs.readdirSync(QUEUE).filter(f => /^[a-z0-9-]+\.json$/.test(f) && !f.endsWith(".answer.json") &&
    !fs.existsSync(path.join(QUEUE, f.replace(/\.json$/, ".answer.json")))).map(f => path.join(QUEUE, f));
}
if (process.argv.includes("--pending")) {
  const list = pending();
  if (!list.length) console.log("nothing waits");
  list.forEach(f => { const r = JSON.parse(fs.readFileSync(f, "utf8")); console.log(f + "\n  " + r.kind + ", " + r.takes + " takes: " + r.prompt); });
  if (list.length) console.log("\nHow to answer: tools/sculptor/AGENT.md");
  process.exit(0);
}
const portAt = process.argv.indexOf("--port"), PORT = portAt > 0 ? +process.argv[portAt + 1] : 8090;

// ---- for an agent working beside the page ------------------------------------------------------------------------------
// These talk to a sculptor that is already running (node tools/sculpt.js) and end. tools/sculptor/AGENT.md says more.
function argAfter(flag) { const i = process.argv.indexOf(flag), v = process.argv[i + 1]; return i > 0 && v && !v.startsWith("--") ? v : null; }
async function tell(method, url, body) {
  let res;
  try { res = await fetch("http://127.0.0.1:" + PORT + url, { method: method, headers: body ? { "content-type": "application/json" } : {}, body: body ? JSON.stringify(body) : undefined }); }
  catch (e) { throw new Error("the sculptor is not running on port " + PORT + ": start it with  node tools/sculpt.js"); }
  const j = await res.json();
  if (!res.ok) throw new Error(j.error || "the sculptor answered " + res.status);
  return j;
}
function writePng(out, rgba, w, h) {
  const zlib = require("zlib"), raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) Buffer.from(rgba.buffer, rgba.byteOffset + y * w * 4, w * 4).copy(raw, y * (w * 4 + 1) + 1);
  const table = new Int32Array(256).map((_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c; });
  const chunk = (type, data) => {
    const head = Buffer.alloc(8); head.writeUInt32BE(data.length, 0); head.write(type, 4, "ascii");
    let c = -1; for (const b of Buffer.concat([head.subarray(4), data])) c = table[(c ^ b) & 255] ^ (c >>> 8);
    const tail = Buffer.alloc(4); tail.writeUInt32BE((c ^ -1) >>> 0, 0);
    return Buffer.concat([head, data, tail]);
  };
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 6;
  fs.writeFileSync(out, Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr), chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]));
}
// The page's own drawing code, run here: what a picture shows is what the page shows.
function viewer() {
  const Core = new Function(core() + "\nreturn { set: function (w, h, c, v) { W = w; H = h; COUNT = c; VIEW = v; }, lightStack: lightStack, outlineStack: outlineStack };")();
  const window = {};
  new Function("window", "Vox", "Core", fs.readFileSync(path.join(PAGE, "render.js"), "utf8"))(window, Vox, Core);
  return window.View;
}
// One picture of an object from four sides, each pixel 4 x 4. What is outside `mask` is dimmed.
function picture(file, grid, mask) {
  const View = viewer(), v = new View(grid, true), n = v.size, K = 4, GAP = 2, W = (n * 4 + GAP * 3) * K, H = n * K, out = new Uint8Array(W * H * 4);
  for (let i = 0; i < W * H; i++) { out[i * 4] = 27; out[i * 4 + 1] = 31; out[i * 4 + 2] = 41; out[i * 4 + 3] = 255; }
  for (let t = 0; t < 4; t++) {
    const buf = v.draw(0.6 + t * Math.PI / 2, mask ? { mask: mask, dim: true } : {});
    for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
      const s = (y * n + x) * 4; if (!buf[s + 3]) continue;
      for (let dy = 0; dy < K; dy++) for (let dx = 0; dx < K; dx++) {
        const d = ((y * K + dy) * W + (t * (n + GAP) + x) * K + dx) * 4;
        out[d] = buf[s]; out[d + 1] = buf[s + 1]; out[d + 2] = buf[s + 2];
      }
    }
  }
  fs.mkdirSync(path.dirname(file), { recursive: true });
  writePng(file, out, W, H);
  return path.relative(process.cwd(), file).split(path.sep).join("/");
}
function takesFrom(file) {
  const a = JSON.parse(fs.readFileSync(file, "utf8"));
  if (!Array.isArray(a.takes) || !a.takes.length) throw new Error(file + " has no takes");
  return a;
}
async function agentCommand() {
  const SHOTS = path.join(ROOT, "out", "sculpt", "preview");
  if (process.argv.includes("--state")) {
    const s = await tell("GET", "/api/state");
    delete s.mask;
    s.waiting = pending().map(f => ({ answer: f.replace(/\.json$/, ".answer.json"), request: JSON.parse(fs.readFileSync(f, "utf8")) }));
    if (!s.waiting.length) delete s.waiting;
    return console.log(JSON.stringify(s, null, 1));
  }
  const s = await tell("GET", "/api/state");
  if (process.argv.includes("--push")) {
    const a = takesFrom(argAfter("--push") || ""), r = await tell("POST", "/api/push", a);
    return console.log("shown in the page: " + r.takes + " version(s) of \"" + a.prompt + "\" for " + r.where + ". The person keeps one there, or none.");
  }
  // --preview [FILE]: the open object, or what each take in FILE would make of it, as pictures to look at
  const file = argAfter("--preview"), a = file ? takesFrom(file) : null, fresh = a && (a.new || !s.id);
  let doc = null, base = null, mask = null;
  if (!fresh) {
    if (!s.id) throw new Error("no object is open in the page");
    doc = await tell("GET", "/api/sculpt/" + s.id);
    base = Vox.replay(doc).grid;
    if (s.mask) mask = Vox.maskFrom(s.mask, base);
  }
  if (!a) return console.log(picture(path.join(SHOTS, "now.png"), base, mask) + "  the open object from four sides" + (mask ? ", the selection lit" : ""));
  a.takes.forEach((t, i) => {
    t = checkTake(t);
    const size = t.size || [48, 48, 48], d = fresh ? { w: size[0], h: size[1], count: size[2], changes: [] } : doc;
    const change = { id: "try", code: t.code }; if (mask) change.mask = s.mask;
    const r = Vox.replay(d, [change]), err = r.errors.find(e => e.id === "try");
    const what = err ? "FAILED: " + err.error : !r.grid.filled() ? "FAILED: it drew nothing" : !r.changed[r.changed.length - 1] ? "FAILED: it changed nothing inside the selection" :
      r.changed[r.changed.length - 1] + " voxels changed, box " + JSON.stringify(Vox.bounds(r.grid, null).min) + " to " + JSON.stringify(Vox.bounds(r.grid, null).max);
    console.log("take " + (i + 1) + ": " + what + (err ? "" : "\n  " + picture(path.join(SHOTS, "take" + (i + 1) + ".png"), r.grid, null)));
  });
}
if (["--state", "--push", "--preview"].some(f => process.argv.includes(f))) {
  // the rest of this file is read first: the commands use what is defined below
  setImmediate(() => agentCommand().then(() => process.exit(0), e => { console.error(String(e.message || e)); process.exit(1); }));
}
const SERVING = !["--state", "--push", "--preview"].some(f => process.argv.includes(f));

const okId = s => typeof s === "string" && /^[a-z0-9][a-z0-9-]{0,40}$/.test(s);
const core = () => fs.readFileSync(TEMPLATE, "utf8").split("\r").join("").split("//CORE-START")[1].split("//CORE-END")[0];

// ---- objects drawn in art pages --------------------------------------------------------------------------------------
// The same way tools/export.js loads a page: its renderer and its build functions, run here. These pages are the
// repository's own code.
function loadPage(file) {
  const html = fs.readFileSync(file, "utf8").split("\r").join("");
  if (!html.includes("//CORE-START") || !html.includes("var OBJECTS = [")) return null;
  const head = html.split("//CORE-START")[1].split("//CORE-END")[0], rest = html.split("//CORE-END")[1].split("var OBJECTS = [")[0];
  const objText = (html.split("var OBJECTS = [")[1] || "").split("\n];")[0];
  // the build functions sit between the renderer and the list; comments there are plain script
  return new Function(head + "\n" + rest.split("\n").filter(l => !/^\s*<\/?script/.test(l)).join("\n") + "\nreturn [" + objText + "\n];")();
}
function artPages() {
  const out = [];
  (function walk(dir) {
    for (const f of fs.readdirSync(dir, { withFileTypes: true })) {
      if (f.isDirectory()) { if (f.name !== "sculpts") walk(path.join(dir, f.name)); }
      else if (f.name.endsWith(".html")) out.push(path.join(dir, f.name));
    }
  })(ART);
  return out;
}
function artList() {
  const list = [];
  for (const file of artPages()) {
    let objects;
    try { objects = loadPage(file); } catch (e) { continue; }
    if (!objects) continue;
    // moving parts, frames and bob are not voxels of one box: those objects cannot be opened yet
    for (const o of objects) list.push({ page: path.relative(ROOT, file).split(path.sep).join("/"), id: o.id, name: o.name, size: [o.w, o.h, o.count] });
  }
  return list;
}
function artOpen(page, id) {
  const file = path.resolve(ROOT, page);
  if (!file.startsWith(ART + path.sep)) throw new Error("not an art page");
  const o = loadPage(file).find(o => o.id === id);
  if (!o) throw new Error("no object " + id + " in " + page);
  const sheet = o.build(o.paints[0]);
  if (sheet.frames || sheet.parts || sheet.bob) throw new Error(o.name + " has moving parts or frames: the sculptor cannot open those yet");
  // room to add to it: the box is the sheet with space round and above. Exporting takes the unused room away again.
  const g = new Vox.Grid(o.w + 2 * ROOM, o.h + 2 * ROOM, o.count + 3 * ROOM), d = sheet.data;
  for (let z = 0; z < o.count; z++) for (let y = 0; y < o.h; y++) for (let x = 0; x < o.w; x++) {
    const i = (y * o.w * o.count + z * o.w + x) * 4;
    if (d[i + 3]) g.rgb[g.at(x + ROOM, y + ROOM, z)] = Vox.pack([d[i], d[i + 1], d[i + 2]]);
  }
  (sheet.emissive || []).forEach(c => g.emissive.push(Vox.pack(c)));
  return { name: o.name, w: g.w, h: g.h, count: g.count, data: Vox.bake(g), from: page + ": " + id, solid: o.solid, sway: o.sway };
}

// ---- exporting -------------------------------------------------------------------------------------------------------
// A page of the kind tools/export.js reads, with the object's voxels written into its build function. It is the field's
// page with another list of objects, so it also opens in a browser as a turnable viewer.
function exportPage(doc, baked) {
  const html = fs.readFileSync(TEMPLATE, "utf8").split("\r").join("");
  const at = html.indexOf("var OBJECTS = ["), end = html.indexOf("\n];", at);
  const full = new Vox.Grid(doc.w, doc.h, doc.count);
  Vox.unbake(baked, full);
  const b = Vox.bounds(full, null);
  if (!b) throw new Error("the object is empty");
  // Empty room round the object is left out, the same on both sides so that it still turns about the same point.
  const mx = Math.min(b.min[0], full.w - 1 - b.max[0]), my = Math.min(b.min[1], full.h - 1 - b.max[1]);
  const g = new Vox.Grid(full.w - 2 * mx, full.h - 2 * my, b.max[2] + 1);
  for (let z = 0; z < g.count; z++) for (let y = 0; y < g.h; y++) for (let x = 0; x < g.w; x++) g.rgb[g.at(x, y, z)] = full.rgb[full.at(x + mx, y + my, z)];
  g.emissive = full.emissive;
  baked = Vox.bake(g);
  // the slice with the most voxels casts the shadow
  let wide = 0, most = -1;
  for (let z = 0; z < g.count; z++) { let n = 0; for (let i = z * g.w * g.h; i < (z + 1) * g.w * g.h; i++) if (g.rgb[i]) n++; if (n > most) { most = n; wide = z; } }
  const reach = Math.ceil(Math.sqrt(g.w * g.w + g.h * g.h)), view = Math.ceil((reach + g.count + 12) / 32) * 32;
  const pal = [], seen = {};
  for (let i = 0; i < g.rgb.length; i++) if (g.rgb[i] && !seen[g.rgb[i]]) { seen[g.rgb[i]] = 1; pal.push(Vox.unpack(g.rgb[i])); }
  const entry = {
    id: doc.id, name: doc.name, w: g.w, h: g.h, count: g.count, view: view, pos: [view / 2, Math.round(view / 2 + g.count / 2 + reach * 0.75 / 4)],
    maxSpacing: 1.5, shadowSlice: wide, sheetScale: 2, paintLabel: "Paint",
    note: "Made in the sculptor (tools/sculpt.js) from art/sculpts/" + doc.id + ".json. Change it there, not here."
  };
  if (doc.solid !== undefined) entry.solid = doc.solid;
  if (doc.sway !== undefined) entry.sway = doc.sway;
  const fields = Object.keys(entry).map(k => k + ": " + JSON.stringify(entry[k])).join(", ");
  const build = "function () {\n" +
    "      var S = makeSheet(" + g.w + ", " + g.h + ", " + g.count + "), P = " + JSON.stringify(baked.palette) + ", V = " + JSON.stringify(baked.voxels) + ";\n" +
    "      var B = \"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/\", b = [], v = 0, n = 0, i, p = 0, o = 0;\n" +
    "      for (i = 0; i < V.length; i++) { var k = B.indexOf(V[i]); if (k < 0) continue; v = v << 6 | k; n += 6; if (n >= 8) { n -= 8; b.push(v >> n & 255); } }\n" +
    "      function num() { var r = 0, m = 1; while (b[p] & 128) { r += (b[p++] & 127) * m; m *= 128; } return r + b[p++] * m; }\n" +
    "      while (p < b.length) {\n" +
    "        var len = num(), c = num();\n" +
    "        for (i = 0; i < len; i++, o++) if (c) { var h = parseInt(P[c - 1], 16); S.set(Math.floor(o / " + (g.w * g.h) + "), o % " + g.w + ", Math.floor(o / " + g.w + ") % " + g.h + ", [h >> 16, h >> 8 & 255, h & 255]); }\n" +
    "      }\n" +
    "      S.emissive = " + JSON.stringify(g.emissive.map(Vox.unpack)) + ";\n" +
    "      return S;\n    }";
  const paint = "{ name: \"As sculpted\", a: " + JSON.stringify(pal[0]) + ", b: " + JSON.stringify(pal[Math.min(1, pal.length - 1)]) + " }";
  return html.slice(0, at) + "var OBJECTS = [\n  {\n    " + fields + ",\n    build: " + build + ",\n    paints: [" + paint + "]\n  }" + html.slice(end);
}

// ---- asking an agent -------------------------------------------------------------------------------------------------
const jobs = {};   // request id -> { status, takes, error, via }

// Who can answer. A provider is offered when its key is set; a coding agent that watches the request files always is.
const PROVIDERS = {
  claude: { label: "Claude", key: "ANTHROPIC_API_KEY", model: process.env.SCULPT_MODEL || "claude-opus-5-5", call: callClaude },
  openai: { label: "OpenAI", key: "OPENAI_API_KEY", model: process.env.SCULPT_OPENAI_MODEL || "gpt-5.5", call: callOpenAI }
};
function agents() {
  const list = Object.keys(PROVIDERS).filter(id => process.env[PROVIDERS[id].key]).map(id => ({ id: id, label: PROVIDERS[id].label, via: "the " + PROVIDERS[id].label + " API (" + PROVIDERS[id].model + ")" }));
  list.push({ id: "files", label: "Coding agent", via: "a coding agent watching out/sculpt/requests" });
  return list;
}
// --provider NAME or SCULPT_PROVIDER chooses who is asked when the page does not say; otherwise the first with a key.
function chosen(id) {
  const list = agents();
  return list.find(a => a.id === id) || list.find(a => a.id === WANTED) || list[0];
}

const KINDS = { "image/png": "png", "image/jpeg": "jpg", "image/webp": "webp", "image/gif": "gif" };
// Pictures sent with a request as references: what it should look like, never what to do.
function pictures(list) {
  if (list === undefined) return [];
  if (!Array.isArray(list) || list.length > 4) throw new Error("at most 4 pictures");
  return list.map(p => {
    if (!p || !KINDS[p.type] || typeof p.data !== "string" || p.data.length > 7 << 20 || !/^[A-Za-z0-9+/]+=*$/.test(p.data)) throw new Error("a picture must be a PNG, JPEG, WebP or GIF under 5 MB");
    return { type: p.type, data: p.data };
  });
}

function ask(rid, request, who, images) {
  if (who.id !== "files") return askApi(rid, request, who, images);
  fs.mkdirSync(QUEUE, { recursive: true });
  const file = path.join(QUEUE, rid + ".json");
  // pictures become files beside the request, for the agent to open
  if (images.length) request.images = images.map((p, i) => {
    const name = rid + ".ref" + (i + 1) + "." + KINDS[p.type];
    fs.writeFileSync(path.join(QUEUE, name), Buffer.from(p.data, "base64"));
    return name;
  });
  fs.writeFileSync(file, JSON.stringify(Object.assign({ how: "tools/sculptor/AGENT.md says how to answer. Write " + rid + ".answer.json beside this file." }, request), null, 1));
  jobs[rid] = { status: "waiting", via: who.via, file: file };
  console.log("request " + rid + " waits for an agent: " + request.prompt);
}
function poll(rid) {
  const job = jobs[rid];
  if (!job) return { status: "error", error: "no such request" };
  if (job.status === "waiting" && job.file) {
    const answer = job.file.replace(/\.json$/, ".answer.json");
    if (fs.existsSync(answer)) {
      try {
        const a = JSON.parse(fs.readFileSync(answer, "utf8"));
        if (!Array.isArray(a.takes) || !a.takes.length) throw new Error("the answer has no takes");
        job.takes = a.takes.map(checkTake); job.status = "done";
      } catch (e) { job.status = "error"; job.error = "the answer could not be read: " + e.message; }
    }
  }
  return { status: job.status, takes: job.takes, error: job.error, via: job.via };
}
function checkTake(t) {
  if (!t || typeof t.code !== "string" || !t.code.trim()) throw new Error("a take has no code");
  const out = { note: String(t.note || "").slice(0, 200), code: t.code };
  if (Array.isArray(t.size) && t.size.length === 3 && t.size.every(n => Number.isInteger(n) && n >= 8 && n <= 96)) out.size = t.size;
  return out;
}

// One call a take, at the same time: three independent answers differ more than three asked for in one.
const ANGLES = ["", "Take another reading of the words than the obvious one.", "Go for a bolder silhouette than you first would."];
async function askApi(rid, request, who, images) {
  const job = jobs[rid] = { status: "waiting", via: who.via };
  const p = PROVIDERS[who.id], fresh = request.kind === "new";
  // every field is required: OpenAI's strict mode asks for that, and a new object needs its size anyway
  const schema = { type: "object", additionalProperties: false, required: fresh ? ["note", "code", "size"] : ["note", "code"],
    properties: Object.assign({ note: { type: "string" }, code: { type: "string" } }, fresh ? { size: { type: "array", items: { type: "integer" } } } : {}) };
  if (images.length) request.images = images.length + (images.length === 1 ? " picture is" : " pictures are") + " attached as a visual reference";
  const one = async n => {
    const text = JSON.stringify(Object.assign({}, request, { takes: 1 })) +
      "\n\nAnswer with one take as a JSON object: note, code" + (fresh ? ", size" : "") + ". " + ANGLES[n % ANGLES.length];
    return checkTake(JSON.parse(await p.call(p, text, images, schema)));
  };
  const done = await Promise.allSettled(Array.from({ length: request.takes }, (_, n) => one(n)));
  job.takes = done.filter(d => d.status === "fulfilled").map(d => d.value);
  if (job.takes.length) job.status = "done";
  else { job.status = "error"; job.error = String(done[0].reason && done[0].reason.message || done[0].reason); }
}
async function post(url, headers, body) {
  const res = await fetch(url, { method: "POST", headers: Object.assign({ "content-type": "application/json" }, headers), body: JSON.stringify(body), signal: AbortSignal.timeout(600000) });
  const msg = await res.json();
  if (!res.ok) throw new Error((msg.error && msg.error.message) || "the API answered " + res.status);
  return msg;
}
async function callClaude(p, text, images, schema) {
  const msg = await post("https://api.anthropic.com/v1/messages",
    { "x-api-key": process.env[p.key], "anthropic-version": "2026-10-21", "anthropic-beta": "server-side-fallback-2026-07-01" }, {
      model: p.model, max_tokens: 16000, system: BRIEF,
      output_config: { effort: "medium", format: { type: "json_schema", schema: schema } },
      fallbacks: "default",
      messages: [{ role: "user", content: images.map(i => ({ type: "image", source: { type: "base64", media_type: i.type, data: i.data } })).concat([{ type: "text", text: text }]) }]
    });
  if (msg.stop_reason === "refusal") throw new Error("the model declined this request");
  if (msg.stop_reason === "max_tokens") throw new Error("the answer was cut off");
  return (msg.content || []).filter(b => b.type === "text").map(b => b.text).join("");
}
async function callOpenAI(p, text, images, schema) {
  const msg = await post("https://api.openai.com/v1/chat/completions", { authorization: "Bearer " + process.env[p.key] }, {
    model: p.model, max_completion_tokens: 32000,
    response_format: { type: "json_schema", json_schema: { name: "take", strict: true, schema: schema } },
    messages: [{ role: "system", content: BRIEF },
      { role: "user", content: images.map(i => ({ type: "image_url", image_url: { url: "data:" + i.type + ";base64," + i.data } })).concat([{ type: "text", text: text }]) }]
  });
  const c = msg.choices && msg.choices[0];
  if (!c) throw new Error("the API sent no answer");
  if (c.message.refusal) throw new Error("the model declined this request");
  if (c.finish_reason === "length") throw new Error("the answer was cut off");
  return c.message.content || "";
}

// ---- an agent beside the page ------------------------------------------------------------------------------------------
// The page tells the server what is open and selected; an agent reads that, and pushes versions the page then shows.
let live = null, seen = 0, offer = null, offers = 0;
function state() {
  if (!live || Date.now() - seen > 5000) return { page: "not open: open http://127.0.0.1:" + PORT + " beside the chat" };
  return Object.assign({ page: "open" }, live);
}
function push(body) {
  if (typeof body.prompt !== "string" || !body.prompt.trim()) throw new Error("say in \"prompt\" what the person asked for: it becomes the line in the object's list of changes");
  if (!Array.isArray(body.takes) || !body.takes.length || body.takes.length > 4) throw new Error("give 1 to 4 takes");
  const s = state();
  if (s.page !== "open") throw new Error("the page is " + s.page);
  const fresh = !!body.new || !s.id, takes = body.takes.map(checkTake);
  if (fresh && takes.some(t => !t.size)) throw new Error("a new object needs \"size\": [w, h, count], each 8 to 96, in every take");
  if (body.for !== undefined && body.for !== s.rev) throw new Error("the object or the selection changed since you read it: read --state again");
  offer = { n: ++offers, prompt: body.prompt.trim().slice(0, 300), takes: takes, fresh: fresh };
  return { takes: takes.length, where: fresh ? "a new object" : s.selection ? "the selection (" + s.selection.label + ") of " + s.id : "all of " + s.id };
}

// ---- the server ------------------------------------------------------------------------------------------------------
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".md": "text/plain; charset=utf-8" };
function send(res, code, body, type) {
  const headers = { "content-type": type || "application/json", "cache-control": "no-store", "x-content-type-options": "nosniff" };
  // The page may only talk to this server. The worker that runs an agent's code (vox.js) may talk to nothing.
  headers["content-security-policy"] = type && type.startsWith("text/javascript")
    ? "default-src 'none'; script-src 'self' 'unsafe-eval'" : "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; worker-src 'self'";
  res.writeHead(code, headers);
  res.end(typeof body === "string" || Buffer.isBuffer(body) ? body : JSON.stringify(body));
}
function read(req) {
  return new Promise((ok, no) => {
    const parts = []; let n = 0;
    req.on("data", d => { n += d.length; if (n > 32 << 20) { no(new Error("too large")); req.destroy(); } else parts.push(d); });
    req.on("end", () => { try { ok(JSON.parse(Buffer.concat(parts).toString("utf8") || "{}")); } catch (e) { no(e); } });
    req.on("error", no);
  });
}

const server = http.createServer(async (req, res) => {
  try {
    // Only this machine's own page may call: another site open in the browser must not be able to write files here.
    const host = req.headers.host || "", origin = req.headers.origin;
    const mine = ["127.0.0.1:" + PORT, "localhost:" + PORT];
    if (!mine.includes(host) || (origin && !mine.map(h => "http://" + h).includes(origin))) return send(res, 403, { error: "not from this page" });
    const url = new URL(req.url, "http://" + host), p = url.pathname;
    if (req.method !== "GET" && (req.headers["content-type"] || "").split(";")[0] !== "application/json") return send(res, 415, { error: "send JSON" });

    if (p === "/api/list" && req.method === "GET") {
      const saved = fs.existsSync(SAVED) ? fs.readdirSync(SAVED).filter(f => f.endsWith(".json")).map(f => {
        const d = JSON.parse(fs.readFileSync(path.join(SAVED, f), "utf8"));
        return { id: d.id, name: d.name, changes: (d.changes || []).length };
      }) : [];
      return send(res, 200, { saved: saved, art: artList(), agents: agents().map(a => ({ id: a.id, label: a.label })), agent: chosen().id });
    }
    if (p === "/api/art" && req.method === "GET") return send(res, 200, artOpen(url.searchParams.get("page") || "", url.searchParams.get("id") || ""));
    let m = p.match(/^\/api\/sculpt\/([^/]+)$/);
    if (m) {
      if (!okId(m[1])) return send(res, 400, { error: "a name is lower-case letters, digits and dashes" });
      const file = path.join(SAVED, m[1] + ".json");
      if (req.method === "GET") return fs.existsSync(file) ? send(res, 200, fs.readFileSync(file)) : send(res, 404, { error: "no such object" });
      if (req.method === "PUT") {
        const doc = await read(req);
        if (doc.id !== m[1] || !Array.isArray(doc.changes)) return send(res, 400, { error: "not an object" });
        fs.mkdirSync(SAVED, { recursive: true });
        fs.writeFileSync(file, JSON.stringify(doc, null, 1));
        return send(res, 200, { saved: "art/sculpts/" + m[1] + ".json" });
      }
    }
    m = p.match(/^\/api\/export\/([^/]+)$/);
    if (m && req.method === "POST") {
      if (!okId(m[1])) return send(res, 400, { error: "a name is lower-case letters, digits and dashes" });
      const body = await read(req);
      if (!body.doc || body.doc.id !== m[1] || !body.baked) return send(res, 400, { error: "not an object" });
      fs.mkdirSync(SAVED, { recursive: true });
      fs.writeFileSync(path.join(SAVED, m[1] + ".html"), exportPage(body.doc, body.baked));
      return send(res, 200, { page: "art/sculpts/" + m[1] + ".html",
        command: "node tools/export.js --out examples/NAME/assets --over assets art/sculpts/" + m[1] + ".html" });
    }
    if (p === "/api/state" && req.method === "POST") { live = await read(req); seen = Date.now(); return send(res, 200, { ok: true }); }
    if (p === "/api/state" && req.method === "GET") return send(res, 200, state());
    if (p === "/api/push" && req.method === "POST") {
      try { return send(res, 200, push(await read(req))); } catch (e) { return send(res, 409, { error: e.message }); }
    }
    // the page asks every second: that is also how the server knows the page is open
    if (p === "/api/offer" && req.method === "GET") {
      seen = Date.now();
      const after = url.searchParams.get("after");
      return send(res, 200, { n: offers, offer: after !== null && offer && offer.n > +after ? offer : null });
    }
    if (p === "/api/ask" && req.method === "POST") {
      const request = await read(req);
      if (typeof request.prompt !== "string" || !request.prompt.trim() || !["new", "change"].includes(request.kind)) return send(res, 400, { error: "not a request" });
      request.takes = Math.max(1, Math.min(4, request.takes | 0 || 3));
      const rid = Date.now().toString(36) + "-" + Math.floor(Math.random() * 1e6).toString(36);
      let images;
      try { images = pictures(request.images); } catch (e) { return send(res, 400, { error: e.message }); }
      const who = chosen(request.provider);
      delete request.images; delete request.provider;
      ask(rid, request, who, images);
      return send(res, 200, { id: rid, via: jobs[rid].via });
    }
    m = p.match(/^\/api\/ask\/([a-z0-9-]+)$/);
    if (m && req.method === "GET") return send(res, 200, poll(m[1]));

    if (req.method !== "GET") return send(res, 405, { error: "no" });
    if (p === "/core.js") {
      return send(res, 200, "window.Core = (function () {\n" + core() + "\nreturn { set: function (w, h, c, v) { W = w; H = h; COUNT = c; VIEW = v; }," +
        " lightStack: lightStack, outlineStack: outlineStack };\n})();\n", TYPES[".js"]);
    }
    const name = p === "/" ? "index.html" : p.slice(1);
    if (!/^[a-z0-9.-]+$/i.test(name) || !TYPES[path.extname(name)]) return send(res, 404, "not found", "text/plain");
    const file = path.join(PAGE, name);
    if (!fs.existsSync(file)) return send(res, 404, "not found", "text/plain");
    send(res, 200, fs.readFileSync(file), TYPES[path.extname(name)]);
  } catch (e) {
    send(res, 500, { error: String(e && e.message || e) });
  }
});
if (SERVING) server.listen(PORT, "127.0.0.1", () => {
  console.log("sculptor: http://127.0.0.1:" + PORT);
  console.log("requests go to " + chosen().via + (agents().length > 1 ? ". The page can also ask: " + agents().filter(a => a.id !== chosen().id).map(a => a.label).join(", ") : " (tools/sculptor/AGENT.md says how to answer)"));
});
