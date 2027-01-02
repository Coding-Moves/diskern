import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, test } from "node:test";
import { fileURLToPath } from "node:url";
import React, { act } from "react";
import { createRoot } from "react-dom/client";
import { JSDOM } from "jsdom";
import { createServer } from "vite";

const PATH = "C:\\Users\\me\\.cache\\a b\\ünïcode — file.bin";

let server;
let CopyPathButton;
let QuarantineSection;
let dom;
let root;
let writes;
let writeText;
let hadClipboard;

before(async () => {
  server = await createServer({
    root: fileURLToPath(new URL("../../", import.meta.url)),
    configFile: false,
    server: { middlewareMode: true, hmr: false, ws: false, watch: null },
    optimizeDeps: { noDiscovery: true },
  });
  ({ default: CopyPathButton } = await server.ssrLoadModule("/src/components/CopyPathButton.jsx"));
  ({ default: QuarantineSection } = await server.ssrLoadModule("/src/components/QuarantineSection.jsx"));
});

after(async () => { await server?.close(); });

beforeEach(() => {
  dom = new JSDOM("<!doctype html><div id='root'></div>");
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  writes = [];
  writeText = async () => {};
  hadClipboard = Object.getOwnPropertyDescriptor(navigator, "clipboard");
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText: (text) => { writes.push(text); return writeText(text); } },
  });
  root = createRoot(document.getElementById("root"));
});

afterEach(async () => {
  await act(async () => root.unmount());
  dom.window.close();
  if (hadClipboard) Object.defineProperty(navigator, "clipboard", hadClipboard);
  else delete navigator.clipboard;
  delete globalThis.window;
  delete globalThis.document;
  delete globalThis.IS_REACT_ACT_ENVIRONMENT;
});

async function mount() {
  await act(async () => root.render(React.createElement(CopyPathButton, { path: PATH })));
}

const button = () => document.querySelector(".copy-btn");
const status = () => document.querySelector('.copy-path [role="status"]');
const click = () => act(async () => button().click());

test("one click copies the exact path and says Copied for 1.5 seconds", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  await mount();
  assert.equal(button().textContent, "Copy path");
  assert.equal(status().textContent, "");

  await click();
  assert.deepEqual(writes, [PATH]);
  assert.equal(button().textContent, "Copied");
  assert.equal(status().textContent, "Path copied");
  assert.equal(status().className, "sr-only", "success must not add visible text to the row");

  await act(async () => t.mock.timers.tick(1499));
  assert.equal(button().textContent, "Copied");
  await act(async () => t.mock.timers.tick(1));
  assert.equal(button().textContent, "Copy path");
  assert.equal(status().textContent, "");
});

test("a second click starts the 1.5 seconds again", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  await mount();
  await click();
  await act(async () => t.mock.timers.tick(1000));
  await click();
  await act(async () => t.mock.timers.tick(1000));
  assert.equal(button().textContent, "Copied");
  await act(async () => t.mock.timers.tick(500));
  assert.equal(button().textContent, "Copy path");
});

test("a refused clipboard shows a note beside the button, and a retry clears it", async () => {
  await mount();
  writeText = async () => { throw new Error("denied"); };
  await click();
  assert.equal(button().textContent, "Copy path");
  assert.match(status().textContent, /Couldn't copy/);
  assert.equal(status().className, "copy-failed");

  writeText = async () => {};
  await click();
  assert.equal(button().textContent, "Copied");
  assert.doesNotMatch(status().textContent, /Couldn't copy/);
});

test("a webview without a clipboard gets the same note", async () => {
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: undefined });
  await mount();
  await click();
  assert.match(status().textContent, /Couldn't copy/);
});

test("unmounting clears the timer, also when the clipboard answers late", async (t) => {
  const started = t.mock.method(globalThis, "setTimeout");
  const cleared = t.mock.method(globalThis, "clearTimeout");
  const copiedTimers = () => started.mock.calls.filter((call) => call.arguments[1] === 1500);
  await mount();
  await click();
  assert.equal(copiedTimers().length, 1);
  await act(async () => root.render(null));
  const timer = copiedTimers()[0].result;
  assert.ok(cleared.mock.calls.some((call) => call.arguments[0] === timer));

  let answer;
  writeText = () => new Promise((resolve) => { answer = resolve; });
  await mount();
  await click();
  await act(async () => root.render(null));
  await act(async () => answer());
  assert.equal(copiedTimers().length, 1, "a late answer must not start a timer");
});

test("a quarantine row copies the original path, not the quarantined one", async () => {
  const record = { original: PATH, quarantined_to: "/quarantine/item-0", at_epoch: 1_700_000_000 };
  window.__TAURI_INTERNALS__ = { invoke: async () => [record] };
  await act(async () => root.render(React.createElement(QuarantineSection, {
    quarantineDir: "/quarantine",
    refreshKey: 0,
    onRestored() {},
  })));
  await click();
  assert.deepEqual(writes, [PATH]);
});
