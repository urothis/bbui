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
  const visual = process.argv.includes('--desktop') || process.argv.includes('--phone');
  const screen = process.argv.includes('--phone') ? {width:390,height:844} : {width:1920,height:1080};
  const page = await browser.newPage(visual
    ? {viewport:screen, reducedMotion:'reduce', isMobile:screen.width===390, hasTouch:screen.width===390}
    : process.argv.includes('--playground') || process.argv.includes('--touch')
    ? { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true }
    : { viewport: { width: 1400, height: 880 } });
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
  // On a software adapter multiple pointer samples may arrive in one Bevy
  // update. Let the app consume the press before advancing the drag.
  const painted = () => page.evaluate(() => new Promise(resolve =>
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
  async function beginDrag(x,y) {
    await page.mouse.move(x,y);
    await painted();
    await page.mouse.down();
    await painted();
  }
  // Resolve the actual clipboard value in the polling read. Under software
  // rendering the browser may deliver several input frames before the write.
  async function copiedText() {
    // The 10,000-row copy needs at least 20 BBUI updates (512 rows
    // per chunk), and software WebGPU can run at only a few fps.
    const deadline = Date.now() + 30000;
    do {
      await wait(100);
      const value = await page.evaluate(() => navigator.clipboard.readText());
      if (value) return value;
    } while (Date.now() < deadline);
    assert.fail('BBUI did not write a nonempty selection to the clipboard. ' + errors.join('\n'));
  }
  async function check(path) {
    await page.waitForFunction(title => document.title === title, routes.get(path) + ' · BBUI',
      { timeout: visual ? 120000 : 30000 }).catch(() => assert.fail(path + ' failed ' + errors.join('\n')));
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
  if (visual) {
    // Compare low-resolution ink coverage across the article, excluding navigation.
    // Area averages tolerate small font rasterization and GPU differences.
    const baseline = 'scripts/site-visuals-' + screen.width + '.json';
    const update = process.argv.includes('--update');
    const expected = update ? {} : JSON.parse(fs.readFileSync(baseline, 'utf8'));
    const dir = 'target/site-visuals/';
    fs.mkdirSync(dir, {recursive:true});
    const differences = [];
    const sampler = await browser.newPage();
    for (const route of routes.keys()) {
      if (route) await go(route);
      await painted();
      await painted();
      if (route === 'ornament' || route === 'performance') await wait(900);
      const file = screen.width + '-' + (route || 'home') + '.png';
      // SwiftShader can spend over a minute draining full-resolution ornament frames.
      const png = await page.screenshot({path:dir+file, timeout:180000});
      const sample = await sampler.evaluate(async data => {
        const image = new Image();
        image.src = 'data:image/png;base64,' + data;
        await image.decode();
        const canvas = document.createElement('canvas');
        const w = canvas.width = image.width;
        const h = canvas.height = image.height;
        const ctx = canvas.getContext('2d');
        ctx.drawImage(image,0,0);
        const pixels = ctx.getImageData(0,0,w,h).data;
        const left = w > 1000 ? 240 : 12;
        const tiles = Array(8*16).fill(0);
        for (let y=80;y<h;y++) for(let x=left;x<w-left;x++) {
          const cell = Math.floor((y-80)*16/(h-80))*8 + Math.floor((x-left)*8/(w-2*left));
          tiles[cell] += Math.min(180,Math.max(0,pixels[(y*w+x)*4+1]-19));
        }
        return tiles.map(v=>Math.round(v*128/((w-2*left)*(h-80))));
      },png.toString('base64'));
      assert(sample.some(v=>v>6), file + ' has no visible content');
      if (update) expected[route] = sample;
      else {
        assert.equal(expected[route]?.length, sample.length, file + ' needs a baseline');
        const delta = sample.reduce((sum,v,i)=>sum+Math.abs(v-expected[route][i]),0);
        if (delta > Math.max(95, sample.reduce((a,b)=>a+b,0)*0.23)) differences.push(file);
      }
      assert.deepEqual(errors, []);
    }
    await sampler.close();
    if (update) fs.writeFileSync(baseline,JSON.stringify(expected,null,0)+'\n');
    assert.deepEqual(differences, [], 'Review visual changes in '+dir+' '+differences.join(', '));
    assert.equal(downloads,1);
    return;
  }
  if (process.argv.includes('--touch')) {
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
    const cdp = await page.context().newCDPSession(page);
    const finger = (type, x, y) => cdp.send('Input.dispatchTouchEvent', {
      type, touchPoints: y === undefined ? [] : [{x,y}]
    });
    await go('markdown');
    await finger('touchStart', 271, 203);
    await wait(850);
    await painted();
    await finger('touchEnd');
    await painted();
    assert.equal(new URL(page.url()).hash, '#/markdown');
    await page.touchscreen.tap(250,152);
    assert.equal(await copiedText(), 'Assistant');
    await page.evaluate(() => navigator.clipboard.writeText(''));
    await finger('touchStart',315,219);
    await painted();
    await finger('touchMove',350,238);
    await painted();
    await finger('touchEnd');
    await painted();
    await page.touchscreen.tap(250,152);
    assert.match(await copiedText(), /^Assistant uses the same renderer/);

    // Measure actual content displacement from screenshots, independent of
    // browser device speed. Only compare the static article below the header.
    const sampler = await browser.newPage();
    const sample = async () => sampler.evaluate(async data => {
      const image = new Image();
      image.src = 'data:image/png;base64,' + data;
      await image.decode();
      const canvas = document.createElement('canvas');
      canvas.width = image.width;
      canvas.height = image.height;
      const ctx = canvas.getContext('2d');
      ctx.drawImage(image,0,0);
      const pixels = ctx.getImageData(0,0,canvas.width,canvas.height).data;
      const rows = [];
      for (let y=80; y<image.height; y++) {
        let ink = 0;
        for (let x=16; x<image.width-16; x++) ink += pixels[(y*image.width+x)*4+1];
        rows.push(ink);
      }
      return rows;
    }, (await page.screenshot()).toString('base64'));
    async function swipe(route, reducedMotion) {
      await page.emulateMedia({reducedMotion});
      await go(route);
      await painted();
      const before = await sample();
      await finger('touchStart',310,665);
      await painted();
      for (let i=1; i<4; ++i) {
        await finger('touchMove',310,665-50*i);
        await wait(55);
      }
      // Queue release with the last movement. Waiting for the GPU to
      // acknowledge that frame can turn a flick into a deliberate hold.
      await Promise.all([finger('touchMove',310,465), finger('touchEnd')]);
      await wait(1550);
      const after = await sample();
      const score = d => after.slice(0,220).reduce((sum,v,i)=>sum+Math.abs(v-before[i+d]),0);
      let best = 0;
      for (let d=1; d<=540; ++d) if (score(d)<score(best)) best=d;
      console.log(route, reducedMotion, 'drag 200 px, total travel', best);
      return best;
    }
    assert.ok(await swipe('buttons','no-preference')>210);
    assert.ok(Math.abs(await swipe('getting-started','reduce')-200)<=2);
    await sampler.close();
    assert.equal(downloads,1);
    assert.deepEqual(errors,[]);
    return;
  }
  if (process.argv.includes('--playground')) {
    await page.context().grantPermissions(['clipboard-read','clipboard-write']);
    await go('buttons');
    async function tap(x, y) {
      await painted();
      await page.touchscreen.tap(x, y);
      await painted();
    }
    async function snippet() {
      await page.evaluate(() => navigator.clipboard.writeText(''));
      await tap(317, 592);
      return copiedText();
    }
    await tap(78, 322); // Open the inline editor.
    await tap(280, 223);
    await tap(234, 261); // Edit the label alongside the increment.
    await page.keyboard.press('Control+a', {delay: 100});
    await painted();
    await page.keyboard.type('Grow', {delay: 110});
    await tap(247, 490); // Disable only the example button.
    const edited = await snippet();
    assert.match(edited, /"Grow", 1[2-5]/);
    assert.match(edited, /with_enabled\(false\)/);
    await tap(140, 169);
    const restored = await snippet();
    assert.match(restored, /"Add", 1\)/);
    assert.match(restored, /with_enabled\(true\)/);
    // Find the homepage editor by a property absent from its title.
    await go('feature-inventory');
    await tap(90,206);
    await page.keyboard.type('smoothing', {delay:110});
    await tap(186,370);
    await check('');
    assert.match(new URL(page.url()).hash, /\?example=signal$/);
    assert.equal(downloads, 1);
    assert.deepEqual(errors, []);
    return;
  }
  if (process.argv.includes('--anchors')) {
    const dir = 'target/anchors';
    const durations = [];
    fs.mkdirSync(dir, {recursive:true});
    await page.context().grantPermissions(['clipboard-read','clipboard-write']);
    await go('foundations');
    await page.evaluate(() => location.hash = '/foundations/stable-selections');
    await wait(1000);
    async function frame(ms) {
      await page.screenshot({clip:{x:238,y:74,width:932,height:400},path:dir+'/'+durations.length+'.png'});
      durations.push(ms);
    }
    await frame(1000);
    // Settle the hover before dispatching both clicks inside BBUI's
    // double-click interval, even on a slow software renderer.
    await page.mouse.move(503,318);
    await painted();
    await page.mouse.dblclick(503,318);
    await painted();
    // Verify the initial range independently of later row moves and edits.
    await page.evaluate(() => navigator.clipboard.writeText(''));
    await page.keyboard.press('Control+c',{delay:100});
    assert.equal(await copiedText(),'Ready');
    await frame(1300);
    const samples = [];
    for (const key of ['m','v','i','v','m','d','m','r']) {
      const start = performance.now();
      await page.keyboard.press(key);
      await painted();
      samples.push(Math.round(performance.now()-start));
      await wait(350);
      await page.evaluate(() => navigator.clipboard.writeText(''));
      await page.keyboard.press('Control+c',{delay:120});
      await painted();
      if (key === 'r') {
        await wait(550);
        assert.equal(await page.evaluate(() => navigator.clipboard.readText()),'');
      } else {
        assert.equal(await copiedText(),'Ready');
      }
      await frame(key==='r'?1900:key==='v'||key==='i'?1650:1100);
    }
    console.log('Key dispatch through double rAF (ms)', samples);
    assert.equal(downloads,1);
    assert.deepEqual(errors,[]);
    fs.writeFileSync(dir+'/durations.json',JSON.stringify(durations));
    return;
  }
  if (process.argv.includes('--keyboard')) {
    await page.context().grantPermissions(['clipboard-read','clipboard-write']);
    async function press(key) {
      await page.keyboard.press(key, {delay: 100});
      await painted();
    }
    async function expectCopy(pattern) {
      await page.evaluate(() => navigator.clipboard.writeText(''));
      await press('Control+c');
      const text = pattern ? await copiedText() : await page.evaluate(() => navigator.clipboard.readText());
      if (pattern) assert.match(text,pattern);
      else assert.equal(text,'');
    }
    await go('markdown');
    await wait(500);
    await page.mouse.click(310,217,{delay:120});
    await press('Control+Home');
    await press('Control+Shift+ArrowRight');
    await expectCopy(/^Use\s*$/);
    await press('Shift+End');
    await expectCopy(/^Use Markdown/);
    await press('Control+Shift+End');
    await expectCopy(/^Use Markdown[\s\S]*Live example[\s\S]*Inline formatting/);
    await press('Escape');
    await expectCopy(null);
    await go('foundations');
    await wait(500);
    await page.mouse.click(280,450,{delay:120});
    await press('Control+Home');
    await press('Shift+ArrowDown');
    await press('Shift+ArrowDown');
    await press('Shift+End');
    await expectCopy(/^Entry 00001\nThis entry.*\nEntry 00002$/);
    await press('Control+End');
    // Allow the virtual list to mount, measure and reveal the destination
    // before asking for the visual start of its last line.
    await painted();
    await painted();
    await press('Shift+Home');
    await expectCopy(/^This entry adds a second line.*visible rows\.$/);
    await press('Control+Shift+Home');
    await expectCopy(/^Entry 00001[\s\S]*Entry 10000\nThis entry.*visible rows\.$/);
    assert.equal(downloads,1);
    assert.deepEqual(errors,[]);
    return;
  }
  if (process.argv.includes('--continuous')) {
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
    const dir = 'target/continuous';
    fs.mkdirSync(dir, {recursive:true});
    const durations = [];
    async function snap(duration = 100) {
      await wait(90);
      await page.screenshot({path:dir + '/' + durations.length + '.png'});
      durations.push(duration);
    }
    async function copy() {
      await page.evaluate(() => navigator.clipboard.writeText(''));
      await page.keyboard.press('Control+c', {delay:100});
      return copiedText();
    }
    async function drag(x,y,X,Y,steps) {
      await beginDrag(x,y);
      for (let i=1;i<=steps;i++) {
        await page.mouse.move(x+(X-x)*i/steps,y+(Y-y)*i/steps);
        await snap();
      }
    }
    await go('assistant');
    await snap(600);
    await page.mouse.click(448,694,{delay:120});
    const question = 'How can I save this?';
    for (const part of ['How ', 'can I ', 'save ', 'this?']) {
      await page.keyboard.type(part,{delay:38});
      await snap(190);
    }
    await page.mouse.click(1060,744,{delay:100});
    await snap(650);
    await page.mouse.move(520,500);
    await page.mouse.wheel(0,150);
    await wait(380);
    await snap(700);
    const expected = ['See the Markdown guide for more examples.', question,
      'Received locally. This example uses a recorded reply and sends nothing to a server.'].join('\n');
    await drag(376,358,935,600,18);
    await page.mouse.up();
    await snap(1700);
    assert.equal(await copy(), expected);
    await shot('selection-messages');
    await drag(935,600,376,358,12);
    await page.mouse.up();
    await snap(650);
    assert.equal(await copy(), expected);
    await go('foundations');
    await wait(350);
    await snap(600);
    await drag(276,450,422,711,10);
    for (let i=0;i<10;i++) await snap(120);
    await page.mouse.up();
    await snap(750);
    function checkRows(text, min) {
      const rows = Array.from(text.matchAll(/^Entry (\d{5})$/gm),m=>Number(m[1]));
      assert(rows.length>=min, 'missing offscreen entries: '+rows.length);
      rows.forEach((row,i)=>assert.equal(row,i+1));
      return rows.length;
    }
    console.log('Autoscroll',checkRows(await copy(),10));
    await page.mouse.move(330,535);
    await page.mouse.wheel(0,4300);
    await wait(430);
    await snap(550);
    // The exact row offset depends on elapsed time during autoscroll.
    // Find an actual text hit, avoiding the padding between entries.
    let y = 590;
    for (; y < 665; y += 5) {
      await page.mouse.move(355,y);
      await wait(135);
      if (await page.locator('canvas').evaluate(el=>getComputedStyle(el).cursor) === 'text') break;
    }
    assert(y < 665);
    await painted();
    await page.keyboard.down('Shift');
    await painted();
    await page.mouse.click(355,y,{delay:120});
    await painted();
    await page.keyboard.up('Shift');
    await snap(1350);
    console.log('Shift-click',checkRows(await copy(),85));
    await shot('selection-rows');
    await page.keyboard.press('Control+a');
    await snap(950);
    const all = await copy();
    assert.equal(checkRows(all,10000),10000);
    assert.equal(all.split('\n').length,13334);
    await page.mouse.wheel(0,452000);
    await wait(450);
    await snap(1600);
    assert.equal(await copy(),all);
    assert.equal(downloads,1);
    assert.deepEqual(errors,[]);
    fs.writeFileSync(dir+'/durations.json',JSON.stringify(durations));
    return;
  }
  if (process.argv.includes('--interactions')) {
    await page.context().grantPermissions(['clipboard-read','clipboard-write']);
    const dir = 'target/interactions';
    fs.mkdirSync(dir, {recursive:true});
    const durations = [];
    async function snap(duration = 100) {
      await wait(85);
      await page.screenshot({path:dir + '/' + durations.length + '.png'});
      durations.push(duration);
    }
    async function copy(expected) {
      await page.evaluate(() => navigator.clipboard.writeText(''));
      await page.keyboard.press('Control+c');
      const text = await copiedText();
      assert.match(text,expected);
      return text;
    }
    async function drag(x,y,X,Y,steps) {
      await beginDrag(x,y);
      for (let i=1;i<=steps;i++) {
        await page.mouse.move(x+(X-x)*i/steps,y+(Y-y)*i/steps);
        await snap();
      }
      await page.mouse.up();
      await snap(1200);
    }
    await go('markdown');
    await wait(400);
    for (const [x,cursor] of [[870,'pointer'],[310,'text']]) {
      await page.mouse.move(x,217);
      await snap(450);
      assert.equal(await page.locator('canvas').evaluate(el=>getComputedStyle(el).cursor),cursor);
    }
    await drag(300,217,530,724,15);
    const selection = await copy(/Live example\nEdit the status.*\nSaved scene\.ron Open docs\nuse bbui::prelude::\*;\n\nlet sample/);
    assert.match(selection,/Inline formatting/);
    await shot('selection-blocks');
    await page.mouse.click(578,217,{clickCount:2,delay:60});
    await snap(800);
    await copy(/^links$/);
    await page.mouse.click(520,217,{clickCount:3,delay:60});
    await snap(900);
    await copy(/^Use Markdown.*completed messages\.$/);
    await page.mouse.click(310,217,{delay:100});
    await painted();
    await page.keyboard.down('Shift');
    await painted();
    await page.mouse.click(560,325,{delay:100});
    await painted();
    await page.keyboard.up('Shift');
    await snap(850);
    await copy(/Live example\nEdit the status/);
    await beginDrag(300,217);
    await page.mouse.move(460,867,{steps:15});
    for (let i=0;i<7;i++) await snap(140);
    await page.mouse.up();
    await copy(/Live example/);
    await go('assistant');
    await snap(750);
    await drag(383,368,585,513,10);
    await copy(/widget tree\.\nlet save.*\n    .with_key.*\nSee the Markdown guide/);
    await shot('selection-assistant');
    await go('foundations');
    await page.mouse.move(495,488);
    await snap(650);
    await page.keyboard.press('F8');
    await snap(850);
    await page.keyboard.press('F9');
    await page.keyboard.press('F7');
    await page.mouse.wheel(0,30);
    await wait(350);
    await snap(2000);
    await shot('diagnostics');
    assert.deepEqual(errors,[]);
    fs.writeFileSync(dir+'/durations.json',JSON.stringify(durations));
    return;
  }
  if (process.argv.includes('--links')) {
    await page.context().grantPermissions(['clipboard-read','clipboard-write']);
    const dir = 'target/link-selection';
    fs.mkdirSync(dir, {recursive:true});
    const durations = [];
    const capture = async duration => {
      await wait(85);
      await page.screenshot({path:dir + '/' + durations.length + '.png'});
      durations.push(duration);
    };
    const drag = async (start, end, y, expected, record = false) => {
      const url = page.url();
      await page.evaluate(() => navigator.clipboard.writeText(''));
      await page.mouse.move(start,y);
      if (record) await capture(650);
      await beginDrag(start,y);
      for (let i=1;i<=14;i++) {
        await page.mouse.move(start + (end-start)*i/14,y);
        if (record) await capture(70);
      }
      await page.mouse.up();
      await painted();
      await page.keyboard.press('Control+c', {delay: 100});
      assert.match(await copiedText(), expected);
      assert.equal(page.url(),url,'selection navigated');
      if (record) await capture(1000);
    };
    const follow = async (x,y,path) => {
      await page.mouse.move(x,y);
      await capture(500);
      await page.mouse.click(x,y,{delay:140});
      await check(path);
      await capture(750);
    };
    await go('markdown');
    await wait(400);
    await drag(842,892,217,/Assista/);
    await drag(735,878,217,/The Assis/);
    await drag(860,1020,217,/sistant uses/,true);
    await follow(870,217,'assistant');
    await drag(650,477,513,/guide for more/);
    await drag(382,638,513,/the Markdown guide for more/,true);
    await follow(476,513,'markdown');
    assert.equal(downloads,1);
    assert.deepEqual(errors,[]);
    fs.writeFileSync(dir + '/durations.json',JSON.stringify(durations));
    console.log('Link selection frames',durations.length);
    return;
  }
  if (process.argv.includes('--live-layout')) {
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
    await go('live-layout');
    const dir = 'target/live-layout';
    fs.mkdirSync(dir, {recursive:true});
    const durations = [];
    const capture = async (duration, delay = 130) => {
      await wait(delay);
      await page.screenshot({path:dir + '/' + durations.length + '.png'});
      durations.push(duration);
    };
    const region = (x,y,width,height) => page.screenshot({clip:{x,y,width,height}});
    await capture(1100, 550);
    const original = await region(770,299,90,24);
    for (let width = 1380; width >= 1100; width -= 20) {
      await page.setViewportSize({width,height:880});
      await capture(width === 1100 ? 700 : 75);
    }
    assert(!original.equals(await region(770,299,90,24)), 'viewport bar stayed fixed');
    for (let width = 1120; width <= 1400; width += 20) {
      await page.setViewportSize({width,height:880});
      await capture(width === 1400 ? 600 : 75);
    }
    assert(original.equals(await region(770,299,90,24)), 'viewport bar failed to return');
    await page.mouse.move(310,451);
    await page.mouse.down();
    await capture(180);
    for (let x = 335; x <= 735; x += 25) {
      await page.mouse.move(x,451);
      await capture(65,65);
    }
    for (let x = 350; x <= 625; x += 25) {
      await page.mouse.move(x,469);
      await capture(80,70);
    }
    await page.mouse.up();
    await page.keyboard.press('Control+c');
    await capture(1200,350);
    const copied = await page.evaluate(() => navigator.clipboard.readText());
    assert.match(copied, /bold type to italics, then inline code and deleted words\.\nSelect across paragraphs, including café and β/);
    const status = () => region(276,613,380,38);
    const bar = () => region(590,335,160,22);
    const ready = await status(), small = await bar();
    await page.keyboard.press('g');
    await capture(1200,200);
    const pending = await status();
    assert(!ready.equals(pending));
    await capture(1000,1200);
    const expired = await status();
    assert(!pending.equals(expired) && !ready.equals(expired));
    assert(small.equals(await bar()));
    await page.keyboard.press('g');
    await capture(420,220);
    await page.keyboard.press('g');
    await capture(1750,350);
    assert(!small.equals(await bar()), 'chord did not change the em bar');
    assert.equal(downloads,1);
    assert.deepEqual(errors,[]);
    fs.writeFileSync(dir + '/durations.json', JSON.stringify(durations));
    console.log('Live layout frames', durations.length);
    return;
  }
  if (process.argv.includes('--foundations')) {
    await go('foundations');
    await wait(500);
    const crop = (x, y, width, height) => page.screenshot({clip:{x, y, width, height}});
    const meter = () => crop(795, 350, 30, 24);
    const rows = () => crop(270, 430, 500, 180);
    const panel = () => crop(16, 18, 350, 190);
    const initial = await meter();
    const nextBar = () => crop(839, 350, 30, 24);
    const inactive = await nextBar();
    await page.mouse.move(330, 366);
    await wait(200);
    await page.mouse.click(330, 366, {delay:150});
    await wait(320);
    assert(!initial.equals(await meter()), 'element did not repaint after click');
    assert(inactive.equals(await nextBar()), "a single click advanced multiple bars");
    await page.mouse.move(495, 488);
    await wait(250);
    const closed = await panel();
    await page.keyboard.press('F8');
    await wait(320);
    const live = await panel();
    assert(!live.equals(closed), 'missing inspector overlay');
    await page.keyboard.press('F9');
    await wait(320);
    const pinned = await panel();
    await page.mouse.move(390, 620);
    await wait(300);
    assert(pinned.equals(await panel()), 'inspection did not stay pinned');
    await shot('inspector');
    await page.keyboard.press('F10');
    await wait(300);
    assert(!pinned.equals(await panel()), 'parent traversal failed');
    await page.keyboard.press('F8');
    await wait(300);
    assert(closed.equals(await panel()), 'overlay was not removed');
    const before = await rows();
    await page.mouse.wheel(0, 640);
    await wait(600);
    assert(!before.equals(await rows()), 'virtual rows did not scroll');
    await shot('foundations');
    assert.equal(downloads, 1);
    assert.deepEqual(errors, []);
    return;
  }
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
    await page.mouse.click(1030, 416, {delay:120});
    await page.waitForFunction(async () => (await navigator.clipboard.readText()).includes('WidgetNode::button("Save")'));
    await captureFrame(null,950);
    await wait(1750);
    await page.mouse.click(1306, 35, {delay:120});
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
    await click(476, 513);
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
    for (const c of 'assistant') {
      await page.keyboard.type(c);
      await wait(100);
      await record(1);
    }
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
    await page.mouse.click(30, 30, {delay:120});
    await wait(500);
    await shot('drawer');
    assert.equal(downloads, 1);
    console.log('Document tour frames', frame);
    return;
  }
  if (capture) {
    await record(26);
    await shot('home');
    for (const [route, count] of [['buttons', 17], ['layout', 12], ['inputs', 28]]) {
      await go(route);
      await record(count);
      await shot(route);
    }
    await go('');
  }
  // Intercept the external navigation while testing the right-aligned mark.
  await page.evaluate(() => {
    const open = window.open;
    window.open = (...args) => {
      window.open = open;
      window.repositoryLink = args;
      return null;
    };
  });
  await page.mouse.click(1300, 32, {delay:120});
  await page.waitForFunction(() => window.repositoryLink);
  assert.deepEqual(await page.evaluate(() => window.repositoryLink),
    ['https://github.com/urothis/bbui', '_blank', 'noopener,noreferrer']);
  await page.mouse.click(217, 32, {delay:120}); // Docs in the homepage header
  await check('getting-started');
  if (capture) await shot('guide');
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.mouse.click(1099, 296, {delay:120});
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
  await go('buttons');
  await page.mouse.click(1306, 35, {delay:120});
  await page.waitForFunction(() => localStorage.getItem('bbui-light') === 'true');
  await go('');
  await page.setViewportSize({ width: 390, height: 844 });
  await wait(2800);
  if (capture) await shot('mobile');
  await page.mouse.click(38, 30, {delay:120});
  await wait(350);
  await page.mouse.click(70, 165, {delay:120});
  await check('getting-started');
  assert.equal(downloads, 1);
}
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME_BIN || '/usr/bin/google-chrome',
    headless: !process.env.DISPLAY,
    args: [
      ...(process.env.BBUI_SWIFTSHADER ? ['--use-angle=swiftshader', '--use-vulkan=swiftshader', '--disable-vulkan-surface'] : []),
      '--enable-unsafe-webgpu', '--enable-features=Vulkan', '--ignore-gpu-blocklist', '--disable-dev-shm-usage']
  });
  try {
    await test(browser);
  } catch (error) {
    fs.mkdirSync('target/browser', {recursive:true});
    const page = browser.contexts()[0]?.pages()[0];
    if (page) await page.screenshot({path:'target/browser/failure.png'}).catch(() => {});
    throw error;
  } finally {
    await browser.close();
  }
})().catch(e => { console.error(e); process.exitCode = 1; });
