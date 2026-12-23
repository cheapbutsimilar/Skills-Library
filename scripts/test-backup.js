// Run with the preview server (npm run preview) and Playwright, as in test-trash.js.
const assert = require('node:assert/strict');
const { chromium } = require('playwright');

async function test(page, lang) {
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  const base = process.env.BASE || 'http://127.0.0.1:5199';
  const shot = async name => { if (process.env.OUT) await page.waitForTimeout(300), await page.screenshot({ path: `${process.env.OUT}/backup-${name}-${lang}.png` }); };
  await page.goto(`${base}/dashboard/index.html?lang=${lang}`);
  await page.locator('[data-act="goto"][data-arg="library"]').first().click();
  const click = act => page.locator(`[data-act="${act}"]`).first().click();
  const slugs = () => page.locator('.pick-tile').evaluateAll(els => els.map(e => e.dataset.pick).sort());
  const choose = v => page.locator(`[data-seg="backupAll"][data-v="all|${v}"]`).click();
  const closed = () => page.waitForFunction(() => !document.querySelector('.modal'));
  await page.locator('.pick-tile').first().waitFor();
  const before = await slugs();
  await shot('library');

  // The header buttons must stay inside the page, down to the smallest window (900px).
  await page.setViewportSize({ width: 900, height: 720 });
  const over = await page.evaluate(() => document.querySelector('.lib-actions').lastElementChild.getBoundingClientRect().right
    - document.querySelector('.toolbar').getBoundingClientRect().right);
  assert.ok(over <= 0, `header overflows by ${over}px`);
  await shot('narrow');
  await page.setViewportSize({ width: 1060, height: 720 });

  // Export uses the cards picked in the library, then reports what was redacted or left out.
  await page.locator('.pick-check').first().click();
  await click('exportOpen');
  assert.equal(await page.locator('.share-list input:checked').count(), 1);
  await shot('export');
  await click('shareNow');
  await page.locator('.export-notes .warn').first().waitFor();
  assert.equal(await page.locator('.export-notes .warn').count(), 2);
  await shot('exported');
  await click('shareClose');
  await click('pickNone');

  // Cancelling changes nothing; conflicts default to skip.
  await click('importJson');
  await page.locator('.bk-row').first().waitFor();
  assert.equal(await page.locator('.bk-row').count(), 4);
  assert.equal(await page.locator('.bk-row .seg .active[data-v$="|skip"]').count(), 2);
  await shot('preview');
  await page.keyboard.press('Escape');
  await closed();
  assert.deepEqual(await slugs(), before);

  // Keep both, and the BLOCK skill still goes through the security dialog.
  await click('importJson');
  await choose('copy');
  await page.locator('[data-seg="backupOne"][data-v$="|skip"]').first().click();
  await click('backupNow');
  await page.locator('#sec-force:disabled').waitFor();
  assert.ok(!(await slugs()).includes('quick-deploy-backup'));
  await click('secSkip');
  await closed();
  assert.deepEqual(await slugs(), [...before, `${before[1]}-2`, 'restored-skill'].sort());

  // Overwrite keeps the number of skills.
  await click('importJson');
  await choose('overwrite');
  await click('backupNow');
  await page.locator('#sec-force:disabled').waitFor();
  await click('secSkip');
  await closed();
  assert.equal((await slugs()).filter(s => s === before[0] || s === before[1]).length, 2);
  assert.ok(!(await slugs()).includes(`${before[0]}-2`));
  assert.deepEqual(errors, []);
  console.log(`Backup UI passed (${lang})`);
}

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH });
  try {
    for (const lang of ['ko', 'en']) {
      const page = await browser.newPage({ viewport: { width: 1060, height: 720 } });
      page.setDefaultTimeout(5000);
      await test(page, lang);
      await page.close();
    }
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
