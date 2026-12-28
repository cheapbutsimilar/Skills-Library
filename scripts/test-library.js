// 라이브러리 화면 검사: 즐겨찾기·별/체크박스 정렬·우클릭 메뉴·카테고리·오래 안 쓴 스킬 사유·단축키.
// 미리보기 서버(npm run preview)와 Playwright로 돌려요 (preview.js와 같아요).
const assert = require('node:assert/strict');
const { chromium } = require('playwright');

const TXT = {
  ko: { dead: /마지막 발동 \d+일 전 \(기준: 30일 이상\)/, never: /발동 기록 없음/, none: '미분류', uses: '최근 30일 발동 0회', imp: '가져오기', elsewhere: '다른 에이전트에서 썼는지는 알 수 없어요' },
  en: { dead: /Last used \d+ days ago \(threshold: 30 days or more\)/, never: /No invocation in/, none: 'Uncategorized', uses: '0 uses in the last 30 days', imp: 'Import', elsewhere: 'use in other agents is unknown' },
};

async function test(page, lang) {
  const T = TXT[lang];
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  const base = process.env.BASE || 'http://127.0.0.1:5199';
  await page.goto(`${base}/dashboard/index.html?lang=${lang}`);
  await page.locator('[data-act="goto"][data-arg="library"]').first().click();
  await page.waitForFunction(() => window.__SL.S.health);
  const tile = slug => page.locator(`.pick-tile[data-pick="${slug}"]`);
  const skill = slug => page.evaluate(x => window.__SL.S.snap.skills.find(s => s.slug === x), slug);
  const until = (fn, arg) => page.waitForFunction(fn, arg);
  const slugs = await page.locator('.pick-tile').evaluateAll(els => els.map(e => e.dataset.pick));
  const favs = await page.evaluate(() => window.__SL.S.snap.skills.filter(s => s.favorite).map(s => s.slug));
  const plain = slugs.filter(x => !favs.includes(x));
  assert.ok(favs.length && plain.length >= 3);
  const [a, b, c] = plain;

  // ── 별 ↔ 체크박스: 세로 중심이 같고, 제목 줄과도 같아요 ──
  const centers = await page.locator('.pick-tile').evaluateAll(els => els.map(el => {
    const mid = q => { const r = el.querySelector(q).getBoundingClientRect(); return r.top + r.height / 2; };
    return { star: mid('.fav'), svg: mid('.fav svg'), check: mid('.pick-check'), title: mid('.top') };
  }));
  for (const m of centers) for (const k of ['svg', 'check', 'title']) assert.ok(Math.abs(m.star - m[k]) < 0.01, JSON.stringify(m));

  // ── 호버 전후로 아무것도 움직이지 않아요 ──
  const layout = slug => tile(slug).evaluate(el => [el, ...el.querySelectorAll('*')].map(x => { const r = x.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; }));
  const shown = (slug, q) => tile(slug).locator(q).evaluate(el => getComputedStyle(el).opacity);
  for (const slug of [favs[0], a]) {
    await page.mouse.move(2, 400);
    const before = await layout(slug);
    assert.equal(await shown(slug, '.fav'), slug === a ? '0' : '1');
    assert.equal(await shown(slug, '.pick-check'), '0');
    await tile(slug).hover();
    assert.equal(await shown(slug, '.fav'), '1');
    assert.equal(await shown(slug, '.pick-check'), '1');
    assert.deepEqual(await layout(slug), before);
  }

  // ── 별 한 번으로 즐겨찾기, 상세 화면으로 넘어가지 않아요 ──
  await tile(a).locator('.fav').click();
  await until(x => window.__SL.S.snap.skills.find(s => s.slug === x).favorite, a);
  assert.equal(await page.evaluate(() => window.__SL.S.page), 'library');
  await tile(a).locator('.fav').click();
  await until(x => !window.__SL.S.snap.skills.find(s => s.slug === x).favorite, a);

  // ── 카드 아래쪽: 보안 검사는 늘 오른쪽 끝, 정리할 거리는 왼쪽. 최소 창(900px)부터 상태는 숨거나 겹치지 않아요 ──
  for (let width = 900; width <= 1700; width += 20) {
    await page.setViewportSize({ width, height: 900 });
    const metas = await page.locator('.skill').evaluateAll(els => els.map(el => {
      const box = x => x.getBoundingClientRect(), c = box(el), s = box(el.querySelector('.tag.sec')), row = box(el.querySelectorAll('.m-row')[1]);
      const tags = [...el.querySelectorAll('.m-state .tag')].map(x => { const r = box(x); return { t: x.innerText, r: r.right, top: r.top, bottom: r.bottom }; });
      return { slug: el.id, h: c.height, right: c.right - s.right, tags, sec: s.left,
        lost: tags.filter(x => x.r > s.left || x.top < row.top - 0.5 || x.bottom > row.bottom + 0.5).map(x => x.t), sticks: el.scrollWidth - el.clientWidth,
        cut: [...el.querySelectorAll('.m-tags > span, .m-date > span')].filter(x => { const r = box(x), p = box(x.parentElement); return r.top < p.bottom - 1 && (r.left < p.left - 0.5 || r.right > p.right + 0.5); }).map(x => x.innerText) };
    }));
    for (const m of metas) {
      assert.ok(Math.abs(m.right - metas[0].right) < 0.01 && !m.lost.length && !m.cut.length && m.sticks <= 0, `${width} ${JSON.stringify(m)}`);
      if (width >= 1240) assert.ok(Math.abs(m.h - metas[0].h) < 0.01, `${width} ${JSON.stringify(m)}`);
    }
  }
  await page.setViewportSize({ width: 1340, height: 860 });
  assert.ok(!/죽은|\bdead\b/i.test(await page.locator('body').innerText()));

  // ── 오래 안 쓴 스킬: 배지 툴팁과 상세 화면 근거 ──
  const deadList = await page.evaluate(() => window.__SL.S.health.skills.filter(x => x.verdict === 'dead').map(x => ({ slug: x.slug, last: x.reasons[0].actual })));
  assert.ok(deadList.some(x => x.last != null) && deadList.some(x => x.last == null));
  for (const d of deadList) {
    const tip = await tile(d.slug).locator('.tag.idle').getAttribute('title');
    assert.match(tip, d.last == null ? T.never : T.dead);
    assert.ok(tip.includes(T.uses));
    const other = await page.evaluate(x => Object.entries(window.__SL.S.snap.skills.find(s => s.slug === x).installs).some(([id, st]) => id !== 'claude-code' && st !== 'notInstalled'), d.slug);
    assert.equal(tip.includes(T.elsewhere), other, tip);
  }
  const dead = deadList.find(x => x.last != null).slug;
  await page.evaluate(x => window.__SL.openSkill(x), dead);
  assert.match(await page.locator('.hline').first().innerText(), T.dead);
  assert.equal(await page.locator('.why tbody tr').count(), 5);
  const whyText = await page.locator('.why').innerText();
  assert.ok(whyText.includes(T.uses));
  console.log(`  dead (${lang}): ${whyText.replace(/\s*\n\s*/g, ' | ').replace(/\t/g, ' → ')}`);
  await page.evaluate(() => window.__SL.goto('library'));

  // ── 단축키: 영문·한글·조합 중 모두 같은 키 자리로 ──
  const focused = () => page.evaluate(() => document.activeElement.id);
  const press = init => page.evaluate(i => {
    if (document.activeElement) document.activeElement.blur();
    const e = new KeyboardEvent('keydown', Object.assign({ bubbles: true, cancelable: true }, i));
    document.body.dispatchEvent(e);
    return e.defaultPrevented;
  }, init);
  const F = { code: 'KeyF', shiftKey: true, altKey: true };
  for (const extra of [{ key: 'F' }, { key: 'ㄹ' }, { key: 'Process', keyCode: 229 }, { key: 'ㄹ', isComposing: true }, { key: 'Ï' }]) {
    assert.ok(await press({ ...F, ...extra }), JSON.stringify(extra));
    await until(() => document.activeElement.id === 'q');
  }
  await page.evaluate(() => window.__SL.goto('overview'));
  await page.keyboard.press('Shift+Alt+KeyF');
  await until(() => window.__SL.S.page === 'library' && document.activeElement.id === 'q');
  // 예전 키와 비슷한 조합은 받지 않아요.
  assert.equal(await press({ code: 'KeyK', key: 'k', ctrlKey: true, altKey: true }), false);
  assert.equal(await press({ code: 'KeyF', key: 'F', shiftKey: true }), false);
  assert.notEqual(await focused(), 'q');
  // Ctrl+N → 링크·코드 가져오기. 한글 상태에서도 열려요.
  for (const key of ['n', 'ㅜ', 'Process']) {
    assert.ok(await press({ code: 'KeyN', key, ctrlKey: true }));
    assert.equal(await page.locator('.modal h3').innerText(), T.imp);
    assert.ok(await page.locator('.modal .chips.ex').isVisible());
    await page.keyboard.press('Escape');
    await page.locator('.modal').waitFor({ state: 'detached' });
  }
  const hint = await page.locator('.side-foot .hint').innerText();
  assert.ok(hint.includes('Shift+Alt+F') && hint.includes('Ctrl+N'), hint);
  // 빈 스킬 만들기는 사이드바에서 열어요.
  await page.locator('.hint-act').click();
  await page.locator('#new-name').waitFor();
  await page.locator('[data-act="createCancel"]').click();

  // ── 카테고리: 만들기, 겹치는 이름, 색 ──
  const chip = id => page.locator(`[data-cat-id="${id}"]`);
  const cats = () => page.evaluate(() => window.__SL.S.snap.categories.map(x => x.name));
  const idOf = name => page.evaluate(n => window.__SL.S.snap.categories.find(x => x.name === n).id, name);
  const create = async name => { await page.locator('#modal-input').fill(name); await page.locator('#modal-ok').click(); };
  await page.locator('[data-act="catNew"]').click();
  await page.locator('.color').nth(2).click();
  await create('Docs');
  await until(() => window.__SL.S.snap.categories.length === 1);
  await page.locator('[data-act="catNew"]').click();
  await create('docs');
  await page.locator('#toast.bad.show').waitFor();
  await page.waitForFunction(() => document.getElementById('modal-input')?.value === 'docs');
  await create('Work');
  await until(() => window.__SL.S.snap.categories.length === 2);
  assert.deepEqual(await cats(), ['Docs', 'Work']);
  const docs = await idOf('Docs'), work = await idOf('Work');

  // ① 우클릭 메뉴
  await tile(a).click({ button: 'right' });
  assert.equal(await page.locator('#menu .mi').count(), 4);
  await page.locator('#menu .mi').nth(1).click();
  await page.locator('#menu .mi', { hasText: 'Docs' }).click();
  await until(([x, id]) => window.__SL.S.snap.skills.find(s => s.slug === x).category === id, [a, docs]);
  assert.equal(await page.evaluate(() => window.__SL.S.page), 'library');
  // Esc와 바깥 클릭으로 닫혀요. 바깥 클릭이 카드를 열지 않게 빈 곳을 눌러요.
  await tile(b).click({ button: 'right' });
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Escape');
  assert.ok(await page.locator('#menu').isHidden());
  await tile(b).click({ button: 'right' });
  await page.locator('#menu .mi').first().click();
  await until(x => window.__SL.S.snap.skills.find(s => s.slug === x).favorite, b);
  await tile(b).locator('.fav').click();
  await until(x => !window.__SL.S.snap.skills.find(s => s.slug === x).favorite, b);

  // ② 끌어서 칩에 놓기 (건강 리포트가 다시 그려도 놓치지 않아요)
  const drag = async (from, to, { mid } = {}) => {
    await from.evaluate(el => el.scrollIntoView({ block: 'nearest' }));
    const f = await from.boundingBox();
    await page.mouse.move(f.x + Math.min(40, f.width / 2), f.y + Math.min(20, f.height / 2));
    await page.mouse.down();
    await page.mouse.move(f.x + 60, f.y + 40, { steps: 3 });
    if (mid) await mid();
    const r = await to.boundingBox();
    await page.mouse.move(r.x + r.width * 0.8, r.y + r.height / 2, { steps: 5 });
    await page.mouse.up();
  };
  await drag(tile(b), chip(work), { mid: async () => { await page.evaluate(() => window.__SL.render()); assert.equal(await page.locator('.drag-ghost').innerText(), b); } });
  await until(([x, id]) => window.__SL.S.snap.skills.find(s => s.slug === x).category === id, [b, work]);
  assert.equal(await page.locator('.drag-ghost, .drop-on, .pick-box').count(), 0);
  assert.equal(await page.evaluate(() => window.__SL.S.page), 'library');
  // Esc로 취소하면 그대로예요.
  await drag(tile(b), chip(docs), { mid: () => page.keyboard.press('Escape') });
  assert.equal((await skill(b)).category, work);
  // Shift로 끌면 예전처럼 상자로 골라요.
  await page.keyboard.down('Shift');
  const box = await tile(a).boundingBox();
  await page.mouse.move(box.x + 30, box.y + 50);
  await page.mouse.down();
  await page.mouse.move(box.x + 80, box.y + 70, { steps: 4 });
  assert.ok(await page.locator('.pick-box').isVisible());
  await page.mouse.up();
  await page.keyboard.up('Shift');
  assert.equal(await page.locator('.picked').count(), 1);
  await page.keyboard.press('Escape');

  // ③ 여러 개 골라서 한 번에: 즐겨찾기, 카테고리
  await tile(b).locator('.pick-check').click();
  await tile(c).locator('.pick-check').click();
  await page.locator('[data-act="favPicked"]').click();
  await until(xs => xs.every(x => window.__SL.S.snap.skills.find(s => s.slug === x).favorite), [b, c]);
  await page.locator('[data-act="favPicked"]').click();
  await until(xs => xs.every(x => !window.__SL.S.snap.skills.find(s => s.slug === x).favorite), [b, c]);
  await page.locator('[data-act="catPicked"]').click();
  await page.locator('#menu .mi', { hasText: 'Docs' }).click();
  await until(([xs, id]) => xs.every(x => window.__SL.S.snap.skills.find(s => s.slug === x).category === id), [[b, c], docs]);
  await page.keyboard.press('Escape');

  // ── AND 필터: 카테고리 ∩ 검색어 ∩ 상태 탭, 즐겨찾기가 먼저 ──
  const seen = () => page.locator('.pick-tile').evaluateAll(els => els.map(e => e.dataset.pick));
  await chip(docs).click();
  assert.deepEqual((await seen()).sort(), [a, b, c].sort());
  await tile(c).locator('.fav').click();
  await until(x => document.querySelector('.pick-tile').dataset.pick === x, c);
  await page.keyboard.press('Shift+Alt+KeyF');
  await page.keyboard.type(b);
  await until(x => { const q = [...document.querySelectorAll('.pick-tile')]; return q.length === 1 && q[0].dataset.pick === x; }, b);
  assert.ok(await chip(docs).evaluate(el => el.classList.contains('on')));
  await page.locator('#q').fill('');
  await page.locator('[data-seg="filter"][data-v="none"]').click();
  const want = await page.evaluate(id => window.__SL.S.snap.skills.filter(s => s.category === id
    && window.__SL.S.snap.targets.filter(x => x.enabled).every(x => s.installs[x.id] === 'notInstalled')).map(s => s.slug).sort(), docs);
  assert.deepEqual((await seen()).sort(), want);
  await page.locator('[data-seg="filter"][data-v="all"]').click();
  await page.locator('[data-act="catFilter"][data-arg="none"]').click();
  assert.deepEqual((await seen()).sort(), slugs.filter(x => ![a, b, c].includes(x)).sort());
  await page.locator('[data-act="catFilter"][data-arg=""]').click();
  assert.equal((await seen()).length, slugs.length);

  // ── 순서 바꾸기: 끌기와 메뉴 ──
  await drag(chip(docs), chip(work));
  await until(() => window.__SL.S.snap.categories[0].name === 'Work');
  await chip(docs).click({ button: 'right' });
  await page.locator('#menu .mi').nth(1).click();
  await until(() => window.__SL.S.snap.categories[0].name === 'Docs');
  // ── 이름 바꾸기 ──
  await chip(docs).click();
  await page.locator('[data-act="catMenu"]').click();
  await page.locator('#menu .mi').first().click();
  await create('Writing');
  await until(() => window.__SL.S.snap.categories[0].name === 'Writing');
  assert.equal((await skill(a)).category, docs);

  // ── 휴지통에 다녀와도 따라가고, 복제·상세 화면 칩도 돼요 ──
  await page.locator('[data-act="catFilter"][data-arg=""]').click();
  await page.evaluate(x => window.__SL.openSkill(x), a);
  assert.match(await page.locator('#cat-chip').innerText(), /Writing/);
  await page.locator('#cat-chip').click();
  await page.locator('#menu .mi', { hasText: 'Work' }).click();
  await until(() => /Work/.test(document.getElementById('cat-chip').innerText));
  await page.evaluate(() => window.__SL.goto('library'));

  // ── 삭제: 안에 있던 스킬은 미분류로 ──
  await chip(docs).click({ button: 'right' });
  await page.locator('#menu .mi.danger').click();
  await page.locator('#modal-ok').click();
  await until(() => window.__SL.S.snap.categories.length === 1);
  assert.equal((await seen()).length, slugs.length);
  assert.deepEqual([(await skill(a)).category, (await skill(b)).category], [work, null]);

  assert.deepEqual(errors, []);
  console.log(`Library UI passed (${lang})`);
}

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH });
  try {
    await Promise.all(['ko', 'en'].map(async lang => {
      const page = await browser.newPage({ viewport: { width: 1340, height: 860 } });
      page.setDefaultTimeout(5000);
      await test(page, lang);
    }));
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
