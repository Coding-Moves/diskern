import assert from "node:assert/strict";
import { test } from "node:test";
import {
  filterDuplicateSets,
  filterFindings,
  normalizeFilterQuery,
} from "./filter.js";

const LABELS = {
  build_artifact: "Build artifacts",
  browser_cache: "Browser cache",
};

const FINDINGS = [
  {
    entry: { path: "/work/app/node_modules/vite/index.js", size: 4096 },
    category: "build_artifact",
    verdict: "review",
    reasons: ["matched rule node-modules: Node dependencies"],
  },
  {
    entry: { path: "/home/dev/.cache/google-chrome/Default/Cache/data_1", size: 8192 },
    category: "browser_cache",
    verdict: "safe",
    reasons: ["matched rule chrome-cache: Chromium HTTP cache"],
  },
];

test("empty or whitespace queries return the original references untouched", () => {
  assert.equal(normalizeFilterQuery("   "), "");
  assert.equal(filterFindings(FINDINGS, "   ", LABELS), FINDINGS);
});

test("filterFindings matches path, category label, verdict, and rule reasons case-insensitively", () => {
  assert.equal(filterFindings(FINDINGS, "NODE_MODULES", LABELS).length, 1);
  assert.equal(filterFindings(FINDINGS, "browser cache", LABELS).length, 1);
  assert.equal(filterFindings(FINDINGS, "SAFE", LABELS).length, 1);
  assert.equal(filterFindings(FINDINGS, "chromium http", LABELS).length, 1);
  assert.equal(filterFindings(FINDINGS, "nonexistent-token", LABELS).length, 0);
});

test("filterDuplicateSets keeps sets where any path or hash matches", () => {
  const sets = [
    {
      hash: "abc123def",
      size: 1024,
      wasted: 1024,
      paths: ["/downloads/archive.zip", "/backup/archive-copy.zip"],
    },
    {
      hash: "999888777",
      size: 512,
      wasted: 512,
      paths: ["/tmp/notes.txt", "/tmp/notes-2.txt"],
    },
  ];

  assert.equal(filterDuplicateSets(sets, ""), sets);
  assert.equal(filterDuplicateSets(sets, "BACKUP").length, 1);
  assert.equal(filterDuplicateSets(sets, "999888").length, 1);
  assert.equal(filterDuplicateSets(sets, "missing").length, 0);
});
