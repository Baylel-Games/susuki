// Fetch the next compressed piece while inflating the current one. Only the
// metadata needs a complete JS buffer. Pixel chunks go into their final WASM arrays.
export async function loadPrepared(manifest, Loader, progress = () => {}) {
  const base = new URL(manifest, document.baseURI);
  const controller = new AbortController();
  async function get(url, cache = "default") {
    const response = await fetch(url, {cache, signal:controller.signal});
    if (!response.ok) throw new Error("Failed to load " + url.pathname + " (" + response.status + ")");
    return response;
  }
  if (!globalThis.DecompressionStream) throw new Error("This build needs a browser with gzip decompression.");
  const {format, parts} = await (await get(base, "no-cache")).json();
  if (format !== 1 || !Array.isArray(parts) || parts.length < 4 ||
      parts.some(({file, length, stream}, i) =>
        !/^[\w-]+\.[a-f0-9]{20}\.bin$/.test(file) ||
        !Number.isSafeInteger(length) || length < 1 || length > (i ? 16 : 64) * 1024 * 1024 ||
        !(i ? [0,1,2].includes(stream) : stream === -1))) {
    throw new Error("Invalid Susuki asset manifest");
  }
  const total = parts.reduce((sum, p) => sum + p.length, 0);
  let done = 0, loader;
  const read = part => get(new URL(part.file, base));
  try {
    let response = await read(parts[0]);
    for (let i = 0; i < parts.length; i++) {
      const part = parts[i];
      const next = parts[i + 1] && read(parts[i + 1]).catch(error => ({error}));
      const reader = response.body.pipeThrough(new DecompressionStream("gzip")).getReader();
      const index = i === 0 ? new Uint8Array(part.length) : null;
      let at = 0;
      for (;;) {
        const step = await reader.read();
        if (step.done) break;
        const chunk = step.value;
        if (at + chunk.length > part.length) throw new Error("Oversized asset part");
        if (index) index.set(chunk, at);
        else loader.append(part.stream, chunk);
        at += chunk.length;
        done += chunk.length;
        progress(done / total);
      }
      if (at !== part.length) throw new Error("Incomplete asset part");
      if (index) loader = new Loader(index);
      response = await next;
      if (response?.error) throw response.error;
    }
    return loader;
  } catch (error) {
    controller.abort();
    loader?.free();
    throw error;
  }
}
