// Run with the preview server (npm run preview) and Playwright, as in preview.js.
const assert = require('node:assert/strict');
const { chromium } = require('playwright');

async function test(page, lang) {
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  const base = process.env.BASE || 'http://127.0.0.1:5199';
  await page.goto(`${base}/dashboard/index.html?lang=${lang}`);
  await page.locator('[data-act="goto"][data-arg="library"]').first().click();
  const cards = page.locator('.pick-tile');
  const check = page.locator('.pick-check').first();
  const picked = page.locator('.picked');
  const tab = page.locator('[data-seg="filter"][data-v="trash"]');
  const click = act => page.locator(`[data-act="${act}"]`).first().click();
  const count = n => page.waitForFunction(n => document.querySelectorAll('.pick-tile').length === n, n);
  await cards.first().waitFor();
  const total = await cards.count();
  await check.click();
  await cards.nth(1).click({ modifiers: ['Control'] });
  assert.equal(await picked.count(), 2);
  await cards.nth(3).click({ modifiers: ['Shift'] });
  assert.equal(await picked.count(), 4);

  // Share starts from the cards picked in the library, listed first; with none picked it takes all.
  const shared = () => page.locator('.share-list label').evaluateAll(rows => ({
    on: rows.filter(r => r.querySelector('input').checked).map(r => r.dataset.arg),
    top: rows.slice(0, 4).map(r => r.dataset.arg), rows: rows.length,
  }));
  const names = (await picked.evaluateAll(els => els.map(e => e.dataset.pick))).sort();
  await click('shareOpen');
  const share = await shared();
  assert.deepEqual(share.on.slice().sort(), names);
  assert.deepEqual(share.top.slice().sort(), names);
  assert.equal(share.rows, total);
  await page.locator('.share-list label').first().click();
  assert.equal((await shared()).on.length, 3);
  await click('shareNow');
  await click('shareAgain');
  assert.equal((await shared()).on.length, 3);
  await click('shareClose');
  assert.equal(await picked.count(), 4);
  await click('pickNone');
  await click('shareOpen');
  assert.equal((await shared()).on.length, total);
  await click('shareClose');
  await check.click();
  await click('pickAll');
  assert.equal(await picked.count(), total);
  await click('pickNone');

  // External file events must pass through without starting a selection.
  const untouched = await page.locator('.pick-grid').evaluate(grid => {
    const dataTransfer = new DataTransfer();
    dataTransfer.items.add(new File(['example'], 'sample.md'));
    return ['dragover', 'drop'].every(type =>
      grid.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer })));
  });
  assert.ok(untouched);
  assert.equal(await picked.count(), 0);

  const a = await cards.first().boundingBox();
  const b = await cards.nth(1).boundingBox();
  await page.mouse.move(a.x - 5, a.y - 5);
  await page.mouse.down();
  await page.mouse.move(b.x + 24, b.y + 24, { steps: 6 });
  assert.ok(await page.locator('.pick-box').isVisible());
  assert.equal(await picked.count(), 2);
  await page.mouse.up();
  assert.equal(await page.locator('.pick-box').count(), 0);
  await click('movePicked');
  assert.equal(await page.locator('#modal-check').isChecked(), false);
  await page.locator('[data-act="modalCancel"]:focus').waitFor();
  await page.keyboard.press('Enter');
  assert.equal(await cards.count(), total);
  await click('movePicked');
  await click('modalOk');
  await count(total - 2);
  await tab.filter({ hasText: '(2)' }).click();
  await count(2);
  await check.click();
  // A selection inside the trash is not a library selection.
  await click('shareOpen');
  assert.equal((await shared()).on.length, total - 2);
  await click('shareClose');
  await click('pickAll');
  await page.locator('#pick-bar [data-act="restore"]').click();
  await count(0);
  await page.locator('[data-seg="filter"][data-v="all"]').click();
  await count(total);

  await check.click();
  await click('pickAll');
  await click('movePicked');
  await page.locator('#modal-check').check();
  await click('modalOk');
  await count(0);
  await tab.filter({ hasText: `(${total})` }).click();
  await count(total);
  await click('purge');
  await click('modalCancel');
  assert.equal(await cards.count(), total);
  await click('purge');
  await click('modalOk');
  await count(total - 1);
  await click('restore');
  await count(total - 2);
  await click('emptyTrash');
  await click('modalOk');
  await count(0);
  assert.deepEqual(errors, []);
  console.log(`Trash UI passed (${lang})`);
}

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH });
  try {
    for (const lang of ['ko', 'en']) {
      const page = await browser.newPage({ viewport: { width: 1340, height: 860 } });
      page.setDefaultTimeout(5000);
      await test(page, lang);
      await page.close();
    }
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
