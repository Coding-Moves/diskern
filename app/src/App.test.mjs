import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const jsx = readFileSync(new URL("./App.jsx", import.meta.url), "utf8");
const header = jsx.slice(jsx.indexOf("<header>"), jsx.indexOf("</header>"));
assert.ok(header.length > 0, "App.jsx must render a <header>");

test("the app subscribes to provisional scan preview events", () => {
  assert.match(jsx, /listen\("scan-preview"/);
  assert.match(jsx, /setPreviewReport\(\(prev\) =>/);
  assert.match(jsx, /byPath\.set\(finding\.entry\.path, finding\)/);
  assert.match(jsx, /duplicate_sets:\s*\[\]/);
});

test("preview findings are not actionable until the final report arrives", () => {
  assert.match(jsx, /actionsDisabled=\{showingPreview\}/);
  assert.match(jsx, /Preview only/);
  assert.match(jsx, /Final safety checks and actions unlock/);
});

test("App imports the shared BrandMark component", () => {
  assert.match(jsx, /import BrandMark from "\.\/BrandMark\.jsx";/);
});

test("the header pairs the brand mark with the wordmark", () => {
  assert.match(
    header,
    /<BrandMark\s+className="header-mark"\s*\/>/,
    "the header reuses the same mark component, not a copy of the SVG"
  );
  assert.match(header, /<h1>Diskern<\/h1>/);
  assert.ok(
    header.indexOf("<BrandMark") < header.indexOf("<h1>"),
    "the mark leads the wordmark in the brand row"
  );
});

test("the app subscribes to the shared update status store", () => {
  const app = jsx.slice(jsx.indexOf("export default function App"));
  assert.match(
    app,
    /useSyncExternalStore\(\s*subscribeUpdateStatus,\s*getUpdateStatus\s*\)/,
    "the checker runs outside React — App must read its status from the store"
  );
  assert.match(app, /<UpdateStatus\s+status=\{updateStatus\}/s);
});

test("every findings category is capped at the issue's suggested page", () => {
  assert.match(jsx, /const FINDINGS_CAP = 100;/);
  assert.match(
    jsx,
    /<CappedList[^>]*className="findings"[^>]*items=\{catItems\}[^>]*cap=\{FINDINGS_CAP\}/s,
    "category blocks must render finding rows through the cap"
  );
});

test("duplicate sets and their paths are capped too", () => {
  assert.match(jsx, /const DUP_SETS_CAP = 100;/);
  assert.match(jsx, /const DUP_PATHS_CAP = 25;/);
  assert.match(
    jsx,
    /<CappedList[^>]*items=\{sets\}[^>]*cap=\{DUP_SETS_CAP\}/s,
    "the duplicates panel must cap the number of sets it mounts"
  );
  assert.match(
    jsx,
    /<CappedList[^>]*items=\{set\.paths\}[^>]*cap=\{DUP_PATHS_CAP\}/s,
    "a set with many paths must not render them all at once"
  );
});

test("capped lists retain the findings and duplicate-path styling hooks", () => {
  assert.match(jsx, /className="findings"/);
  assert.match(jsx, /className="dup-paths"/);
});

test("finding rows display a category badge", () => {
  assert.match(
    jsx,
    /<span className="category-badge">\s*\{CATEGORY_LABEL\[f\.category\] \?\? f\.category\}\s*<\/span>/,
    "each finding row should show a readable category badge"
  );
});

test("finding and duplicate rows offer Copy path for their exact path", () => {
  const row = jsx.slice(jsx.indexOf("function FindingRow"), jsx.indexOf("function CategorySection"));
  const copy = /<CopyPathButton path=\{f\.entry\.path\} \/>/;
  // Each verdict branch of the row: preview, no action, and action.
  assert.match(row, new RegExp(`preview-only">\\s*Preview only\\s*${copy.source}`));
  assert.match(row, new RegExp(`!ACTIONABLE_VERDICTS\\.has\\(f\\.verdict\\) && \\(\\s*<span className="row-action copy-only">\\s*${copy.source}`));
  assert.match(row, new RegExp(`phase === "idle" && ${copy.source}`));
  assert.match(jsx, /<span className="dup-path">\{p\}<\/span>\s*<CopyPathButton path=\{p\} \/>/);
});

const liveRegion = /<p\s+className="sr-only"\s+aria-live="polite"[^>]*>([\s\S]*?)<\/p>/.exec(
  jsx
);

test("one live region is mounted persistently, before the report branches", () => {
  assert.ok(liveRegion, "a visually-hidden polite live region must exist");
  const regionIndex = jsx.indexOf('aria-live="polite"');
  assert.ok(
    regionIndex > jsx.indexOf("<main") &&
      regionIndex < jsx.indexOf("{!displayedReport && ("),
    "the region mounts outside the conditional report branches — a region " +
      "inside ScanningIndicator mounts already populated and is swapped out " +
      "by the first preview, so the first phase would never be announced"
  );
});

test("phase transitions announce politely, without the count ticks", () => {
  assert.match(liveRegion[1], /liveProgress\.phase\b/, "the region announces the scan phase");
  assert.doesNotMatch(
    liveRegion[1],
    /files_seen|bytes_seen|filesSeen|bytesSeen/,
    "the ~150ms file/byte ticks must stay out of the announced text"
  );
  assert.match(
    liveRegion[0],
    /aria-atomic="true"/,
    "announce the whole phrase, not a diff of it"
  );
});

test("the region is empty while idle and announces cancelling", () => {
  assert.match(
    liveRegion[1],
    /scanning\s*\?[\s\S]*:\s*""/,
    "nothing to announce when no scan is running"
  );
  assert.match(
    liveRegion[1],
    /cancelling\s*\?\s*"Stopping the scan/,
    "pressing Cancel should announce that the scan is stopping"
  );
});

test("shows a compact top-categories summary above the detailed results", () => {
  assert.match(jsx, /function TopCategoriesSummary/);
  assert.match(jsx, /className="top-categories-summary"/);
  assert.match(jsx, /<h3 className="top-categories-title">Top categories<\/h3>/);
  assert.match(jsx, /className="top-categories-list"/);
  assert.match(jsx, /className="top-category-row"/);
  assert.match(jsx, /<TopCategoriesSummary items=\{visibleFindings\} \/>/);

  // Verifies TopCategoriesSummary is mounted above DuplicatesSection and CategorySection
  const summaryIdx = jsx.indexOf("<TopCategoriesSummary");
  const duplicatesIdx = jsx.indexOf("<DuplicatesSection");
  const categorySectionIdx = jsx.indexOf("<CategorySection");
  assert.ok(summaryIdx > 0, "TopCategoriesSummary must be rendered in App");
  assert.ok(summaryIdx < duplicatesIdx, "TopCategoriesSummary must render above DuplicatesSection");
  assert.ok(summaryIdx < categorySectionIdx, "TopCategoriesSummary must render above CategorySection");
});

test("export report is offered only for completed authoritative reports, never previews", () => {
  assert.match(
    jsx,
    /const canExportReport = Boolean\(report && !scanning\);/,
    "previewReport or an active scan must never enable report export"
  );
  assert.match(jsx, /invoke\("export_report",\s*\{\s*destination\s*\}\)/);
  assert.match(jsx, /defaultPath:\s*"diskern-report\.json"/);
  assert.match(jsx, /Couldn't export report:/);
});

test("completed scans support rescanning the current folder and filtering findings", () => {
  assert.match(jsx, /Rescan folder/);
  assert.match(jsx, /aria-label="Filter findings and duplicates"/);
  assert.match(jsx, /dupHashed=\{liveProgress\.dup_hashed\}/);
  assert.match(jsx, /dupTotal=\{liveProgress\.dup_total\}/);
  assert.match(
    jsx,
    /filterActive=\{Boolean\(normalizedFilter\)\}/,
    "active search filters should auto-expand matching verdict and duplicate sections"
  );
});

test("scan errors and settled scans clear provisional previews and guard late IPC events", () => {
  assert.match(jsx, /const scanInFlightRef = useRef\(false\);/);
  assert.match(jsx, /if \(!folder \|\| scanInFlightRef\.current\) return;/);
  assert.match(jsx, /let scanActive = true;/);
  assert.match(jsx, /if \(!scanActive\) return;/);
  assert.match(
    jsx,
    /catch\s*\(e\)\s*\{\s*scanActive = false;\s*setPreviewReport\(null\);\s*setError\(String\(e\)\);/s,
    "a failed scan must clear any provisional preview rows so Preview while scanning never stays stranded"
  );
  assert.match(
    jsx,
    /formatFilterSummary\(/,
    "filter badge should summarize both findings and duplicate-set matches accurately"
  );
});


