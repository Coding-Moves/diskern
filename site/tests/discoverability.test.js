import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const indexHtml = readFileSync(new URL('../index.html', import.meta.url), 'utf8')
const robots = readFileSync(new URL('../public/robots.txt', import.meta.url), 'utf8')
const sitemap = readFileSync(new URL('../public/sitemap.xml', import.meta.url), 'utf8')

const SITE_URL = 'https://coding-moves.github.io/diskern/'

test('the download site has one canonical public URL and matching social metadata', () => {
  assert.match(indexHtml, new RegExp(`<link rel="canonical" href="${SITE_URL}" />`))
  assert.match(indexHtml, new RegExp(`<meta property="og:url" content="${SITE_URL}" />`))
  assert.match(indexHtml, /<meta property="og:type" content="website" \/>/)
  assert.match(indexHtml, /<meta name="twitter:card" content="summary" \/>/)
})

test('visible product facts back the software structured data', () => {
  assert.match(indexHtml, /"@type": "SoftwareApplication"/)
  assert.match(indexHtml, /"operatingSystem": "Windows, Linux"/)
  assert.match(indexHtml, /"codeRepository": "https:\/\/github\.com\/Coding-Moves\/diskern"/)
  assert.doesNotMatch(indexHtml, /aggregateRating|reviewCount|ratingValue/)
})

test('robots and sitemap expose only the public site routes', () => {
  assert.match(robots, new RegExp(`Sitemap: ${SITE_URL}sitemap\\.xml`))
  assert.match(sitemap, new RegExp(`<loc>${SITE_URL}</loc>`))
  assert.match(sitemap, new RegExp(`<loc>${SITE_URL}support</loc>`))
  assert.doesNotMatch(sitemap, /latest-release\.json|404\.html/)
})
