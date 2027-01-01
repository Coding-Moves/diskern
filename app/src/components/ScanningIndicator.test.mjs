import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const scan = readFileSync(new URL("./ScanningIndicator.jsx", import.meta.url), "utf8");

test("the scan panel keeps the same props contract", () => {
  assert.match(
    scan,
    /function ScanningIndicator\(\{\s*filesSeen,\s*bytesSeen,\s*phase,\s*dupHashed = 0,\s*dupTotal = 0,\s*onCancel,\s*cancelling,?\s*\}\)/s,
    "filesSeen / bytesSeen / phase / onCancel / cancelling must keep working with optional dupHashed and dupTotal defaults"
  );
});

test("the scan panel carries the shared brand mark", () => {
  assert.match(
    scan,
    /<BrandMark\s+className="scan-mark"\s*\/>/,
    "the shield glyph lives in BrandMark — one source, reused everywhere"
  );
});

test("the copy says plainly that scanning changes nothing", () => {
  assert.match(scan, /Scanning safely… nothing is being changed/);
});

test("the live counters still render from the same props", () => {
  assert.match(scan, /\{filesSeen\.toLocaleString\(\)\} files found/);
  assert.match(
    scan,
    /bytesSeen > 0 && <> · \{humanBytes\(bytesSeen\)\} so far<\/>/,
    "the byte counter still goes through humanBytes"
  );
});

test("the panel owns no live region — that lives in App", () => {
  // Polite regions announce content changes, not initial content, and this
  // component mounts already populated (and is swapped out when the first
  // preview arrives). The persistent, initially-empty region therefore
  // lives in App.jsx, outside the report branches — see App.test.mjs.
  assert.doesNotMatch(scan, /aria-live/, "the live region moved to App.jsx");
});

test("cancelling gets its own calm state", () => {
  assert.match(
    scan,
    /cancelling \? " cancelling" : ""/,
    "the panel needs a cancelling modifier class"
  );
  assert.match(
    scan,
    /nothing has been changed/,
    "the cancelling copy should confirm nothing was touched"
  );
});

test("cancel still works the same way", () => {
  assert.match(scan, /onClick=\{onCancel\}/);
  assert.match(scan, /disabled=\{cancelling\}/);
  assert.match(scan, /cancelling \? "Stopping…" : "Cancel scan"/);
});

test("duplicate candidate hashing renders candidate counts and a scaleX bar when total is known", () => {
  assert.match(scan, /phase === "Checking duplicate candidates" && dupTotal > 0/);
  assert.match(scan, /className="progress-dup-count"/);
  assert.match(scan, /candidates hashed/);
  assert.match(scan, /className="progress-fill-determinate"/);
  assert.match(scan, /scaleX\(\$\{dupRatio\}\)/);
});
