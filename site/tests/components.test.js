import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const downloadsJsx = readFileSync(
  new URL('../src/components/Downloads.jsx', import.meta.url),
  'utf8'
)
const howItWorksJsx = readFileSync(
  new URL('../src/components/HowItWorks.jsx', import.meta.url),
  'utf8'
)
const trustSafetyJsx = readFileSync(
  new URL('../src/components/TrustSafety.jsx', import.meta.url),
  'utf8'
)
const siteCss = readFileSync(
  new URL('../src/styles/index.css', import.meta.url),
  'utf8'
)

test('HowItWorks describes manifest-backed reversible quarantine rather than OS trash', () => {
  assert.match(howItWorksJsx, /Reversible quarantine/)
  assert.match(howItWorksJsx, /manifest-backed quarantine/)
  assert.doesNotMatch(howItWorksJsx, /trash\/recycle bin/i)
})

test('TrustSafety covers read-only scans, review, reversible quarantine, and rule-based verdicts', () => {
  assert.match(trustSafetyJsx, /title:\s*'Scan'/)
  assert.match(trustSafetyJsx, /title:\s*'Review'/)
  assert.match(trustSafetyJsx, /title:\s*'Quarantine'/)
  assert.match(trustSafetyJsx, /Safety verdicts come from explicit, auditable rules/)
})

test('Downloads renders interactive download feedback and first-run guidance', () => {
  assert.match(downloadsJsx, /Starting download…/)
  assert.match(downloadsJsx, /Download started/)
  assert.match(downloadsJsx, /docs\/FIRST-RUN\.md/)
  assert.match(downloadsJsx, /download-progress-bar/)
  assert.match(
    downloadsJsx,
    /<div className="download-live-region" role="status" aria-live="polite">/,
    'download confirmation mounts inside a persistent polite live region'
  )
  assert.match(siteCss, /@media\s*\(\s*prefers-reduced-motion\s*:\s*reduce\s*\)/)
})
