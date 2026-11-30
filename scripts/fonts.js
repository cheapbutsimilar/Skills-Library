/* 미리보기 스크린샷·데모 GIF에 넣을 @font-face CSS를 만들어요.
   이 저장소는 Pretendard·JetBrains Mono를 함께 넣지 않아요. 리눅스에서 찍으면
   글꼴이 없어 제목이 세리프로 떨어지거나 한글이 뭉개지므로, `~/.fonts`(또는 FONTS_DIR)
   에 있는 글꼴 파일을 페이지에 끼워 넣어요. 없으면 빈 문자열 → 시스템 글꼴. */
const path = require('path');
const fs = require('fs');
const os = require('os');

const SANS_WEIGHTS = [['Regular', 400], ['Medium', 500], ['SemiBold', 600], ['Bold', 700]];
const MONO_WEIGHTS = [['Regular', 400], ['Bold', 700]];

/** 글꼴 폴더들에서 파일을 찾아요. FONTS_DIR → scripts/fonts → ~/.fonts */
function fontDirs() {
  return [process.env.FONTS_DIR, path.join(__dirname, 'fonts'), path.join(os.homedir(), '.fonts')].filter(Boolean);
}

function findFile(names) {
  for (const dir of fontDirs()) {
    for (const name of names) {
      const p = path.join(dir, name);
      if (fs.existsSync(p)) return p;
    }
  }
  return null;
}

function fontCss(log = () => {}) {
  const faces = [];
  let sans = 0;
  for (const [weightName, weight] of SANS_WEIGHTS) {
    const file = findFile([`Pretendard-${weightName}.otf`, `Pretendard-${weightName}.ttf`]);
    if (!file) continue;
    sans++;
    const b64 = fs.readFileSync(file).toString('base64');
    // 앱 기본 글꼴 이름이 "Pretendard Variable" 이라 그 이름으로도 등록해요
    for (const family of ['Pretendard Variable', 'Pretendard']) {
      faces.push(`@font-face{font-family:"${family}";src:url(data:font/otf;base64,${b64});font-weight:${weight};font-style:normal;font-display:block}`);
    }
  }
  let mono = 0;
  for (const [weightName, weight] of MONO_WEIGHTS) {
    const file = findFile([`JetBrainsMono-${weightName}.ttf`, `JetBrainsMono-${weightName}.otf`]);
    if (!file) continue;
    mono++;
    const b64 = fs.readFileSync(file).toString('base64');
    faces.push(`@font-face{font-family:"JetBrains Mono";src:url(data:font/ttf;base64,${b64});font-weight:${weight};font-style:normal;font-display:block}`);
  }
  if (!sans) log('! Pretendard를 찾지 못했어요 — 시스템 글꼴로 찍어요 (FONTS_DIR로 알려 주세요)');
  return faces.join('\n');
}

module.exports = { fontCss, findFile };
