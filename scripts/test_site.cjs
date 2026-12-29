// Run against the static build. See docs/site.md for browser setup.
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const catalog = fs.readFileSync('crates/bbui_site/src/catalog.rs', 'utf8');
const routes = new Map([...catalog.matchAll(/^\s*\("([^"]*)",\s*"([^"]+)",/gm)]
  .map(([, path, title]) => [path, title]));
assert(routes.size >= 30);
const documents = process.argv.includes('--documents');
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
      await page.screenshot({ path: (documents ? 'target/document-frames/' : 'target/site-frames/') + String(frame++).padStart(4, '0') + '.png' });
      await wait(Math.max(0, 125 - (Date.now() - start)));
    }
  }
  await page.goto(process.env.SITE_URL || 'http://127.0.0.1:8166/#/');
  await check('');
  assert.equal(await page.locator('canvas').count(), 1);
  assert.equal(await page.locator('body > :not(canvas, script)').count(), 0);
  if (process.argv.includes('--defaults')) {
    const dir = 'target/defaults';
    fs.mkdirSync(dir, {recursive:true});
    await page.context().grantPermissions(['clipboard-read','clipboard-write']);
    let index = 0;
    async function captureFrame(name, duration = 125) {
      await wait(120);
      const png = await page.screenshot();
      fs.writeFileSync(dir + '/' + String(index++).padStart(3,'0') + '-' + duration + '.png', png);
      if (name) fs.writeFileSync(dir + '/' + name + '.png', png);
      assert.deepEqual(errors, []);
    }
    await go('buttons');
    await captureFrame('buttons', 1100);
    for (let n=0;n<3;n++) {
      await page.mouse.move(310,285);
      await page.mouse.down();
      await captureFrame();
      await page.mouse.up();
      await captureFrame(null,300);
    }
    await page.mouse.move(30,50);
    await go('assistant');
    await captureFrame('assistant',1050);
    await page.mouse.click(1030,416);
    await page.waitForFunction(async () => (await navigator.clipboard.readText()).includes('WidgetNode::button("Save")'));
    await captureFrame(null,950);
    await wait(1750);
    await page.mouse.click(1260,35);
    await page.waitForFunction(() => localStorage.getItem('bbui-light') === 'true');
    await page.mouse.move(30,50);
    await wait(450);
    await captureFrame('light',1350);
    await go('markdown');
    await captureFrame('markdown',1100);
    await go('assistant');
    for (const width of [1250,1140,980,800,768,660,570,500,460,420,390,350,320]) {
      await page.setViewportSize({width,height:844});
      await wait(220);
      await captureFrame('width-' + width, [768,390,320].includes(width) ? 1000 : 160);
    }
    assert.equal(downloads,1);
    return;
  }
  if (documents) {
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
    const click = async (x, y) => {
      await page.mouse.move(x, y);
      await record(2);
      await page.mouse.down();
      await record(1);
      await page.mouse.up();
      await wait(300);
    };
    await go('markdown');
    await record(7);
    await click(300, 403);
    await click(300, 403);
    await shot('markdown');
    await record(6);
    await click(870, 217);
    await check('assistant');
    await shot('assistant');
    await record(9);
    await click(1030, 416);
    assert.match(await page.evaluate(() => navigator.clipboard.readText()), /WidgetNode::button\("Save"\)/);
    await record(5);
    await click(476, 517);
    await check('markdown');
    await record(4);
    await click(1260, 235);
    assert.equal(new URL(page.url()).hash, '#/markdown/select-and-copy');
    await page.mouse.move(275, 221);
    await page.mouse.down();
    await wait(120);
    for (const x of [360, 455, 540, 635, 755]) {
      await page.mouse.move(x, 221);
      await record(1);
    }
    await page.mouse.up();
    await wait(150);
    await page.keyboard.press('Control+c');
    await page.waitForFunction(async () => (await navigator.clipboard.readText()).includes('original text available'), null, {timeout:3000});
    await shot('selection');
    await record(8);
    await page.keyboard.press('Control+k');
    await wait(300);
    for (const c of 'markdown') {
      await page.keyboard.type(c);
      await wait(100);
      await record(1);
    }
    // Markdown, Widget basics, Assistant.
    await page.keyboard.press('ArrowDown');
    await wait(150);
    await page.keyboard.press('ArrowDown');
    await wait(350);
    await shot('document-search');
    await record(6);
    await page.keyboard.press('Enter');
    await check('assistant');
    await record(7);
    await go('markdown');
    await page.setViewportSize({width:390,height:844});
    await wait(650);
    await shot('document-mobile');
    await page.mouse.click(30, 30);
    await wait(500);
    await shot('drawer');
    assert.equal(downloads, 1);
    console.log('Document tour frames', frame);
    return;
  }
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
