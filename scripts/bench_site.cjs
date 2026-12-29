// Cold browser runs on a local server. Keep network throughput separate from startup.
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const url = process.env.SITE_URL || 'http://127.0.0.1:8166/';
const median = values => values.sort((a,b) => a-b)[Math.floor(values.length/2)];
async function sample() {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME_BIN || '/usr/bin/google-chrome',
    headless: !process.env.DISPLAY,
    args: [
      ...(process.env.BBUI_SWIFTSHADER ? ['--use-angle=swiftshader','--use-vulkan=swiftshader','--disable-vulkan-surface'] : []),
      '--enable-unsafe-webgpu','--enable-features=Vulkan','--ignore-gpu-blocklist','--disable-dev-shm-usage'
    ]
  });
  try {
    const page = await browser.newPage({viewport:{width:390,height:844},isMobile:true,hasTouch:true});
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('dialog', async d => { errors.push(d.message()); await d.dismiss(); });
    await page.addInitScript(() => {
      // A canvas acquisition followed by a submit distinguishes presentation from startup uploads.
      let acquired = false;
      const texture = GPUCanvasContext.prototype.getCurrentTexture;
      GPUCanvasContext.prototype.getCurrentTexture = function(...args) {
        acquired = true;
        return texture.apply(this,args);
      };
      const submit = GPUQueue.prototype.submit;
      GPUQueue.prototype.submit = function(...args) {
        const result = submit.apply(this,args);
        if (acquired) {
          acquired = false;
          window.framesSubmitted = (window.framesSubmitted || 0) + 1;
          if (window.framesSubmitted === 1) {
            this.onSubmittedWorkDone().then(() => { window.firstFrame = performance.now(); });
          }
        }
        return result;
      };
    });
    await page.goto(url);
    await page.waitForFunction(() => window.firstFrame && window.framesSubmitted >= 3 &&
      document.title.startsWith('Overview'), null, {timeout:90000});
    // Measure a real touch being processed, including the route change.
    await page.touchscreen.tap(66,268);
    await page.waitForFunction(() => document.title.startsWith('Getting started'));
    const metrics = await page.evaluate(() => ({
      frame: Math.round(window.firstFrame), navigation: Math.round(performance.now())
    }));
    await page.evaluate(() => location.hash = '/motion');
    await page.waitForFunction(() => document.title.startsWith('Motion'));
    await page.waitForTimeout(400);
    await page.touchscreen.tap(146,294);
    const frames = await page.evaluate(async () => {
      const start = performance.now(), n = window.framesSubmitted;
      await new Promise(resolve => setTimeout(resolve,1000));
      return Math.round((window.framesSubmitted-n)*1000/(performance.now()-start));
    });
    assert(frames > 0);
    assert.deepEqual(errors, []);
    return {...metrics, frames};
  } finally { await browser.close(); }
}
(async () => {
  const runs = [];
  for (let i=0; i<Number(process.env.RUNS || 3); ++i) runs.push(await sample());
  const {frame,navigation,frames} = Object.fromEntries(['frame','navigation','frames'].map(k=>[k, median(runs.map(r=>r[k]))]));
  const result = {runs,median:{frame,navigation,frames}};
  console.log(JSON.stringify(result));
  if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY,
    `\n### Cold Chromium · ${runs.length} runs, median\n\nFirst GPU frame ${frame} ms · first successful touch navigation ${navigation} ms · motion ${frames} submissions/s. Localhost with software WebGPU.\n`);
})().catch(e => { console.error(e); process.exitCode=1; });
