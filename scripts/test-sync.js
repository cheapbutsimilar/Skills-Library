// Run with the preview server (npm run preview) and Playwright, as in test-trash.js.
// SHOTS=<folder> also saves screenshots of each step.
const assert = require('node:assert/strict');
const path = require('node:path');
const { chromium } = require('playwright');

const BASE = process.env.BASE || 'http://127.0.0.1:5199';
const T = {
  ko: {
    pull: '설치본으로 갱신', revert: '라이브러리로 되돌리기', both: '양쪽 다 바뀜', installed: '설치본이 더 최신 · 5분 전', library: '라이브러리가 더 최신 · 3시간 20분 전',
    line: '라이브러리 v0.1 · 51줄 (15:29) ↔ 설치본 v0.3 · 140줄 (18:44)', others: '다른 설치 위치 1곳도 다름',
    from: '라이브러리(15:29, v0.1, 51줄) → ~/.claude/skills/plate-repair(18:44, v0.3, 140줄)',
    fewer: '줄이나 파일이 더 적은 내용으로 덮어써집니다.', warn: '더 최신 설치본이 이전 내용으로 덮어써집니다.', back: '이전 내용으로 되돌리기', cancel: '취소',
    pullWarn: '더 최신 라이브러리가 이전 내용으로 덮어써집니다.', rest: '나머지에도 적용',
  },
  en: {
    pull: 'Update library', revert: 'Revert installed copy', both: 'Both changed', installed: 'Installed copy is newer · 5m ago', library: 'Library is newer · 3h 20m ago',
    line: 'Library v0.1 · 51 lines (15:29) ↔ Installed v0.3 · 140 lines (18:44)', others: '1 other location(s) also differ',
    from: 'Library(15:29, v0.1, 51 lines) → ~/.claude/skills/plate-repair(18:44, v0.3, 140 lines)',
    fewer: 'It will be overwritten with content that has fewer lines or files.', warn: 'The newer installed copy will be overwritten with older content.', back: 'Revert to older content', cancel: 'Cancel',
    pullWarn: 'The newer library version will be overwritten with older content.', rest: 'Apply to the rest',
  },
};

async function test(browser, lang) {
  const L = T[lang];
  const errors = [];
  const page = await browser.newPage({ viewport: { width: 1060, height: 720 }, deviceScaleFactor: process.env.SHOTS ? 2 : 1, timezoneId: 'Asia/Seoul' });
  page.setDefaultTimeout(5000);
  page.on('pageerror', e => errors.push(e.message));
  await page.clock.setFixedTime(new Date('2026-07-01T18:49:00+09:00'));

  const at = (tid, sel) => page.locator(`tr[data-target-row="${tid}"] ${sel}`);
  const act = (tid, a) => at(tid, `[data-act="${a}"]`);
  const modal = page.locator('#modal-root .modal');
  const state = () => page.evaluate(() => { const s = window.__SL.S.snap.skills.find(x => x.slug === 'plate-repair'); return { ...s.installs, lines: s.drift }; });
  const primary = async (tid, a) => /\bprimary\b/.test(await act(tid, a).getAttribute('class'));
  const shot = async (name, el = page) => { if (!process.env.SHOTS) return; await page.waitForTimeout(250); await el.screenshot({ path: path.join(process.env.SHOTS, `${name}-${lang}.png`) }); };
  const open = async (q = '') => {
    await page.goto(`${BASE}/dashboard/index.html?drift=1&lang=${lang}${q}`);
    await page.waitForFunction(() => window.__SL && window.__SL.S.snap && window.__SL.S.lang);
    await page.evaluate(() => window.__SL.openSkill('plate-repair'));
    await act('claude-code', 'pull').waitFor();
  };

  // Which side is newer, how both sides look and which button is recommended are visible without opening the diff.
  await open();
  assert.equal(await at('claude-code', '.tag').innerText(), L.installed);
  assert.equal(await at('claude-code', '.drift .note span').first().innerText(), L.line);
  assert.equal(await at('claude-code', '.others').innerText(), L.others);
  assert.equal((await act('claude-code', 'pull').innerText()).trim(), L.pull);
  assert.equal((await act('claude-code', 'overwrite').innerText()).trim(), L.revert);
  assert.deepEqual([await primary('claude-code', 'pull'), await primary('claude-code', 'overwrite')], [true, false]);
  assert.deepEqual(await at('codex-legacy', '.tag').allInnerTexts(), [L.library, L.both]);
  assert.deepEqual([await primary('codex-legacy', 'pull'), await primary('codex-legacy', 'overwrite')], [false, true]);
  assert.equal(await at('codex', '.drift').count(), 0);
  await shot('install-tab');
  for (const p of ['overview', 'targets']) {
    await page.evaluate(x => window.__SL.goto(x), p);
    const row = page.locator('[data-attn-sub]', { has: page.locator('[data-act="pull"][data-arg="plate-repair"][data-arg2="claude-code"]') });
    assert.ok((await row.innerText()).includes(L.line), p);
    await row.scrollIntoViewIfNeeded();
    await shot(p);
  }

  // Library → a newer installed copy: warn, focus Cancel, and change nothing on Enter / Escape.
  await page.evaluate(() => window.__SL.openSkill('plate-repair'));
  const before = await state();
  for (const key of ['Enter', 'Escape']) {
    await act('claude-code', 'overwrite').click();
    await page.locator('[data-act="modalCancel"]:focus').waitFor();
    assert.ok((await modal.innerText()).includes(L.from));
    assert.equal((await modal.locator('.warn').innerText()).trim(), L.warn);
    assert.deepEqual((await modal.locator('.btns .btn').allInnerTexts()).map(x => x.trim()), [L.cancel, L.back]);
    if (key === 'Enter') await shot('rollback');
    await page.keyboard.press(key);
    await modal.waitFor({ state: 'detached' });
    assert.deepEqual(await state(), before);
  }

  // The diff view asks the same question; Cancel returns to the diff.
  await act('claude-code', 'diffOpen').click();
  await page.locator('#diff-ok').click();
  assert.equal((await modal.locator('.warn').innerText()).trim(), L.warn);
  await page.locator('[data-act="modalCancel"]').click();
  await page.locator('#diff-ok').waitFor();
  await shot('diff');
  assert.deepEqual(await state(), before);
  await page.locator('[data-act="diffClose"]').last().click();

  // A newer but shorter library also warns, without calling it older content.
  await page.evaluate(() => {
    const d = window.__SL.S.snap.skills.find(x => x.slug === 'plate-repair').drift['codex-legacy'];
    d.library.lines = 10; d.rollback = true;
  });
  await act('codex-legacy', 'overwrite').click();
  await page.locator('[data-act="modalCancel"]:focus').waitFor();
  assert.equal((await modal.locator('.warn').innerText()).trim(), L.fewer);
  assert.equal((await page.locator('#modal-ok').innerText()).trim(), L.revert);
  await page.keyboard.press('Escape');
  await open();

  // Library → an older copy with less content: plain confirmation without the warning.
  await act('codex-legacy', 'overwrite').click();
  assert.equal(await modal.locator('.warn').count(), 0);
  await page.locator('#modal-ok').click();
  await page.waitForFunction(() => window.__SL.S.snap.skills.find(x => x.slug === 'plate-repair').installs['codex-legacy'] === 'synced');
  assert.equal((await state())['claude-code'], 'targetModified');

  // Confirmed rollback really goes library → installed.
  await act('claude-code', 'overwrite').click();
  await page.locator('#modal-ok').click();
  await page.waitForFunction(() => window.__SL.S.snap.skills.find(x => x.slug === 'plate-repair').installs['claude-code'] === 'synced');
  assert.match(await page.evaluate(() => window.skillsLib.call('skill_get', { slug: 'plate-repair' })).then(d => d.raw), /^version: 0\.1$/m);

  // Installed → library, then offer the remaining locations. Untouched copies follow by auto sync.
  await open();
  await act('claude-code', 'pull').click();
  assert.equal(await modal.locator('.warn').count(), 0);
  await page.locator('#modal-ok').click();
  await page.locator('#modal-ok', { hasText: L.rest }).waitFor();
  assert.match(await page.evaluate(() => window.skillsLib.call('skill_get', { slug: 'plate-repair' })).then(d => d.raw), /^version: 0\.3$/m);
  assert.ok((await modal.innerText()).includes('~/.codex/skills'));
  assert.ok(!(await modal.innerText()).includes('~/.agents/skills'));
  await shot('apply-rest');
  await page.locator('#modal-ok').click();
  await page.waitForFunction(() => { const i = window.__SL.S.snap.skills.find(x => x.slug === 'plate-repair').installs; return ['claude-code', 'codex', 'codex-legacy'].every(k => i[k] === 'synced'); });

  // Pulling an older copy warns too, and a newer copy elsewhere is never offered for overwriting.
  await open();
  await act('codex-legacy', 'pull').click();
  assert.equal((await modal.locator('.warn').innerText()).trim(), L.pullWarn);
  await page.locator('#modal-ok').click();
  await page.waitForFunction(() => window.__SL.S.snap.skills.find(x => x.slug === 'plate-repair').installs['codex-legacy'] === 'synced');
  await page.waitForTimeout(100);
  assert.equal(await modal.count(), 0);
  assert.equal(await at('claude-code', '.tag').first().innerText(), L.installed);

  // The narrowest window still fits every button.
  await page.setViewportSize({ width: 900, height: 600 });
  assert.ok(await page.evaluate(() => [...document.querySelectorAll('.drift .btn')].every(b => b.getBoundingClientRect().right <= innerWidth && b.scrollWidth <= b.clientWidth + 1)));
  await shot('narrow');

  assert.deepEqual(errors, []);
  await page.close();
  console.log(`Sync UI passed (${lang})`);
}

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH });
  try {
    await Promise.all(['ko', 'en'].map(lang => test(browser, lang)));
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
