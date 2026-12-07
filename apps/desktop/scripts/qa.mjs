import { chromium } from 'playwright-core';
import fs from 'node:fs';

const base = 'http://127.0.0.1:5173';
const out = process.argv[2] || 'shots';
const only = process.argv[3];
fs.mkdirSync(out, { recursive: true });

const browser = await chromium.launch({
  executablePath: 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  headless: true,
});
const page = await browser.newPage({
  viewport: { width: 1440, height: 900 },
  deviceScaleFactor: 1,
  colorScheme: 'light',
});
page.on('console', (msg) => {
  if (msg.type() === 'error') console.log('[console error]', msg.text());
});
page.on('pageerror', (err) => console.log('[page error]', err.message));

const shots = [
  { name: 'home-light', url: '/', wait: 1100 },
  { name: 'home-dark', url: '/?theme=dark', wait: 1300 },
  { name: 'devices', url: '/?page=devices', wait: 1000 },
  { name: 'devices-dark', url: '/?page=devices&theme=dark', wait: 1000 },
  { name: 'history', url: '/?page=history', wait: 900 },
  { name: 'settings-appearance', url: '/?page=settings', wait: 900 },
  { name: 'settings-security', url: '/?page=settings&section=security', wait: 900 },
  { name: 'settings-network', url: '/?page=settings&section=network', wait: 900 },
  { name: 'settings-network-dark', url: '/?page=settings&section=network&theme=dark', wait: 1000 },
  { name: 'settings-about', url: '/?page=settings&section=about', wait: 900 },
  { name: 'onboarding', url: '/?preview=onboarding', wait: 900 },
  { name: 'connecting', url: '/?preview=connecting', wait: 1400 },
  { name: 'password', url: '/?preview=password', wait: 1500 },
  { name: 'hostauth', url: '/?preview=hostauth', wait: 1200 },
  { name: 'session', url: '/?preview=session', wait: 4200 },
];

for (const s of shots) {
  if (only && s.name !== only) continue;
  await page.goto(base + s.url, { waitUntil: 'networkidle' });
  await page.waitForTimeout(s.wait);
  const file = `${out}/${s.name}.png`;
  await page.screenshot({ path: file });
  console.log('shot', file);
}

await browser.close();
