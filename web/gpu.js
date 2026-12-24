// Can this browser draw the games? Having WebGPU is not enough: Chrome on Linux has it but offers no graphics card
// unless flags are on, and so does any browser with hardware acceleration switched off.
// `gpuProblem()` gives "" when all is well, otherwise a sentence or two for the person looking at the page.
export async function gpuProblem() {
  if (!navigator.gpu) {
    return "This browser does not have WebGPU, which the demos need. Try a current Chrome or Edge, or a Safari or Firefox that has WebGPU.";
  }
  let adapter = null;
  try {
    adapter = await navigator.gpu.requestAdapter({ powerPreference: "high-performance" });
  } catch (e) {
    console.warn(e);
  }
  if (adapter) return "";
  const agent = navigator.userAgent, start = "This browser has WebGPU but offers no graphics card for it, so the demos cannot start. ";
  if (/Linux/.test(agent) && !/Android/.test(agent) && /Chrome\//.test(agent)) {
    return start + "On Linux, Chrome does this with many cards, AMD among them. Enable chrome://flags/#enable-unsafe-webgpu and chrome://flags/#enable-vulkan, then restart the browser. These flags are experimental and may not work with every card.";
  }
  return start + "Check that hardware acceleration is on in the browser's settings and that the graphics driver is up to date, then restart the browser.";
}

// Calls `fail` with what stops a program while it starts, also when that happens after its loading has returned: a
// Rust panic in an async task reaches the page only as an "error" event. Gives a function to call once it runs.
export function watchStart(fail) {
  const on = (e) => {
    const what = e.reason ?? e.error ?? e.message;
    // the window library leaves its start by throwing on purpose
    if (what && !String(what).includes("Using exceptions for control flow")) fail(what);
  };
  addEventListener("error", on);
  addEventListener("unhandledrejection", on);
  return () => removeEventListener("error", on);   // failed promises are still told: a download may fail later
}
