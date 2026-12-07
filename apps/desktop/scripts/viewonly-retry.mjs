import { chromium } from 'playwright-core';
import { execSync } from 'node:child_process';
import fs from 'node:fs';
fs.mkdirSync('shots/e2e', { recursive: true });

const cursor = () =>
  execSync(
    'powershell -NoProfile -Command "Add-Type -AssemblyName System.Windows.Forms; $p=[System.Windows.Forms.Cursor]::Position; Write-Output ($p.X.ToString()+\',\'+$p.Y.ToString())"',
  )
    .toString()
    .trim();

async function attach(port) {
  const b = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
  const pages = b.contexts().flatMap((c) => c.pages());
  const page = pages.find((p) => p.url().includes('localhost:5173')) ?? pages[0];
  page.on('pageerror', (e) => console.log(`[${port}] pageerror`, e.message));
  return page;
}

const host = await attach(9222);
const controller = await attach(9223);

// onboarding host
await host.waitForSelector('input[placeholder="例如：林间工作站"]', { timeout: 20000 });
await host.fill('input[placeholder="例如：林间工作站"]', '演示主机');
await host.getByRole('button', { name: '继续', exact: true }).click();
await host.waitForSelector('input[placeholder="至少 8 位"]', { timeout: 10000 });
await host.fill('input[placeholder="至少 8 位"]', 'test12345');
await host.fill('input[placeholder="再次输入"]', 'test12345');
await host.getByRole('button', { name: '继续', exact: true }).click();
await host.waitForSelector('text=一切就绪', { timeout: 10000 });
await host.getByRole('button', { name: '开始使用', exact: true }).click();
await host.waitForSelector('text=连接另一台设备', { timeout: 20000 });

// onboarding controller without listening
await controller.waitForSelector('input[placeholder="例如：林间工作站"]', { timeout: 20000 });
await controller.fill('input[placeholder="例如：林间工作站"]', '演示控制端');
await controller.getByRole('button', { name: '继续', exact: true }).click();
await controller.waitForSelector('input[placeholder="至少 8 位"]', { timeout: 10000 });
await controller.locator('button:has-text("暂时跳过")').click();
await controller.waitForSelector('text=连接另一台设备', { timeout: 20000 });

// connect
await controller.fill('input[placeholder^="设备码，或"]', '127.0.0.1:21118');
await controller.getByRole('button', { name: '连接', exact: true }).first().click();
await controller.waitForSelector('[role="dialog"]', { timeout: 25000 });
await controller.waitForTimeout(500);
await controller.fill('input[placeholder="输入密码"]', 'test12345');
await controller.locator('[role="dialog"]').getByRole('button', { name: '连接', exact: true }).click();

// host downgrades to view-only
await host.waitForSelector('[role="dialog"]', { timeout: 25000 });
await host.waitForTimeout(500);
await host.locator('[role="dialog"]').getByRole('button', { name: /仅查看/ }).first().click();
await host.waitForTimeout(200);
await host.locator('[role="dialog"]').getByRole('button', { name: '允许查看', exact: true }).click();
await controller.waitForSelector('canvas', { timeout: 30000 });
await controller.waitForTimeout(1500);
console.log('host-only view banner:', (await controller.evaluate(() => document.body.innerText)).includes('主机仅允许查看'));
await controller.screenshot({ path: 'shots/e2e/viewonly-banner.png' });

// request control -> reconnect
await controller.getByRole('button', { name: '重新请求控制', exact: true }).click();
await controller.waitForSelector('[role="dialog"]', { timeout: 30000 });
await controller.waitForTimeout(700);
console.log('password prompt after re-request:', (await controller.evaluate(() => document.body.innerText)).includes('连接到 演示主机'));
await controller.fill('input[placeholder="输入密码"]', 'test12345');
await controller.locator('[role="dialog"]').getByRole('button', { name: '连接', exact: true }).click();
await host.waitForSelector('[role="dialog"]', { timeout: 30000 });
await host.waitForTimeout(600);
await host.screenshot({ path: 'shots/e2e/control-request-2.png' });
await host.locator('[role="dialog"]').getByRole('button', { name: '允许控制', exact: true }).last().click();
await controller.waitForSelector('canvas', { timeout: 30000 });
await controller.waitForTimeout(2000);
console.log('controlling now:', (await controller.evaluate(() => document.body.innerText)).includes('控制中'));
await controller.screenshot({ path: 'shots/e2e/viewonly-recovered.png' });

// mouse injection check
const box = await controller.locator('canvas').boundingBox();
const before = cursor();
await controller.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.3, { steps: 8 });
await controller.waitForTimeout(800);
const after = cursor();
console.log('cursor before', before, 'after', after, after !== before ? 'MOVED' : 'UNCHANGED');

await controller.locator('button[title="结束会话"]').first().click();
await controller.waitForSelector('[role="dialog"]', { timeout: 10000 });
await controller.locator('[role="dialog"]').getByRole('button', { name: '结束会话', exact: true }).click();
await controller.waitForTimeout(1200);
console.log('done');
process.exit(0);
