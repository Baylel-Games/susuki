// node --test tools/test-discovery.js  (no game build, browser or external requests)
const { before, after, test } = require("node:test");
const assert = require("node:assert/strict");
const { once } = require("node:events");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const server = require("./serve-web.js");
const origin = "https://susuki.baylel.games";
const pages = ["/", "/docs/", "/docs/cli/", "/guides/test-a-pixel-art-game/"];

before(async () => {
  require("./build-docs.js");
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
});
after(() => server.close());

async function get(path, type = "text/html", status = 200) {
  const res = await fetch("http://127.0.0.1:" + server.address().port + path, { redirect: "manual" });
  assert.equal(res.status, status, path);
  if (status === 308) return res.headers.get("location");
  assert.equal(res.headers.get("content-type")?.split(";")[0], type, path);
  return res.text();
}

for (const path of pages) {
  test(path + " has crawlable HTML and a canonical URL", async () => {
    const html = await get(path);
    assert.match(html, /<title>[^<]*Susuki[^<]*<\/title>/i);
    assert.match(html, /<h1\b[^>]*>[\s\S]*?<\/h1>/i);
    assert.match(html, /<meta\b(?=[^>]*name=["']description["'])[^>]*content=["'][^"']+/i);
    const links = html.match(/<link\b[^>]*rel=["']canonical["'][^>]*>/gi) || [];
    assert.equal(links.length, 1);
    assert.equal(links[0].match(/href=["']([^"']+)/i)?.[1], origin + path);
    const scripts = html.matchAll(/<script\b[^>]*type=["']application\/ld\+json["'][^>]*>([\s\S]*?)<\/script>/gi);
    const data = Array.from(scripts, match => JSON.parse(match[1]));
    assert.ok(data.some(item => item["@context"] && (item["@type"] || item["@graph"])), "missing structured data");
  });
}

test("crawler files list the public pages", async () => {
  const robots = await get("/robots.txt", "text/plain");
  assert.match(robots, /^User-agent: \*\r?\nAllow: \/\r?$/m);
  assert.ok(robots.split(/\r?\n/).includes("Sitemap: " + origin + "/sitemap.xml"));
  const sitemap = await get("/sitemap.xml", "application/xml");
  const llms = await get("/llms.txt", "text/plain");
  for (const path of pages) {
    const url = origin + path;
    assert.ok(sitemap.includes("<loc>" + url + "</loc>"), "sitemap missing " + url);
    assert.ok(llms.includes("(" + url + ")"), "llms.txt missing " + url);
  }
});

test("the public skill index installs the same files as the GitHub skill", async () => {
  const base = "/.well-known/agent-skills/";
  const { skills } = JSON.parse(await get(base + "index.json", "application/json"));
  const skill = skills.find(s => s.name === "susuki-game-dev");
  assert.ok(skill?.description);
  assert.deepEqual(skill.files, ["SKILL.md", "agents/openai.yaml"]);
  const prefix = base + skill.name + "/";
  for (const file of skill.files) {
    const source = readFileSync(path.join(__dirname, "..", "skills", skill.name, file), "utf8");
    const type = file.endsWith(".md") ? "text/markdown" : "application/yaml";
    assert.equal(await get(prefix + file, type), source);
    if (file === "SKILL.md") assert.ok(source.includes("description: " + skill.description));
  }
  assert.ok((await get("/docs/")).includes('href="' + prefix + 'SKILL.md"'));
  assert.ok((await get("/llms.txt", "text/plain")).includes(origin + prefix + "SKILL.md"));
});

test("release links and WebAssembly setup match the checkout", async () => {
  const source = file => readFileSync(path.join(__dirname, "..", file), "utf8");
  const version = source("Cargo.toml").match(/^version = "([^"]+)"/m)[1];
  const bindgen = source("Cargo.lock").match(/name = "wasm-bindgen"\r?\nversion = "([^"]+)"/)[1];
  const home = await get("/");
  assert.ok(home.includes("/releases/tag/v" + version + '"'));
  assert.ok(home.includes("/releases/latest"));
  assert.ok((await get("/docs/")).includes("wasm-bindgen-cli --version " + bindgen + " --locked"));
});

test("all four pages are reachable from the homepage without running JavaScript", async () => {
  const home = await get("/");
  for (const route of pages) {
    assert.ok(home.includes('href="' + route + '"'), route);
    const html = await get(route);
    for (const [, ref] of html.matchAll(/href="#([^"]+)"/g)) {
      assert.ok(html.includes('id="' + ref + '"'), route + "#" + ref);
    }
    assert.ok(html.includes("/blob/main/AGENTS.md"));
  }
  for (const time of ["noon", "night"]) {
    const file = "/guides/test-a-pixel-art-game/field-" + time + ".png";
    assert.ok(home.includes('src="' + file + '"'));
    assert.ok((await get(file, "image/png")).length > 0);
  }
});

test("directory redirects preserve queries and existing demo URLs still work", async () => {
  for (const path of pages.slice(1)) {
    const query = "?a=two%20words&b=3";
    assert.equal(await get(path.slice(0, -1) + query, null, 308), path + query);
  }
  assert.match(await get("/play.html?game=field"), /<canvas\b/);
  assert.equal(await get("/lab"), await get("/lab.html"));
});

test("missing URLs serve the error page with HTTP 404", async () => {
  const error = await get("/404.html");
  assert.notEqual(error, await get("/"));
  for (const path of ["/missing-page", "/docs/missing/?q=field"]) {
    assert.equal(await get(path, "text/html", 404), error);
  }
});
