// Serve only the two wasm-bindgen outputs on a temporary loopback port.
// See docs/document-scale.md for build commands.
const {chromium} = require('playwright-core');
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');

async function main() {
  const dirs = process.argv.slice(2);
  assert(dirs.length > 0, 'Supply one or more wasm-bindgen output directories');
  const builds = dirs.map(dir => ({
    'document_scale.js': fs.readFileSync(path.join(dir, 'document_scale.js')),
    'document_scale_bg.wasm': fs.readFileSync(path.join(dir, 'document_scale_bg.wasm')),
  }));
  const server = http.createServer((req, res) => {
    const [, index, file] = req.url.split('/');
    if (file === '') {
      res.setHeader('Content-Type', 'text/html');
      res.end('<link rel="icon" href="data:,">');
    } else if (builds[index] && Object.hasOwn(builds[index], file)) {
      res.setHeader('Content-Type', file.endsWith('.js') ? 'text/javascript' : 'application/wasm');
      res.end(builds[index][file]);
    } else {
      res.writeHead(404).end();
    }
  });
  const browser = await chromium.launch({executablePath: process.env.CHROME_BIN || '/usr/bin/google-chrome'});
  try {
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
    for (let round = 0; round < 5; round++) {
      const order = [...builds.keys()];
      if (round % 2) order.reverse();
      for (const i of order) {
        const page = await browser.newPage();
        const samples = {};
        page.on('console', msg => {
          const match = /^(\w+) ([\d.]+)ms$/.exec(msg.text());
          if (match) (samples[match[1]] ??= []).push(Number(match[2]));
        });
        await page.goto('http://127.0.0.1:' + server.address().port + '/' + i + '/');
        await page.evaluate(async () => (await import('./document_scale.js')).default().then(() => true));
        assert.equal(samples.append.length, 7);
        assert.equal(samples.jump.length, 7);
        console.log(JSON.stringify({dir: dirs[i], round, samples}));
        await page.close();
      }
    }
  } finally {
    server.close();
    await browser.close();
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
