// Run against the static build. See docs/site.md for browser setup.
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const catalog = fs.readFileSync('crates/bbui_site/src/catalog.rs', 'utf8');
const routes = new Map([...catalog.matchAll(/^\s*\("([^"]*)",\s*"([^"]+)",/gm)]
  .map(([, path, title]) => [path, title]));
assert(routes.size >= 30);
const capture = process.argv.includes('--capture');

async function test(browser) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 880 } });
  const errors = [];
  let downloads = 0;
  page.on('request', r => { if (/\.wasm(\.gz)?$/.test(r.url())) downloads++; });
  page.on('pageerror', e => errors.push(e.message));
  page.on('dialog', async d => { errors.push(d.message()); await d.dismiss(); });
  page.on('console', m => {
    if (m.type() === 'error' || /ERROR|Invalid ShaderModule|Validation Error/.test(m.text()))
      errors.push(m.text().slice(0, 300));
  });
  const wait = ms => page.waitForTimeout(ms);
  async function check(path) {
    await page.waitForFunction(title => document.title === title, routes.get(path) + ' · BBUI',
      { timeout: 30000 }).catch(() => assert.fail(path + ' failed ' + errors.join('\n')));
    await wait(260);
    assert.deepEqual(errors, [], path + ' ' + errors.join('\n'));
    console.log(await page.title());
  }
  async function go(path) {
    await page.evaluate(path => location.hash = '/' + path, path);
    await check(path);
  }
  const shot = name => page.screenshot({ path: 'docs/visuals/site/' + name + '.png' });
  let frame = 0;
  async function record(count) {
    for (let i = 0; i < count; i++) {
      const start = Date.now();
      await page.screenshot({ path: 'target/site-frames/' + String(frame++).padStart(4, '0') + '.png' });
      await wait(Math.max(0, 125 - (Date.now() - start)));
    }
  }
  await page.goto(process.env.SITE_URL || 'http://127.0.0.1:8166/#/');
  await check('');
  assert.equal(await page.locator('canvas').count(), 1);
  assert.equal(await page.locator('body > :not(canvas, script)').count(), 0);
  if (capture) {
    await record(26);
    await shot('home');
    for (const [route, count] of [['eva', 17], ['lcars', 12], ['ornament', 28]]) {
      await go(route);
      await record(count);
      await shot(route);
    }
    await go('');
  }
  await page.mouse.click(70, 165);
  await check('getting-started');
  if (capture) await shot('guide');
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.mouse.click(1099, 296);
  await page.waitForFunction(async () => (await navigator.clipboard.readText()).includes('[dependencies]'));
  await page.keyboard.press('PageDown');
  await wait(300);
  await page.goBack();
  await check('');
  await page.keyboard.press('Control+k');
  await wait(250);
  await page.keyboard.type('button', {delay: 80});
  await wait(250);
  await page.keyboard.press('Enter');
  await check('buttons');
  for (const path of routes.keys()) await go(path);
  await go('');
  await page.mouse.click(1260, 35);
  await page.waitForFunction(() => localStorage.getItem('bbui-light') === 'true');
  await page.setViewportSize({ width: 390, height: 844 });
  await wait(2800);
  if (capture) await shot('mobile');
  await page.mouse.click(38, 30);
  await wait(350);
  await page.mouse.click(70, 165);
  await check('getting-started');
  assert.equal(downloads, 1);
}
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME_BIN || '/usr/bin/google-chrome',
    headless: !process.env.DISPLAY,
    args: ['--enable-unsafe-webgpu', '--enable-features=Vulkan', '--ignore-gpu-blocklist', '--disable-dev-shm-usage']
  });
  try { await test(browser); } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
