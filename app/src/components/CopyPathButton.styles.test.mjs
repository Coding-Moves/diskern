import assert from "node:assert/strict";
import { test } from "node:test";
import { css } from "../../test-support/styles.mjs";

test("Copy path → Copied keeps the button's width", () => {
  const sizer = /\.copy-btn::after\s*\{([^}]*)\}/.exec(css);
  assert.ok(sizer, "the longer label must keep holding the width");
  assert.match(sizer[1], /content\s*:\s*"Copy path"/);
  assert.match(sizer[1], /(?:^|[;\s])height\s*:\s*0\b/, "without making the button taller");
  assert.match(sizer[1], /visibility\s*:\s*hidden/);
  assert.match(css, /\.copy-btn\s*\{[^}]*white-space\s*:\s*nowrap/s);
});

test("the copy-failed note does not push the row's own action", () => {
  const note = /\.row-action\s+\.copy-failed\s*\{([^}]*)\}/.exec(css);
  assert.ok(note);
  const width = /(?:^|[;\s])width\s*:\s*([\d.]+rem)/.exec(note[1]);
  assert.ok(width);
  assert.match(note[1], new RegExp(`margin-left\\s*:\\s*-${width[1].replace(".", "\\.")}`));
});

test("the hidden status text stays inside a collapsed section", () => {
  // .sr-only is absolute: without a positioned parent it escapes the
  // section's overflow clip and adds empty scroll space to the page.
  assert.match(css, /\.copy-path\s*\{[^}]*position\s*:\s*relative/s);
});

test("the copy button keeps the shared keyboard focus ring", () => {
  assert.doesNotMatch(css, /\.copy-btn[^{]*:focus(?!-visible)/);
  assert.doesNotMatch(css, /\.copy-btn[^{]*\{[^}]*outline\s*:/s);
});
