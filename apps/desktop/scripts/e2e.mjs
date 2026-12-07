import { chromium } from 'playwright-core';
import fs from 'node:fs';

fs.mkdirSync('shots/e2e', { recursive: true });

async function attach(port) {
  const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
  const pages = browser.contexts().flatMap((c) => c.pages());
  const page = pages.find((p) => p.url().includes('localhost:5173')) ?? pages[0];
  page.on('console', (msg) => {
    if (msg.type() === 'error') console.log(`[${port} console]`, msg.text());
  });
  page.on('pageerror', (err) => console.log(`[${port} pageerror]`, err.message));
  return { browser, page };
}

async function shot(page, name) {
  await page.screenshot({ path: `shots/e2e/${name}.png` });
  console.log('shot', name);
}

const host = await attach(9222);
const controller = await attach(9223);

// ---- reset both webviews so the embedded app loads the dev URL
for (const { page } of [host, controller]) {
  if (!page.url().includes('localhost:5173')) {
    await page.goto('http://localhost:5173/', { waitUntil: 'domcontentloaded' });
  }
  await page.waitForTimeout(1200);
}

// ---- host onboarding
await host.page.waitForSelector('input[placeholder="例如：林间工作站"]', { timeout: 20000 });
await host.page.fill('input[placeholder="例如：林间工作站"]', '书房主机');
await host.page.getByRole('button', { name: '继续', exact: true }).click();
await host.page.waitForSelector('input[placeholder="至少 8 位"]', { timeout: 10000 });
await host.page.fill('input[placeholder="至少 8 位"]', 'test12345');
await host.page.fill('input[placeholder="再次输入"]', 'test12345');
await host.page.getByRole('button', { name: '继续', exact: true }).click();
await host.page.waitForSelector('text=一切就绪', { timeout: 10000 });
await shot(host.page, 'host-onboarding-ready');
await host.page.getByRole('button', { name: '开始使用', exact: true }).click();
await host.page.waitForSelector('text=连接另一台设备', { timeout: 20000 });
await host.page.waitForTimeout(900);
await shot(host.page, 'host-home');
console.log('HOST HOME:', (await host.page.evaluate(() => document.body.innerText)).slice(0, 500));

// ---- controller onboarding (skip password so it does not listen)
await controller.page.waitForSelector('input[placeholder="例如：林间工作站"]', { timeout: 20000 });
await controller.page.fill('input[placeholder="例如：林间工作站"]', '测试控制端');
await controller.page.getByRole('button', { name: '继续', exact: true }).click();
await controller.page.waitForSelector('input[placeholder="至少 8 位"]', { timeout: 10000 });
await controller.page.locator('button:has-text("暂时跳过")').click();
await controller.page.waitForSelector('text=连接另一台设备', { timeout: 20000 });
await controller.page.waitForTimeout(900);
await shot(controller.page, 'controller-home');
console.log('CTRL HOME:', (await controller.page.evaluate(() => document.body.innerText)).slice(0, 400));

// ---- connect to the host by address
await controller.page.fill('input[placeholder^="设备码，或"]', '127.0.0.1:21118');
await controller.page.getByRole('button', { name: '连接', exact: true }).first().click();
await controller.page.waitForSelector('[role="dialog"]', { timeout: 20000 });
await shot(controller.page, 'controller-password');
await controller.page.fill('input[placeholder="输入密码"]', 'test12345');
await controller.page.locator('[role="dialog"]').getByRole('button', { name: '连接', exact: true }).click();

// ---- host approval (the SAS dialog should appear)
await host.page.waitForSelector('[role="dialog"]', { timeout: 20000 });
await shot(host.page, 'host-auth-request');
const allow = host.page.locator('[role="dialog"]').getByRole('button', { name: '允许控制', exact: true });
await allow.last().click();
console.log('host approved');

// ---- session should come up on the controller
await controller.page.waitForSelector('canvas', { timeout: 30000 });
await controller.page.waitForTimeout(3500);
const video = await controller.page.evaluate(() => {
  const canvas = document.querySelector('canvas');
  if (!canvas) return null;
  return { width: canvas.width, height: canvas.height, cssW: canvas.clientWidth, cssH: canvas.clientHeight };
});
console.log('VIDEO CANVAS', video);
console.log('SESSION TEXT:', (await controller.page.evaluate(() => document.body.innerText)).slice(0, 500));
await shot(controller.page, 'controller-session');

// ---- open stats panel
const statsButton = controller.page.locator('button[title="连接详情"]');
if (await statsButton.count()) {
  await statsButton.first().click();
  await controller.page.waitForTimeout(700);
  await shot(controller.page, 'controller-stats');
}

// ---- disconnect
await controller.page.locator('button[title="结束会话"]').first().click();
await controller.page.waitForSelector('[role="dialog"]', { timeout: 10000 });
await controller.page.locator('[role="dialog"]').getByRole('button', { name: '结束会话', exact: true }).click();
await controller.page.waitForSelector('text=连接另一台设备', { timeout: 20000 });
await controller.page.waitForTimeout(1200);
await shot(controller.page, 'controller-after-disconnect');

// ---- host history
await host.page.getByRole('button', { name: '记录', exact: true }).click();
await host.page.waitForTimeout(1200);
await shot(host.page, 'host-history');

console.log('E2E DONE');
process.exit(0);
