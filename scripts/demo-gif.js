/* README 데모 GIF (docs/screenshots/demo.gif, demo-ko.gif — 25fps).
   미리보기 서버의 실제 화면을 프레임마다 찍어서 만들어요. 정지 화면을 그대로 담는 대신
   카메라처럼 확대·패닝하고 장면을 끊어 가며 훑어요:
   라이브러리 → GitHub 주소로 가져오기 → 켜진 에이전트 전부에 한 번에 설치 →
   설치본이 바뀐 스킬의 차이 비교·덮어쓰기 → 7자리 공유 코드 만들고 복사.

     npm run demo                                   (미리보기 서버를 띄워서 찍어요, ffmpeg 필요)
     BASE=http://127.0.0.1:5199 node scripts/demo-gif.js
     LANG_UI=ko OUT=docs/screenshots/demo-ko.gif node scripts/demo-gif.js

   카메라는 페이지 전체(body)에 scale·translate를 걸어서 만들어요. 잘라서 찍는 게 아니라
   확대된 화면을 다시 그리기 때문에 글자가 뭉개지지 않아요.
   글꼴: 이 저장소는 Pretendard·JetBrains Mono를 함께 넣지 않아요. 리눅스에서 찍을 때
   글자가 뭉개지지 않도록 `~/.fonts`(또는 FONTS_DIR)에 있는 글꼴을 페이지에 넣어 그려요.
   없으면 시스템 글꼴로 찍고 경고만 남겨요.
   gifsicle이 있으면 마지막에 --lossy로 한 번 더 다듬어 1/3쯤 작게 만들어요(없으면 ffmpeg 결과 그대로). */
const { spawn, execFileSync } = require('child_process');
const path = require('path');
const fs = require('fs');
const os = require('os');
const { chromium } = require('playwright');
const { fontCss } = require('./fonts');

const ROOT = path.join(__dirname, '..');
const BASE = process.env.BASE || 'http://127.0.0.1:5199';
const OUT = process.env.OUT || path.join(ROOT, 'docs', 'screenshots', 'demo.gif');
const LANG = process.env.LANG_UI || 'en';
const FPS = Number(process.env.FPS || 25);
const W = 1060, H = 720;              // 미리보기 창 크기(CSS px)
const GIF_W = Number(process.env.GIF_W || 960);
const DSF = Number(process.env.DSF || 2);   // 확대해도 글자가 살아 있도록 2배로 찍어요
const MAX_Z = 1.7;
const SHARE_CODE = 'AB3K9MZ';         // 데모에서 늘 같은 코드가 나오게 (mock-api의 ?sharecode)

async function waitUp(url, ms = 120000) {
  const t0 = Date.now();
  while (Date.now() - t0 < ms) {
    try { const r = await fetch(url); if (r.ok) return; } catch (e) { /* 아직 */ }
    await new Promise(r => setTimeout(r, 400));
  }
  throw new Error('미리보기 서버가 뜨지 않았어요');
}

const ease = x => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);   // 카메라: 천천히 시작해 천천히 멈춤
const easeOut = x => 1 - Math.pow(1 - x, 3);                                     // 커서: 빠르게 출발해 부드럽게 도착
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));

/** gifsicle 실행 파일을 찾아요 (GIFSICLE 환경변수 → node_modules/.bin → PATH). 없으면 null. */
function findGifsicle() {
  const cands = [process.env.GIFSICLE, path.join(ROOT, 'node_modules', '.bin', 'gifsicle')].filter(Boolean);
  for (const c of cands) {
    try { execFileSync(c, ['--version'], { stdio: 'ignore' }); return c; } catch (e) { /* 다음 후보 */ }
  }
  try { execFileSync('gifsicle', ['--version'], { stdio: 'ignore' }); return 'gifsicle'; } catch (e) { return null; }
}

(async () => {
  let server = null;
  if (!process.env.BASE) server = spawn('cargo', ['run', '-q', '-p', 'skillslib-devserver'], { cwd: ROOT, stdio: 'inherit' });
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sl-demo-'));
  let n = 0;
  try {
    await waitUp(BASE + '/dashboard/index.html');
    const browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: W, height: H }, deviceScaleFactor: DSF, locale: LANG === 'ko' ? 'ko-KR' : 'en-US' });
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    await page.goto(`${BASE}/dashboard/index.html?mode=dark&lang=${LANG}&demo=1&nolegacy=1&sharecode=${SHARE_CODE}`);
    await page.waitForFunction(() => window.__SL && window.__SL.S.snap && window.__SL.S.lang);

    // 글꼴을 먼저 넣고, 다 불러올 때까지 기다려요.
    await page.addStyleTag({ content: fontCss(msg => console.warn(msg)) });
    await page.addStyleTag({ content: 'html,body{font-family:"Pretendard Variable",Pretendard,system-ui,sans-serif}.mono,.share-code,.path,.skill .nm,.page-head h1.mono,.tbl td.nm small{font-family:"JetBrains Mono",ui-monospace,monospace}' });
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(250);

    // 화면에 보이는 커서 (스크린샷에는 실제 마우스가 안 찍혀요)
    await page.evaluate(() => {
      const c = document.createElement('div');
      c.id = 'demo-cursor';
      c.innerHTML = '<svg width="24" height="24" viewBox="0 0 22 22"><path d="M3 2l15 9-6.5 1.6L8.2 19z" fill="#fff" stroke="#111" stroke-width="1.4" stroke-linejoin="round"/></svg><i></i>';
      Object.assign(c.style, { position: 'absolute', left: '0', top: '0', zIndex: 99999, pointerEvents: 'none', transform: 'translate(530px, 420px)' });
      const ring = c.querySelector('i');
      Object.assign(ring.style, { position: 'absolute', left: '-12px', top: '-12px', width: '28px', height: '28px', borderRadius: '50%', border: '2px solid #8B7CF6', opacity: '0', transform: 'scale(.4)' });
      document.body.appendChild(c);
      window.__cur = { x: 530, y: 420 };
      window.__setCur = (x, y, ring) => {
        window.__cur = { x, y };
        c.style.transform = `translate(${x}px, ${y}px)`;
        const r = c.querySelector('i');
        r.style.opacity = ring ? String(1 - ring) : '0';
        r.style.transform = `scale(${0.4 + (ring || 0) * 1.2})`;
      };
    });

    // ── 카메라 ────────────────────────────────────────────────────────────────
    // cam = 화면 한가운데로 올 지점(페이지 좌표) + 확대 배율.
    const cam = { x: W / 2, y: H / 2, z: 1 };
    const applyCam = () => page.evaluate(([W, H, cx, cy, z]) => {
      const b = document.body.style;
      b.transformOrigin = '0 0';
      b.transform = `translate(${W / 2 - cx * z}px, ${H / 2 - cy * z}px) scale(${z})`;
      // body가 움직여도 화면 밖으로 새지 않게
      document.documentElement.style.overflow = 'hidden';
    }, [W, H, cam.x, cam.y, cam.z]);
    // 화면 좌표 → 페이지 좌표 (커서를 페이지 좌표로 다뤄서 카메라가 움직여도 따라가요)
    const toPage = (s, c = cam) => ({ x: (s.x - W / 2) / c.z + c.x, y: (s.y - H / 2) / c.z + c.y });

    const frame = async () => {
      await applyCam();
      await page.screenshot({ path: path.join(dir, `f${String(n).padStart(5, '0')}.png`) });
      n++;
    };
    /** 같은 화면을 secs 동안 (프레임을 복사해서 싸게) */
    const hold = async (secs = 0.3) => {
      const count = Math.round(secs * FPS);
      if (count <= 0) { await frame(); return; }
      await frame();
      for (let i = 1; i < count; i++) {
        fs.copyFileSync(path.join(dir, `f${String(n - 1).padStart(5, '0')}.png`), path.join(dir, `f${String(n).padStart(5, '0')}.png`));
        n++;
      }
    };
    /** 실제 시간이 흘러야 하는 구간(모달이 열리고, 토스트가 뜨고, 설치가 끝나는)은 초당 40ms씩 기다리며 찍어요 */
    const live = async secs => {
      const count = Math.max(1, Math.round(secs * FPS));
      for (let i = 0; i < count; i++) { await page.waitForTimeout(40); await frame(); }
    };
    /** 카메라 이동 */
    const camTo = async (to, secs = 0.6, fn = ease) => {
      const from = { ...cam };
      const target = { x: to.x == null ? from.x : to.x, y: to.y == null ? from.y : to.y, z: clamp(to.z == null ? from.z : to.z, 1, MAX_Z) };
      const steps = Math.max(1, Math.round(secs * FPS));
      for (let i = 1; i <= steps; i++) {
        const k = fn(i / steps);
        cam.x = from.x + (target.x - from.x) * k;
        cam.y = from.y + (target.y - from.y) * k;
        cam.z = from.z + (target.z - from.z) * k;
        await frame();
      }
    };
    /** 요소를 화면에 보이게 한 뒤, 지금 카메라 기준 화면 좌표와 페이지 좌표를 재요 */
    const boxOf = async sel => {
      const el = await page.waitForSelector(sel, { state: 'visible' });
      await el.scrollIntoViewIfNeeded();
      await page.waitForTimeout(50);
      const b = await el.boundingBox();
      const screen = { x: b.x + b.width / 2, y: b.y + b.height / 2 };
      return { screen, page: toPage(screen) };
    };
    /** 커서 이동 (카메라는 그대로) */
    const cursorTo = async (p, secs = 0.5) => {
      const from = await page.evaluate(() => window.__cur);
      const steps = Math.max(1, Math.round(secs * FPS));
      for (let i = 1; i <= steps; i++) {
        const k = easeOut(i / steps);
        const x = from.x + (p.x - from.x) * k, y = from.y + (p.y - from.y) * k;
        await page.evaluate(([x, y]) => window.__setCur(x, y), [x, y]);
        await frame();
      }
      return p;
    };
    /** 커서를 올리고 클릭 — 클릭 좌표는 클릭 직전에 다시 재서 어긋나지 않게 해요 */
    const press = async (sel, after = 0.35) => {
      const b = await boxOf(sel);
      const p = b.page, s = b.screen;
      await cursorTo(p, 0.22);
      for (const r of [0.12, 0.35]) { await page.evaluate(([x, y, r]) => window.__setCur(x, y, r), [p.x, p.y, r]); await frame(); }
      await page.mouse.click(s.x, s.y);
      await page.evaluate(([x, y, r]) => window.__setCur(x, y, r), [p.x, p.y, 0.8]);
      await frame();
      await page.evaluate(([x, y]) => window.__setCur(x, y), [p.x, p.y]);
      await live(after);
    };
    /** 컨테이너(.main) 스크롤을 부드럽게 */
    const scrollMain = async (top, secs = 0.8) => {
      const from = await page.evaluate(() => document.querySelector('.main').scrollTop);
      const steps = Math.max(1, Math.round(secs * FPS));
      for (let i = 1; i <= steps; i++) {
        const k = ease(i / steps);
        await page.evaluate(v => { document.querySelector('.main').scrollTop = v; }, from + (top - from) * k);
        await frame();
      }
    };
    const mainTop = () => page.evaluate(() => document.querySelector('.main').scrollTop);
    /** 글자를 빠르게 (n글자마다 한 프레임) */
    const typeText = async (text, per = 2) => {
      for (let i = 0; i < text.length; i++) {
        await page.keyboard.type(text[i]);
        if (i % per === per - 1) await frame();
      }
    };

    // ── 1막: 라이브러리 ────────────────────────────────────────────────────────
    await page.evaluate(() => window.__SL.goto('library'));
    await live(0.3);
    await camTo({ x: 660, y: 380, z: 1.15 }, 0.45);
    await hold(0.2);

    // ── 2막: GitHub 주소 하나로 가져오기 ────────────────────────────────────────
    await camTo({ x: 660, y: 195, z: 1.25 }, 0.35);
    await press('[data-act="importLink"]', 0.25);
    await camTo({ x: 530, y: 330, z: 1.45 }, 0.4);
    await typeText('https://github.com/anthropics/skills/tree/main/skills/pdf', 5);
    await hold(0.1);
    await press('#modal-ok', 0.3);
    // 가져오는 동안 → 가져온 스킬 화면이 열려요
    await live(0.5);
    await camTo({ x: 655, y: 300, z: 1.22 }, 0.3);
    await hold(0.2);

    // ── 3막: 켜진 에이전트 전부에 한 번에 설치 ───────────────────────────────────
    await page.evaluate(() => { document.querySelector('.main').scrollTop = 0; });
    await camTo({ x: 650, y: 330, z: 1.22 }, 0.35);
    await press('#install-all', 0.4);
    // 표를 위에서 아래로 천천히 훑으며 'Not installed' → 'Up to date' 확인
    await camTo({ x: 650, y: 470, z: 1.26 }, 0.3);
    await scrollMain((await mainTop()) + 120, 0.45);
    await scrollMain((await mainTop()) + 120, 0.6);
    await hold(0.25);

    // ── 4막: 설치본이 바뀐 스킬 — 차이 비교하고 덮어쓰기 ─────────────────────────
    await page.evaluate(() => window.__SL.goto('library'));
    await live(0.3);
    await camTo({ x: 660, y: 380, z: 1.15 }, 0.25);
    await press('.skill[data-arg="commit-message"]', 0.3);
    await camTo({ x: 650, y: 360, z: 1.3 }, 0.3);
    await hold(0.15);
    await press('[data-target-row="claude-code"] [data-act="diffOpen"]', 0.25);
    await camTo({ x: 530, y: 330, z: 1.16 }, 0.3);
    await hold(0.2);
    await camTo({ x: 530, y: 400, z: 1.12 }, 0.3);
    await hold(0.4);
    await press('#diff-ok', 0.3);
    // 설치본 쪽 내용이 더 많아서 롤백 확인 창이 떠요.
    await press('#modal-ok', 0.3);
    await camTo({ x: 650, y: 360, z: 1.3 }, 0.25);
    await hold(0.3);

    // ── 5막: 7자리 공유 코드 만들고 복사 ────────────────────────────────────────
    await page.evaluate(() => window.__SL.goto('library'));
    await live(0.25);
    await camTo({ x: 660, y: 195, z: 1.28 }, 0.25);
    await press('[data-act="shareOpen"]', 0.3);
    await camTo({ x: 530, y: 330, z: 1.22 }, 0.3);
    await hold(0.25);
    await press('[data-act="shareNow"]', 0.5);
    await camTo({ x: 530, y: 330, z: 1.42 }, 0.3);
    await hold(0.35);
    // 토스트가 화면 안에 들어오게 살짝 물러선 뒤 복사
    await camTo({ x: 530, y: 430, z: 1.08 }, 0.3);
    await press('[data-act="copyCode"]', 0.25);
    await hold(0.55);
    await browser.close();
    if (errors.length) throw new Error(errors.join('\n'));

    // ffmpeg: 프레임 → 팔레트 → GIF (바뀐 부분만 다시 그려서 작게)
    // gifsicle이 있으면 --lossy로 한 번 더 다듬어요 — 글자는 그대로 두고 디더 노이즈만 지워서 1/3쯤 작아져요.
    fs.mkdirSync(path.dirname(OUT), { recursive: true });
    const pal = path.join(dir, 'palette.png');
    const raw = path.join(dir, 'demo-raw.gif');
    const scale = `scale=${GIF_W}:-2:flags=area`;
    const colors = String(process.env.COLORS || 112);
    const dither = process.env.DITHER || 'none';
    execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', String(FPS), '-i', path.join(dir, 'f%05d.png'), '-vf', `${scale},palettegen=max_colors=${colors}:stats_mode=diff`, pal]);
    execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', String(FPS), '-i', path.join(dir, 'f%05d.png'), '-i', pal,
      '-lavfi', `${scale}[x];[x][1:v]paletteuse=dither=${dither}:diff_mode=rectangle`, '-r', String(FPS), raw]);
    const gifsicle = findGifsicle();
    if (gifsicle && process.env.LOSSY !== '0') {
      execFileSync(gifsicle, ['-O3', `--lossy=${process.env.LOSSY || 80}`, raw, '-o', OUT]);
    } else {
      fs.copyFileSync(raw, OUT);
      if (!gifsicle) console.log('· gifsicle이 없어 ffmpeg 결과를 그대로 써요 — `npm i -D gifsicle` 하면 훨씬 작아져요');
    }
    const kb = Math.round(fs.statSync(OUT).size / 1024);
    console.log(`${OUT} — ${n} frames, ${(n / FPS).toFixed(1)}s @ ${FPS}fps, ${kb} KB`);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
    if (server) server.kill();
  }
})().catch(e => { console.error(e); process.exit(1); });

