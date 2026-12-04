/* README·검토용 스크린샷. 미리보기 서버를 띄우고 모든 페이지를 영어·한국어로 찍어요.
   npm run screenshots            → docs/screenshots/*.png (영어), docs/screenshots/ko/*.png (한국어)
   BASE=http://127.0.0.1:5199 node scripts/preview.js   (이미 띄운 서버 사용)
   LANGS=en node scripts/preview.js                     (한 언어만)
   SHOTS=share node scripts/preview.js                  (일부 화면만)
   FONTS_DIR=~/.fonts node scripts/preview.js           (Pretendard·JetBrains Mono가 있는 폴더) */
const { spawn } = require('child_process');
const path = require('path');
const fs = require('fs');
const { chromium } = require('playwright');
const { fontCss } = require('./fonts');

const ROOT = path.join(__dirname, '..');
const OUT = process.env.OUT || path.join(ROOT, 'docs', 'screenshots');
const LANGS = (process.env.LANGS || 'en,ko').split(',');
const BASE = process.env.BASE || 'http://127.0.0.1:5199';
const SCALE = Number(process.env.SCALE || 2);

async function waitUp(url, ms = 120000) {
  const t0 = Date.now();
  while (Date.now() - t0 < ms) {
    try { const r = await fetch(url); if (r.ok) return; } catch (e) { /* 아직 */ }
    await new Promise(r => setTimeout(r, 400));
  }
  throw new Error('미리보기 서버가 뜨지 않았어요');
}

(async () => {
  let server = null;
  if (!process.env.BASE) {
    server = spawn('cargo', ['run', '-q', '-p', 'skillslib-devserver'], { cwd: ROOT, stdio: 'inherit' });
  }
  try {
    await waitUp(BASE + '/dashboard/index.html');
    const browser = await chromium.launch();
    const errors = [];
    const shots = [
      ['overview', 'dark', s => s.goto('overview')],
      ['library', 'dark', s => s.goto('library')],
      ['skill-install', 'dark', s => s.openSkill('commit-message')],
      ['skill-edit', 'dark', s => s.openSkill('api-docs', 'edit')],
      ['skill-files', 'dark', s => s.openSkill('pdf-tools', 'files')],
      ['diff', 'dark', s => s.openDiff('code-review-ko', 'claude-code')],
      ['github-import', 'dark', s => { s.goto('library'); setTimeout(() => s.importGithub('https://github.com/anthropics/skills/tree/main/skills/pdf'), 50); }],
      ['share', 'dark', s => { s.goto('library'); setTimeout(() => s.openShare(), 50); setTimeout(() => { const b = document.querySelector('[data-act="shareNow"]'); if (b) b.click(); }, 250); }, 1600],
      ['cleanup', 'dark', s => s.openCleanup()],
      ['targets', 'dark', s => s.goto('targets')],
      ['health', 'dark', s => s.goto('health')],
      ['look', 'dark', s => s.goto('look')],
      ['alerts', 'dark', s => s.goto('alerts')],
      ['general', 'dark', s => s.goto('general')],
      ['overview-light', 'light', s => s.goto('overview')],
      ['library-light', 'light', s => s.goto('library')],
    ].filter(([name]) => !process.env.SHOTS || process.env.SHOTS.split(',').map(x => x.trim()).includes(name));
    const css = fontCss(msg => console.warn(msg));
    for (const lang of LANGS) {
      const out = lang === 'en' ? OUT : path.join(OUT, lang);
      fs.mkdirSync(out, { recursive: true });
      for (const [name, mode, act, wait = 400] of shots) {
        const page = await browser.newPage({ viewport: { width: 1060, height: 720 }, deviceScaleFactor: SCALE, locale: lang === 'ko' ? 'ko-KR' : 'en-US' });
        page.on('pageerror', e => errors.push(`${lang}/${name}: ${e.message}`));
        page.on('console', m => { if (m.type() === 'error') errors.push(`${lang}/${name}: ${m.text()}`); });
        await page.goto(`${BASE}/dashboard/index.html?mode=${mode}&lang=${lang}&sharecode=AB3K9MZ`);
        await page.waitForFunction(() => window.__SL && window.__SL.S.snap && window.__SL.S.lang);
        if (css) { await page.addStyleTag({ content: css }); await page.evaluate(() => document.fonts.ready); }
        await page.evaluate(`(${act.toString()})(window.__SL)`);
        await page.waitForTimeout(wait);
        await page.screenshot({ path: path.join(out, `${name}.png`) });
        await page.close();
      }
    }
    await browser.close();
    if (errors.length) { console.error(errors.join('\n')); process.exitCode = 1; }
    console.log(`스크린샷 ${shots.length * LANGS.length}장 → ${OUT}`);
  } finally {
    if (server) server.kill();
  }
})().catch(e => { console.error(e); process.exit(1); });
