// Captures full-page screenshots of every app screen into ./screenshots.
// Requires the dev server at http://localhost:3000 (pnpm dev).
import { chromium } from '@playwright/test';

const BASE = process.env.BASE_URL ?? 'http://localhost:3000';
const OUT = new URL('../screenshots/', import.meta.url).pathname;

const screens = [
  ['dashboard', '/'],
  ['create', '/create'],
  ['settings', '/settings'],
  ['about', '/about'],
  ['tournament-swiss', '/tournament?id=sw-001'],
  ['tournament-single-elim', '/tournament?id=se-001'],
  ['participants', '/participants?id=sw-001'],
  ['matches', '/matches?id=sw-001'],
  ['standings', '/standings?id=sw-001'],
  ['bracket', '/bracket?id=se-001'],
  ['match-detail', '/match?id=sw-m01'],
  ['projector', '/projector?id=sw-001'],
];

const browser = await chromium.launch();
const page = await browser.newPage({
  viewport: { width: 1440, height: 900 },
  deviceScaleFactor: 2,
});

for (const [index, [name, path]] of screens.entries()) {
  const file = `${String(index + 1).padStart(2, '0')}-${name}.png`;
  await page.goto(`${BASE}${path}`, { waitUntil: 'networkidle' });
  await page.waitForTimeout(1800); // data loading + hydration settle
  await page.screenshot({ path: `${OUT}${file}`, fullPage: true });
  console.log(`captured ${file}`);
}

await browser.close();
console.log(`done — ${screens.length} screenshots in ${OUT}`);
