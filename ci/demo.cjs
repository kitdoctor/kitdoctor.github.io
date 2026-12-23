// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
// Run against the staged Pages bundle. Use the real Rust renderer at a fixed
// playback position so changes to layout don't need matching click coordinates.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const {chromium} = require('playwright-core');

const bundle = 'demo-' + process.env.GITHUB_SHA;
const types = {html:'text/html', js:'text/javascript', wasm:'application/wasm', png:'image/png'};
const server = http.createServer((req, res) => {
  const file = req.url.endsWith('/') ? req.url + 'index.html' : req.url;
  if (!/^\/(demo-[a-f0-9]{40}\/)?[\w-]+\.(js|wasm|html|png)$/.test(file) || !fs.existsSync('public' + file)) {
    res.writeHead(404).end();
    return;
  }
  res.setHeader('Content-Type', types[file.split('.').pop()]);
  res.end(fs.readFileSync('public' + file));
});

async function gallery(browser, url) {
  const shots = [];
  for (const view of ['kit', 'review', 'compare']) {
    const page = await browser.newPage({viewport:{width:1220, height:720}});
    page.on('pageerror', console.error);
    await page.route(url + '/capture', route => route.fulfill({contentType:'text/html',
      body:'<!doctype html><style>*{margin:0;width:100%;height:100%;overflow:hidden}</style><canvas></canvas>'}));
    const time = new Date('2026-01-01T00:00:00Z');
    await page.clock.install({time});
    await page.clock.pauseAt(new Date(time.getTime() + 60000));
    await page.goto(url + '/capture');
    await page.evaluate(async ({bundle, view}) => {
      window.kitDoctorEvent = event => { document.body.dataset.demo = event; };
      const {default:init, start_demo} = await import('/' + bundle + '/kitdoctor.js');
      await init();
      window.runner = await start_demo(document.querySelector('canvas'), true, view);
    }, {bundle, view});
    // Advance the browser's monotonic clock, then allow layout to settle.
    await page.clock.fastForward(17000);
    await page.clock.runFor(192);
    assert.equal(await page.locator('body').getAttribute('data-demo'), 'ready');
    const shot = await page.screenshot({path:'public/' + view + '.png'});
    assert.equal(shot.readUInt32BE(16), 1220);
    assert.equal(shot.readUInt32BE(20), 720);
    assert(shot.length > 30000 && shots.every(other => !other.equals(shot)), 'Empty or duplicate ' + view);
    shots.push(shot);
    assert.equal(await page.evaluate(() => window.runner.failed()), false);
    await page.close();
    console.log('Rendered', view, shot.length);
  }
}

async function verify(browser, url) {
  for (const [width, height, touch] of [[390,844,true], [1180,820,true], [900,768,false], [1280,800,false]]) {
    const page = await browser.newPage({viewport:{width,height}, hasTouch:touch, isMobile:touch});
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    const loads = [];
    page.on('request', request => { if (request.url().includes('/demo-')) loads.push(request.url()); });
    const desktop = width === 1280;
    await page.goto(url + (desktop ? '/' : '/#demo'));
    assert.equal(await page.locator('#launch').isVisible(), desktop);
    assert.equal(await page.locator('#downloads a:visible').count(), 3);
    for (const button of await page.locator('[data-image]').all()) {
      await button.click();
      const image = page.locator('.view img');
      assert.equal(await image.getAttribute('src'), await button.getAttribute('data-image'));
      await image.evaluate(el => el.decode());
    }
    assert.deepEqual(loads, []);
    const downloads = page.locator('#downloads a');
    const links = () => downloads.evaluateAll(items => items.map(a => a.href));
    const original = await links();
    assert.equal(new Set(original).size, 3);
    if (desktop) {
      for (const action of ['escape', 'resize']) {
        await page.locator('#launch').click();
        await page.locator('dialog[open] .demo-status[hidden]').waitFor({state:'attached'});
        assert(loads.some(path => path.endsWith('.wasm')));
        const frame = page.frameLocator('iframe').locator('canvas');
        assert((await frame.screenshot()).length > 30000, 'Blank demo');
        if (action === 'escape') await page.keyboard.press('Escape');
        else await page.setViewportSize({width:800,height:600});
        await page.locator('iframe').waitFor({state:'detached'});
        assert.equal(await page.locator('#downloads a:visible').count(), 3);
        assert.deepEqual(await links(), original);
      }
      await page.setViewportSize({width,height});
      await page.route('**/kitdoctor.js', route => route.abort());
      await page.locator('#launch').click();
      await page.locator('.retry').waitFor();
      await page.locator('.demo-bar a').click();
      await page.locator('dialog').waitFor({state:'hidden'});
      assert.deepEqual(await links(), original);
    }
    assert.deepEqual(errors, []);
    await page.close();
    console.log('Checked', width, height, touch ? 'touch' : 'mouse');
  }
}

server.listen(0, '127.0.0.1', async () => {
  let browser;
  try {
    const url = 'http://127.0.0.1:' + server.address().port;
    browser = await chromium.launch({executablePath:process.env.CHROME_BIN || '/usr/bin/google-chrome',
      args:['--enable-unsafe-swiftshader', '--use-gl=angle', '--use-angle=swiftshader']});
    await gallery(browser, url);
    await verify(browser, url);
  } catch (error) {
    console.error(error);
    process.exitCode = 1;
  } finally {
    await browser?.close();
    server.close();
  }
});
