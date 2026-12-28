/* 대시보드. 프레임워크 없이 문자열 템플릿으로 그리고, 바뀌면 페이지 전체를 다시 그려요.
   다시 그릴 때 스크롤 위치·포커스·커서 위치를 유지해요.
   화면 글자는 모두 t(한국어 원문)으로 써요 — 영어 번역은 ui/shared/i18n-en.js (scripts/check-ui.js가 빠진 걸 찾아요). */
(function () {
  'use strict';

  const api = window.skillsLib;
  const { esc, bytes, ago, clock, debounce, accelFromEvent, accelMatches, letterKey, accelLabel, modKey } = window.SL_UTIL;
  const { I, agentBadge } = window.SL_ICONS;
  const TH = window.SL_THEME;
  const L10N = window.SL_I18N;
  const t = L10N.t;
  const $app = document.getElementById('app');
  const $modal = document.getElementById('modal-root');
  const $toast = document.getElementById('toast');
  const $drop = document.getElementById('drop');
  const $menu = document.getElementById('menu');

  const REPO_URL = 'https://github.com/cheapbutsimilar/Skills-Library';
  const SPONSOR_URL = 'https://github.com/sponsors/cheapbutsimilar';

  const S = {
    settings: null, snap: null, version: '', platform: '', release: false, update: null,
    dataDir: '', defaultLibrary: '', hotkeyError: null, firstImported: 0,
    page: 'overview', slug: null, tab: 'install', detail: null,
    draft: null, issues: null, file: null,
    q: '', tag: null, cat: null, filter: 'all', trash: [],
    creating: null, rec: false, modal: null, tagInput: '',
    diff: null, share: null, bulk: null, backup: null, sec: null, lastKey: '', lang: 'ko',
    health: null, healthBusy: false, healthAgain: false, hSort: 'cost', hDir: -1,
  };

  // ───────────────────────── 공통 조각 ─────────────────────────
  const sw = (attrs, on) => `<label class="switch"><input type="checkbox" ${attrs} ${on ? 'checked' : ''}/><span></span></label>`;
  const row = (label, sub, control) => `<div class="row"><div class="lb">${label}${sub ? `<small>${sub}</small>` : ''}</div><div class="ctl">${control}</div></div>`;
  const seg = (name, options, value) => `<div class="seg">${options.map(([v, l]) =>
    `<button data-seg="${name}" data-v="${esc(v)}" class="${String(value) === String(v) ? 'active' : ''}">${l}</button>`).join('')}</div>`;
  const btn = (act, label, { cls = '', icon = '', arg = '', arg2 = '', title = '', disabled = false, id = '' } = {}) =>
    `<button class="btn ${cls}" data-act="${act}" ${arg !== '' ? `data-arg="${esc(arg)}"` : ''} ${arg2 !== '' ? `data-arg2="${esc(arg2)}"` : ''} ${title ? `title="${esc(title)}"` : ''} ${id ? `id="${id}"` : ''} ${disabled ? 'disabled' : ''}>${icon ? I[icon] : ''}${label ? `<span>${label}</span>` : ''}</button>`;
  const issueLine = i => `<div class="${i.level === 'error' ? 'err' : 'warn'}">${i.level === 'error' ? I.alert : I.info}<span>${esc(i.msg)}</span></div>`;

  const ST = () => ({
    notInstalled: { label: t('설치 안 됨'), cls: 'muted' },
    synced: { label: t('최신'), cls: 'ok' },
    libraryNewer: { label: t('업데이트 있음'), cls: 'attn' },
    targetModified: { label: t('설치본이 바뀜'), cls: 'warn' },
    conflict: { label: t('양쪽 다 바뀜'), cls: 'crit' },
    foreign: { label: t('이름 같은 다른 스킬'), cls: 'warn' },
  });
  const ST_APP = () => ({
    notInstalled: { label: t('내보내지 않음'), cls: 'muted' },
    synced: { label: t('내보냄'), cls: 'ok' },
    libraryNewer: { label: t('내보낸 뒤 바뀜'), cls: 'attn' },
  });
  const stLabel = st => (ST()[st] || ST().notInstalled).label;
  const stTag = (st, app) => {
    const all = app ? ST_APP() : ST();
    const d = all[st] || all.notInstalled;
    return `<span class="tag ${d.cls}">${d.label}</span>`;
  };
  const isAttn = st => st === 'targetModified' || st === 'conflict' || st === 'foreign';

  // ── 확인 필요한 설치본: 어느 쪽이 더 최신인지 (판단은 Rust core의 sync::drift가 해요) ──
  const driftOf = (slug, tid) => { const s = skillBy(slug); return s && s.drift && s.drift[tid]; };
  /** 상태와 방향: '설치본이 더 최신 · 5분 전' / '라이브러리가 더 최신 · …' / '양쪽 내용 다름' */
  function syncLabel(slug, tid) {
    const st = (skillBy(slug) || { installs: {} }).installs[tid];
    const d = driftOf(slug, tid);
    if (!d) return stLabel(st);
    if (d.newer === 'installed') return `${t('설치본이 더 최신')} · ${ago(d.installed.updated)}`;
    if (d.newer === 'library') return `${t('라이브러리가 더 최신')} · ${ago(d.library.updated)}`;
    return t('양쪽 내용 다름');
  }
  function syncTag(slug, tid) {
    const st = skillBy(slug).installs[tid];
    if (!driftOf(slug, tid)) return stTag(st);
    // 양쪽 다 바뀌었거나 이름만 같은 스킬이면 방향만으로는 모자라서 옆에 같이 적어요.
    return `<span class="tag warn">${syncLabel(slug, tid)}</span>${st === 'targetModified' ? '' : ` <span class="tag muted">${stLabel(st)}</span>`}`;
  }
  /** 한쪽 요약 조각. 파일 수는 양쪽이 다를 때만 넣어요. */
  function sideFacts(d, key) {
    const x = d[key];
    return {
      time: clock(x.updated),
      size: [x.version ? 'v' + esc(x.version) : '', t('{n}줄', { n: x.lines }),
        d.library.files !== d.installed.files ? t('파일 {n}개', { n: x.files }) : ''].filter(Boolean),
    };
  }
  /** '라이브러리 51줄 (15:29) ↔ 설치본 140줄 (18:44)' */
  function driftLine(d) {
    const one = (label, key) => { const f = sideFacts(d, key); return `${label} <b>${f.size.join(' · ')}</b> (${f.time})`; };
    return `${one(t('라이브러리'), 'library')} ↔ ${one(t('설치본'), 'installed')}`;
  }
  /** 같은 스킬이 설치된 다른 곳들. `differ`는 라이브러리와 다른 곳이에요. */
  function otherCopies(slug, tid) {
    const s = skillBy(slug);
    const all = enabledTargets().filter(x => x.id !== tid && s.installs[x.id] && s.installs[x.id] !== 'notInstalled');
    return { all, differ: all.filter(x => s.installs[x.id] !== 'synced') };
  }
  function othersLine(slug, tid) {
    const { all, differ } = otherCopies(slug, tid);
    if (!all.length) return '';
    const names = (differ.length ? differ : all).map(x => `${tName(x)}: ${syncLabel(slug, x.id)}`).join('\n');
    return `<span class="others${differ.length ? ' differ' : ''}" title="${esc(names)}">${differ.length
      ? t('다른 설치 위치 {n}곳도 다름', { n: differ.length })
      : t('다른 설치 위치 {n}곳은 라이브러리와 같음', { n: all.length })}</span>`;
  }

  // 라이브러리 전체를 설치 위치 하나에 설치할 때의 숫자 (설치 안 됨 / 업데이트 있음 / 따로 바뀜)
  function bulkStats(tid) {
    const list = S.snap.skills;
    const missing = list.filter(s => !s.installs[tid] || s.installs[tid] === 'notInstalled').length;
    const updates = list.filter(s => s.installs[tid] === 'libraryNewer').length;
    const attention = list.filter(s => isAttn(s.installs[tid])).length;
    return { total: list.length, missing, updates, attention, pending: missing + updates, installed: list.length - missing };
  }

  // 기본 설치 위치 이름은 언어에 따라 바뀌어요 (Codex 예전 위치).
  const tName = tg => (tg.builtin ? t(tg.name) : tg.name);
  const enabledTargets = () => (S.snap ? S.snap.targets.filter(x => x.enabled) : []);
  const targetBy = id => S.snap && S.snap.targets.find(x => x.id === id);
  const skillBy = slug => S.snap && S.snap.skills.find(s => s.slug === slug);
  const errCount = s => s.issues.filter(i => i.level === 'error').length;
  const warnCount = s => s.issues.filter(i => i.level === 'warn').length;

  const AGENT_CHOICES = () => [
    ['claude-code', 'Claude Code'], ['codex', 'Codex'], ['gemini', 'Gemini CLI'], ['grok', 'Grok Build'],
    ['antigravity', 'Antigravity'], ['cursor', 'Cursor'], ['windsurf', 'Windsurf'],
  ];

  function toast(msg, bad) {
    $toast.textContent = msg;
    $toast.classList.toggle('bad', !!bad);
    $toast.classList.add('show');
    clearTimeout(toast.t);
    toast.t = setTimeout(() => $toast.classList.remove('show'), bad ? 4200 : 2400);
  }

  async function run(fn) {
    try {
      return await fn();
    } catch (e) {
      toast(typeof e === 'string' ? e : (e && e.message) || String(e), true);
      return undefined;
    }
  }
  const call = (cmd, args) => api.call(cmd, args);
  const take = r => { if (r && r.snapshot) S.snap = r.snapshot; return r; };
  const openUrl = url => run(() => call('open_url', { url }));
  const isMac = () => S.platform === 'macos';
  const mk = key => esc(modKey(key, S.platform));

  // ───────────────────────── 언어 ─────────────────────────
  async function applyLang(tell) {
    const l = L10N.resolve(S.settings.language);
    const changed = l !== S.lang;
    S.lang = l;
    L10N.set(l);
    staticText();
    if (tell || changed) {
      const snap = await run(() => call('set_lang', { lang: l }));
      if (snap) S.snap = snap;
    }
  }
  function staticText() {
    $drop.innerHTML = `<div class="drop-box"><b>${t('여기에 놓으면 라이브러리로 가져와요')}</b><small>${t('스킬 폴더 · ZIP · .skill · .md')}</small></div>`;
  }

  // ───────────────────────── 타이틀바·사이드바 ─────────────────────────
  function titlebar() {
    const c = S.snap ? S.snap.counts : null;
    let state = '';
    if (c) {
      if (c.updates) state = `<span class="state attn">${t('업데이트 {n}개 대기', { n: c.updates })}</span>`;
      else if (c.attention) state = `<span class="state attn">${t('확인 필요 {n}개', { n: c.attention })}</span>`;
      else state = `<span class="state" data-tauri-drag-region>${t('모두 최신 · {ago}', { ago: ago(S.snap.at) })}</span>`;
    }
    const up = S.update ? `<button class="badge-up" data-act="updatePrompt">${t('v{v} 업데이트', { v: esc(S.update.version) })}</button>` : '';
    return `<header class="titlebar" data-tauri-drag-region>
      <span class="mark" data-tauri-drag-region></span>
      <span class="app" data-tauri-drag-region>Skills Library</span>
      <span class="ver" data-tauri-drag-region>v${esc(S.version)}</span>
      <span class="drag" data-tauri-drag-region></span>
      ${state}${up}
      <button class="tb-btn" data-act="goto" data-arg="general" title="${t('설정')}">${I.gear}</button>
      <button class="tb-btn" data-act="refresh" title="${t('다시 검사')}">${I.refresh}</button>
      <span class="tb-sep win-ctl"></span>
      <button class="tb-btn win-ctl" data-act="winMin" title="${t('최소화')}">${I.min}</button>
      <button class="tb-btn win-ctl" data-act="winMax" title="${t('최대화')}">${I.max}</button>
      <button class="tb-btn close win-ctl" data-act="winClose" title="${t('닫기')}">${I.close}</button>
    </header>`;
  }

  function side() {
    const c = S.snap ? S.snap.counts : {};
    const pg = S.page === 'skill' ? 'library' : S.page === 'cleanup' ? 'overview' : S.page;
    const nav = (id, icon, label, count, hot) =>
      `<button class="nav ${pg === id ? 'active' : ''}" data-act="goto" data-arg="${id}">${I[icon]}<span class="label">${label}</span>${count ? `<span class="count ${hot ? 'hot' : ''}">${count}</span>` : ''}</button>`;
    const todo = (c.updates || 0) + (c.attention || 0);
    return `<nav class="side">
      ${nav('overview', 'overview', t('개요'), todo, todo > 0)}
      ${nav('library', 'library', t('라이브러리'), c.skills)}
      ${nav('targets', 'targets', t('설치 위치'), c.external, c.external > 0)}
      ${nav('health', 'pulse', t('스킬 건강'), S.health ? S.health.totals.dead : 0, true)}
      ${nav('look', 'look', t('테마'))}
      ${nav('alerts', 'bell', t('알림·단축키'))}
      ${nav('general', 'gear', t('일반'))}
      <div class="side-gap"></div>
      <div class="side-foot">
        <div class="mini"><span>${t('자동 동기화')}</span>${sw(`data-set="autoSync" aria-label="${t('자동 동기화')}"`, S.settings.autoSync)}</div>
        <div class="hint">
          ${S.settings.hotkeyEnabled ? `<div><span>${t('어디서든 검색')}</span><kbd>${esc(accelLabel(S.settings.hotkey, S.platform))}</kbd></div>` : `<div><span>${t('검색')}</span><kbd>/</kbd></div>`}
          <div><span>${t('링크·코드 가져오기')}</span><kbd>${mk('N')}</kbd></div>
          <button class="hint-act" data-act="createOpen"><span>${t('새 스킬')}</span>${I.plus}</button>
        </div>
        <div class="side-links">
          <button class="side-link" data-act="openRepo" title="${t('GitHub 저장소')}" aria-label="${t('GitHub 저장소')}">${I.github}<span>GitHub</span></button>
          <button class="side-link sponsor" data-act="openSponsor" title="${t('후원하기 (GitHub Sponsors)')}" aria-label="${t('후원하기 (GitHub Sponsors)')}">${I.heart}<span>${t('후원')}</span></button>
        </div>
      </div>
    </nav>`;
  }

  // ───────────────────────── 개요 ─────────────────────────
  function todoItems() {
    const items = [];
    for (const s of S.snap.skills) {
      for (const tg of enabledTargets()) {
        const st = s.installs[tg.id];
        if (st === 'libraryNewer' || isAttn(st)) items.push({ kind: 'sync', s, t: tg, st });
      }
      if (s.installs['claude-app'] === 'libraryNewer') items.push({ kind: 'app', s, st: 'libraryNewer' });
    }
    for (const tg of enabledTargets()) {
      for (const k of tg.skills) if (!k.inLibrary) items.push({ kind: 'external', t: tg, k });
    }
    for (const s of S.snap.skills) if (errCount(s)) items.push({ kind: 'error', s });
    return items;
  }

  // 설치본이 바뀐 행: 비교 · 설치본으로 갱신 · 라이브러리로 되돌리기. 더 최신인 쪽으로 맞추는 버튼을 강조해요.
  const PULL = () => ({ label: t('설치본으로 갱신'), title: t('설치본 → 라이브러리: 설치본 내용으로 라이브러리를 바꿔요 (지금 라이브러리는 휴지통에 백업)') });
  const REVERT = () => ({ label: t('라이브러리로 되돌리기'), title: t('라이브러리 → 설치본: 라이브러리 내용으로 설치본을 덮어써요 (지금 설치본은 휴지통에 백업)') });
  const newerCls = (slug, tid, side) => ((driftOf(slug, tid) || {}).newer === side ? 'primary' : '');
  const attnActions = (slug, tid) =>
    btn('diffOpen', t('비교'), { cls: 'sm', icon: 'diff', arg: slug, arg2: tid, title: t('라이브러리 원본과 설치본의 차이를 봐요') }) +
    btn('pull', PULL().label, { cls: `sm ${newerCls(slug, tid, 'installed')}`, arg: slug, arg2: tid, title: PULL().title }) +
    btn('overwrite', REVERT().label, { cls: `sm ${newerCls(slug, tid, 'library')}`, arg: slug, arg2: tid, title: REVERT().title });

  /** 확인이 필요한 설치본은 두 줄로 그려요: 이름·상태 / 양쪽 요약·버튼. `lead`는 상태 앞의 칸, `cols`는 그 개수예요. */
  function attnRow({ slug, tid, lead, cols, attrs = '', tags = '', more = '' }) {
    const d = driftOf(slug, tid);
    const pad = cols > 1 ? `<td colspan="${cols - 1}"></td>` : '';
    return `<tr ${attrs} data-attn>${lead}<td colspan="2">${syncTag(slug, tid)}${tags}</td></tr>
      <tr ${attrs} data-attn-sub>${pad}<td colspan="3"><div class="drift"><div class="note">${d ? `<span>${driftLine(d)}</span>` : ''}${othersLine(slug, tid)}</div>
        <div class="acts">${attnActions(slug, tid)}${more}</div></div></td></tr>`;
  }

  function todoRow(it) {
    if (it.kind === 'sync') {
      const attrs = `class="click" data-act="open" data-arg="${esc(it.s.slug)}"`;
      const lead = `<td>${agentBadge(it.t.agent)}</td>
        <td class="nm"><span class="mono">${esc(it.s.slug)}</span><small>${esc(tName(it.t))} · ${esc(it.t.path)}</small></td>`;
      if (isAttn(it.st)) return attnRow({ slug: it.s.slug, tid: it.t.id, lead, cols: 2, attrs });
      return `<tr ${attrs}>${lead}<td>${stTag(it.st)}</td><td><div class="acts">${btn('install', t('업데이트'), { cls: 'sm primary', arg: it.s.slug, arg2: it.t.id })}</div></td></tr>`;
    }
    if (it.kind === 'app') {
      return `<tr class="click" data-act="open" data-arg="${esc(it.s.slug)}"><td>${agentBadge('claude-app')}</td>
        <td class="nm"><span class="mono">${esc(it.s.slug)}</span><small>${t('Claude 앱 · 다시 내보내서 올려 주세요')}</small></td>
        <td>${stTag(it.st, true)}</td><td><div class="acts">${btn('exportZip', t('ZIP 내보내기'), { cls: 'sm', arg: it.s.slug })}</div></td></tr>`;
    }
    if (it.kind === 'external') {
      return `<tr><td>${agentBadge(it.t.agent)}</td>
        <td class="nm"><span class="mono">${esc(it.k.dir)}</span><small>${t('{name}에만 있어요', { name: esc(tName(it.t)) })}${it.k.description ? ' · ' + esc(it.k.description) : ''}</small></td>
        <td><span class="tag">${t('라이브러리에 없음')}</span></td><td><div class="acts">${btn('importTarget', t('라이브러리로 가져오기'), { cls: 'sm', arg: it.t.id, arg2: it.k.dir })}</div></td></tr>`;
    }
    return `<tr class="click" data-act="openEdit" data-arg="${esc(it.s.slug)}"><td>${I.alert}</td>
      <td class="nm"><span class="mono">${esc(it.s.slug)}</span><small>${esc(it.s.issues.find(i => i.level === 'error').msg)}</small></td>
      <td><span class="tag crit">${t('오류 {n}', { n: errCount(it.s) })}</span></td><td><div class="acts">${btn('openEdit', t('고치기'), { cls: 'sm', arg: it.s.slug })}</div></td></tr>`;
  }

  function targetStatus(tg) {
    if (!tg.enabled) return `<span class="status">${t('꺼짐')}</span>`;
    if (!tg.exists) return `<span class="status">${t('폴더 없음 (설치할 때 만들어요)')}</span>`;
    return `<span class="status ok">${t('연결됨')}</span>`;
  }

  function pageOverview() {
    const c = S.snap.counts;
    const items = todoItems();
    const welcome = S.firstImported
      ? `<div class="card"><div class="tip-line">${I.check}<span>${t('설치 위치에 있던 스킬 <b>{n}개</b>를 라이브러리로 가져왔어요. 이제 여기서 고치면 설치된 곳에도 바로 반영돼요.', { n: S.firstImported })}</span></div></div><div class="spacer"></div>`
      : '';
    const ext = c.external ? btn('importAll', t('밖에 있는 스킬 {n}개 가져오기', { n: c.external }), { icon: 'download' }) : '';
    return `<div class="page">
      <div class="page-head"><div class="t"><h1>${t('개요')}</h1><p>${t('라이브러리와 설치 위치의 상태를 한눈에 봐요.')}</p></div>
        <div class="actions">${ext}${c.updates ? btn('syncAll', t('업데이트 {n}개 모두 적용', { n: c.updates }), { cls: 'primary', icon: 'sync' }) : ''}</div></div>
      ${healthBar()}${welcome}${cleanupBanner()}
      <div class="grid4">
        <div class="card kpi"><span class="k">${t('스킬')}</span><span class="v">${c.skills}</span><span class="s">${c.withErrors ? t('오류 있는 스킬 {n}개', { n: c.withErrors }) : t('모두 규칙에 맞아요')}</span></div>
        <div class="card kpi"><span class="k">${t('설치')}</span><span class="v">${c.installed}</span><span class="s">${t('설치 위치 {n}곳에', { n: c.targets })}</span></div>
        <div class="card kpi"><span class="k">${t('업데이트')}</span><span class="v ${c.updates ? 'attn' : ''}">${c.updates}</span><span class="s">${c.updates ? t('라이브러리가 더 새로워요') : t('모두 최신이에요')}</span></div>
        <div class="card kpi"><span class="k">${t('확인 필요')}</span><span class="v ${c.attention ? 'warn' : ''}">${c.attention}</span><span class="s">${c.attention ? t('설치 위치에서 바뀐 스킬') : t('따로 바뀐 설치본 없음')}</span></div>
      </div>
      <h2>${t('할 일')} <span class="sub">${items.length ? t('{n}개', { n: items.length }) : ''}</span></h2>
      <div class="card flush">${items.length ? `<table class="tbl"><colgroup><col class="c-agent"/><col/><col class="c-status"/><col class="c-act"/></colgroup>
        <thead><tr><th></th><th>${t('스킬')}</th><th>${t('상태')}</th><th class="r">${t('동작')}</th></tr></thead><tbody>${items.map(todoRow).join('')}</tbody></table>`
        : `<div class="empty"><b>${t('할 일이 없어요')}</b>${t('라이브러리와 설치 위치가 모두 같아요.')}</div>`}</div>
      <h2>${t('설치 위치')}</h2>
      <div class="card flush"><table class="tbl"><colgroup><col class="c-agent"/><col/><col class="c-num"/><col class="c-status"/></colgroup>
        <thead><tr><th></th><th>${t('이름')}</th><th class="r">${t('스킬')}</th><th>${t('상태')}</th></tr></thead><tbody>
        ${S.snap.targets.map(tg => `<tr class="click" data-act="goto" data-arg="targets"><td>${agentBadge(tg.agent)}</td>
          <td class="nm">${esc(tName(tg))}<small class="mono">${esc(tg.path)}</small></td>
          <td class="r">${tg.enabled ? tg.skills.length : '—'}</td>
          <td>${targetStatus(tg)}</td></tr>`).join('')}
        <tr class="click" data-act="goto" data-arg="targets"><td>${agentBadge('claude-app')}</td><td class="nm">${t('Claude 앱')}<small>${t('claude.ai · 데스크톱 — ZIP으로 올려요')}</small></td>
          <td class="r">${S.snap.skills.filter(s => s.installs['claude-app'] !== 'notInstalled').length}</td><td><span class="status">${t('내보내기')}</span></td></tr>
        </tbody></table></div>
    </div>`;
  }

  // ───────────────────────── 라이브러리 ─────────────────────────
  const categoryBy = id => S.snap.categories.find(c => c.id === id);
  const catDot = c => (c && c.color ? `<i class="dot" style="background:${esc(c.color)}"></i>` : '');

  /** 상태 탭·검색어·태그까지 적용한 목록 (카테고리는 빼고 — 카테고리 칩의 개수도 이걸로 세요). */
  function matching() {
    const q = S.q.trim().toLowerCase();
    let list = S.snap.skills.slice();
    if (q) list = list.filter(s => (s.slug + ' ' + s.name + ' ' + s.description + ' ' + s.tags.join(' ')).toLowerCase().includes(q));
    if (S.tag) list = list.filter(s => s.tags.includes(S.tag));
    const ids = enabledTargets().map(x => x.id);
    const anyInst = s => ids.some(id => s.installs[id] && s.installs[id] !== 'notInstalled');
    if (S.filter === 'installed') list = list.filter(anyInst);
    if (S.filter === 'none') list = list.filter(s => !anyInst(s));
    if (S.filter === 'updates') list = list.filter(s => ids.some(id => s.installs[id] === 'libraryNewer' || isAttn(s.installs[id])));
    if (S.filter === 'issues') list = list.filter(s => s.issues.length);
    return list;
  }

  function filtered(list = matching()) {
    if (S.cat) list = list.filter(s => (s.category || 'none') === S.cat);
    const by = S.settings.sort === 'updated' ? (a, b) => b.updated - a.updated : (a, b) => a.slug.localeCompare(b.slug);
    list.sort((a, b) => (b.favorite - a.favorite) || by(a, b));
    return list;
  }

  function skillCard(s) {
    const pips = enabledTargets().map(tg => {
      const st = s.installs[tg.id];
      const cls = st === 'libraryNewer' ? 'on attn' : isAttn(st) ? 'on warn' : st && st !== 'notInstalled' ? 'on' : '';
      return `<span class="pip ${cls}" title="${esc(tName(tg))}: ${syncLabel(s.slug, tg.id)}">${agentBadge(tg.agent)}</span>`;
    }).join('');
    const e = errCount(s), w = warnCount(s);
    // 왼쪽은 정리할 거리(형식 문제·오래 안 씀), 오른쪽 끝은 늘 보안 검사예요. 섞이지 않게 자리와 모양을 나눠요.
    const issue = e || w ? `<span class="tag ${e ? 'crit' : 'warn'}" title="${esc(s.issues.map(i => i.msg).join('\n'))}">${e ? t('형식 오류 {n}', { n: e }) : t('형식 경고 {n}', { n: w })}</span>` : '';
    return `<button class="skill" id="card-${esc(s.slug)}" data-act="open" data-arg="${esc(s.slug)}">
      <div class="top"><span class="nm">${esc(s.slug)}</span></div>
      <div class="desc ${s.description ? '' : 'none'}">${esc(s.description || t('설명이 없어요'))}</div>
      <div class="meta">
        <div class="m-row"><span class="m-pips">${pips}</span><span class="m-tags" title="${esc(s.tags.map(x => '#' + x).join(' '))}">${s.tags.map(x => `<span>#${esc(x)}</span>`).join('')}</span></div>
        <div class="m-row"><span class="m-state">${issue}${(healthOf(s.slug) || {}).verdict === 'dead' ? verdictTag(healthOf(s.slug)) : ''}</span><span class="m-date"><span class="tag muted">${ago(s.updated)}</span></span>${secTag(s.security, s.slug)}</div>
      </div>
    </button>`;
  }

  const NAME_RE = /^[a-z0-9]+(-[a-z0-9]+)*$/;

  function createCard() {
    const c = S.creating;
    const valid = NAME_RE.test(c.name) && c.name.length <= 64;
    const hint = !c.name ? t('영어 소문자·숫자·하이픈(-)으로 써요. 예: commit-message')
      : valid ? t('폴더 이름도 <span class="mono">{name}</span>이 돼요', { name: esc(c.name) })
        : `<span class="muted">${t('영어 소문자·숫자·하이픈(-)만 쓸 수 있어요 (하이픈은 처음·끝·연속 불가)')}</span>`;
    return `<div class="card"><div class="editor">
      <div class="field"><label for="new-name">${t('이름')} <span class="meta">${c.name.length}/64</span></label>
        <input class="inp mono wide" id="new-name" data-model="creating.name" value="${esc(c.name)}" placeholder="my-skill" autocomplete="off" spellcheck="false"/>
        <span class="note">${hint}</span></div>
      <div class="field"><label for="new-desc">${t('설명')} <span class="meta">${c.description.length}/1024</span></label>
        <textarea class="inp wide" id="new-desc" rows="2" data-model="creating.description" placeholder="${t('무엇을 하고, 언제 쓰는지 적어 주세요. 에이전트가 이 문장을 보고 스킬을 골라요.')}">${esc(c.description)}</textarea></div>
      <div class="bar"><span class="gap"></span>${btn('createCancel', t('취소'), { cls: 'ghost' })}${btn('createDo', t('만들기'), { cls: 'primary', disabled: !valid || !c.description.trim(), id: 'create-do' })}</div>
    </div></div><div class="spacer"></div>`;
  }

  /** '가져오기' 라벨을 위에 얹은 버튼 묶음. 라벨은 화면 낭독기에 묶음 이름으로만 한 번 읽혀요. */
  const importGroup = () => `<div class="import-group" role="group" aria-label="${t('가져오기')}">
      <span class="lbl" aria-hidden="true">${t('가져오기')}</span>
      ${btn('importFolder', t('폴더'), { icon: 'folder' })}${btn('importFile', t('Markdown'), { icon: 'file', title: t('ZIP · .skill · .md 파일 — .md 하나만 있어도 스킬이 돼요') })}${btn('importJson', 'JSON', { icon: 'archive', title: t('JSON 백업에서 되돌리기') })}${btn('importLink', t('링크·코드'), { cls: 'primary', icon: 'link' })}</div>`;

  const exportGroup = () => `<div class="import-group" role="group" aria-label="${t('내보내기')}">
      <span class="lbl" aria-hidden="true">${t('내보내기')}</span>
      ${btn('shareOpen', t('공유'), { icon: 'share' })}${btn('exportOpen', 'JSON', { icon: 'upload', title: t('JSON 내보내기') })}</div>`;

  /** 라이브러리 전체를 에이전트(설치 위치) 하나에 한 번에 설치하는 버튼. */
  const bulkBtn = () => (S.snap.skills.length && enabledTargets().length)
    ? btn('bulkOpen', t('에이전트에 전체 설치'), { icon: 'download' })
    : '';

  let selected = new Set();
  let anchor = null, drag = null, pendingDrag = null, suppressClick = false, trashBusy = false, trashRequest = 0;
  const inTrash = () => S.filter === 'trash';
  const tiles = () => [...$app.querySelectorAll('[data-pick]')];
  const toggle = (set, id) => set.has(id) ? set.delete(id) : set.add(id);

  async function loadTrash() {
    const request = ++trashRequest;
    const items = await run(() => call('trash_list'));
    if (!items || request !== trashRequest) return;
    if (items.length === S.trash.length && items.every((item, i) => item.id === S.trash[i].id)) return;
    S.trash = items;
    if (S.page === 'library') render();
  }

  /** 카드 + 오른쪽 위 동작 칸. 별과 체크박스는 같은 높이의 칸 하나에 있고, 안 보일 때도 자리를 지켜요. */
  function tile(id, label, content, skill) {
    const fav = skill ? `<button class="fav ${skill.favorite ? 'on' : ''}" id="fav-${esc(id)}" data-act="favToggle" data-arg="${esc(id)}" aria-pressed="${!!skill.favorite}" title="${favLabel(skill.favorite)}" aria-label="${esc(label)}: ${t('즐겨찾기')}">${skill.favorite ? I.starOn : I.star}</button>` : '';
    return `<div class="pick-tile" data-pick="${esc(id)}">${content}
      <div class="card-acts">${fav}<input class="pick-check" type="checkbox" aria-label="${esc(t('{name} 선택', { name: label }))}"/></div></div>`;
  }
  const favLabel = on => (on ? t('즐겨찾기 해제') : t('즐겨찾기 추가'));
  const allFavorite = slugs => slugs.every(x => (skillBy(x) || {}).favorite);

  function trashCard(item) {
    const date = new Date(item.at).toLocaleString(S.lang);
    return tile(item.id, item.slug, `<div class="skill">
      <div class="top"><span class="nm">${esc(item.slug)}</span></div>
      <div class="muted">${t('삭제 시각 {date}', { date: esc(date) })}</div>
      <div class="foot">${btn('restore', t('복원'), { arg: item.id })}
        ${btn('purge', t('영구 삭제'), { cls: 'danger', arg: item.id })}</div></div>`);
  }

  function paintSelection() {
    const bar = document.getElementById('pick-bar');
    if (!bar) { selected.clear(); anchor = null; return; }
    const cards = tiles();
    const visible = new Set(cards.map(c => c.dataset.pick));
    for (const id of selected) if (!visible.has(id)) selected.delete(id);
    if (!visible.has(anchor)) anchor = null;
    bar.parentElement.classList.toggle('picking', !!selected.size);
    for (const card of cards) {
      const on = selected.has(card.dataset.pick);
      card.classList.toggle('picked', on);
      card.querySelector('.pick-check').checked = on;
    }
    bar.hidden = !selected.size;
    bar.innerHTML = selected.size ? `<strong>${t('{n}개 선택됨', { n: selected.size })}</strong>
      ${btn('pickAll', t('전체 선택'))}${btn('pickNone', t('선택 해제'))}
      ${inTrash() ? btn('restore', t('복원')) + btn('purge', t('영구 삭제'), { cls: 'danger solid' })
        : btn('favPicked', favLabel(allFavorite([...selected])), { icon: 'star' }) + btn('catPicked', t('카테고리 이동'), { icon: 'folder' })
          + btn('movePicked', t('지우기'), { cls: 'danger solid', icon: 'trash' })}` : '';
  }

  function pick(id, shift) {
    const ids = tiles().map(c => c.dataset.pick);
    if (shift && anchor && ids.includes(anchor)) {
      const a = ids.indexOf(anchor), b = ids.indexOf(id);
      for (const key of ids.slice(Math.min(a, b), Math.max(a, b) + 1)) selected.add(key);
    } else {
      toggle(selected, id);
      anchor = id;
    }
    paintSelection();
  }

  // A primary mouse press on the library page's blank background — header, toolbar gaps,
  // margins, gutters or the empty area around the grid — starts a marquee.
  // Controls keep their normal clicks and text stays selectable. A press on a card becomes a
  // drag once it passes the threshold (a plain click still opens it): the card is carried to a
  // category chip, or starts a marquee when Shift/Ctrl/⌘ is held or the trash is open.
  // Native file drags never enter this pointer-capture path.
  const MARQUEE_CONTROLS = 'button, a, input, select, textarea, label, [role="button"], [role="link"], [contenteditable="true"], [data-no-marquee]';
  // Text stays selectable only while the press is on the letters themselves; blank space
  // on the same line (right of the header copy, empty line ends) starts a marquee.
  const overText = (el, x, y) => {
    for (const n of el.childNodes) {
      if (n.nodeType !== 3 || !n.textContent.trim()) continue;
      const r = document.createRange();
      r.selectNodeContents(n);
      for (const g of r.getClientRects()) {
        if (x >= g.left && x <= g.right && y >= g.top && y <= g.bottom) return true;
      }
    }
    return false;
  };

  function beginDrag(main, pointer, x, y, flip, add) {
    try { main.setPointerCapture(pointer); } catch (_) { /* pointer already gone */ }
    const box = document.createElement('div');
    box.className = 'pick-box';
    box.hidden = true;
    main.append(box);
    drag = { main, box, pointer, x, y, before: new Set(selected), flip, add };
  }

  $app.addEventListener('pointerdown', e => {
    suppressClick = false;
    pendingDrag = null;
    if (e.pointerType !== 'mouse' || e.button !== 0 || drag || carry || S.page !== 'library') return;
    const main = document.getElementById('main');
    const grid = main && main.querySelector('.pick-grid');
    const target = e.target;
    const chip = target instanceof Element && target.closest('[data-cat-id]');
    if (chip) {
      pendingDrag = { main, pointer: e.pointerId, x: e.clientX, y: e.clientY, chip: chip.dataset.catId };
      return;
    }
    if (!grid || !(target instanceof Element) || !main.contains(target)) return;
    // Scrollbar presses stay with the scroll container.
    const mr = main.getBoundingClientRect();
    if (e.clientX >= mr.left + main.clientWidth || e.clientY >= mr.top + main.clientHeight) return;
    const flip = e.ctrlKey || e.metaKey, add = e.shiftKey;
    const tile = target.closest('.pick-tile');
    const ctl = target.closest(MARQUEE_CONTROLS);
    if (tile) {
      // The card itself may start a marquee once dragged past the threshold; its checkbox,
      // security badge and other nested controls keep their own clicks.
      if (ctl && !(ctl.tagName === 'BUTTON' && ctl.classList.contains('skill'))) return;
      pendingDrag = { main, pointer: e.pointerId, x: e.clientX, y: e.clientY, flip, add, slug: tile.dataset.pick };
      return;
    }
    if (ctl || target.closest('.search, .seg, .card') || overText(target, e.clientX, e.clientY)) return;
    e.preventDefault();
    beginDrag(main, e.pointerId, e.clientX, e.clientY, flip, add);
  });

  $app.addEventListener('pointermove', e => {
    if (pendingDrag && !drag && pendingDrag.pointer === e.pointerId) {
      const p = pendingDrag;
      if (Math.abs(p.x - e.clientX) + Math.abs(p.y - e.clientY) < 4) return;
      pendingDrag = null;
      suppressClick = true;
      if (p.chip || (!p.flip && !p.add && !inTrash())) beginCarry(p);
      else beginDrag(p.main, p.pointer, p.x, p.y, p.flip, p.add);
    }
    if (carry && carry.pointer === e.pointerId) { moveCarry(e.clientX, e.clientY); return; }
    const d = drag;
    if (!d || d.pointer !== e.pointerId) return;
    const x = Math.min(d.x, e.clientX), y = Math.min(d.y, e.clientY);
    const w = Math.abs(d.x - e.clientX), h = Math.abs(d.y - e.clientY);
    if (d.box.hidden && w + h < 4) return;
    d.box.hidden = false;
    Object.assign(d.box.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' });
    const next = new Set(d.flip || d.add ? d.before : []);
    for (const card of tiles()) {
      const r = card.getBoundingClientRect();
      if (r.left < x + w && r.right > x && r.top < y + h && r.bottom > y) {
        if (d.flip) toggle(next, card.dataset.pick);
        else next.add(card.dataset.pick);
      }
    }
    if (next.size === selected.size && [...next].every(id => selected.has(id))) return;
    selected = next;
    paintSelection();
  });

  function endDrag(cancel) {
    if (!drag) return;
    const d = drag;
    drag = null;
    d.box.remove();
    if (d.main.hasPointerCapture(d.pointer)) d.main.releasePointerCapture(d.pointer);
    if (cancel) selected = d.before;
    else if (d.box.hidden && !d.flip && !d.add) selected.clear();
    anchor = null;
    paintSelection();
    if (suppressClick) setTimeout(() => { suppressClick = false; }, 0);
  }

  // ── 끌어서 카테고리로 옮기기 · 카테고리 순서 바꾸기 ──
  // 창 위로 떨어지는 파일은 앱(Tauri)이 따로 받아서, HTML5 드래그 대신 포인터로 직접 다뤄요.
  let carry = null;
  function beginCarry(p) {
    const slugs = p.chip ? [] : selected.has(p.slug) ? [...selected] : [p.slug];
    const label = p.chip ? categoryBy(p.chip).name : slugs.length > 1 ? t('{n}개', { n: slugs.length }) : slugs[0];
    const ghost = document.createElement('div');
    ghost.className = 'drag-ghost';
    ghost.textContent = label;
    document.body.append(ghost);
    try { p.main.setPointerCapture(p.pointer); } catch (_) { /* pointer already gone */ }
    p.main.classList.add('carrying');
    carry = { main: p.main, pointer: p.pointer, chip: p.chip, slugs, ghost, over: null, after: false, stale: false };
  }
  const clearDropMarks = () => { for (const el of $app.querySelectorAll('.drop-on, .ins-before, .ins-after')) el.classList.remove('drop-on', 'ins-before', 'ins-after'); };
  function moveCarry(x, y) {
    Object.assign(carry.ghost.style, { left: x + 12 + 'px', top: y + 12 + 'px' });
    clearDropMarks();
    const at = document.elementFromPoint(x, y);
    const el = at && at.closest(carry.chip ? '[data-cat-id]' : '[data-cat-drop]');
    carry.over = null;
    if (!el) return;
    if (carry.chip) {
      if (el.dataset.catId === carry.chip) return;
      const r = el.getBoundingClientRect();
      carry.after = x > r.left + r.width / 2;
      carry.over = el.dataset.catId;
      el.classList.add(carry.after ? 'ins-after' : 'ins-before');
    } else {
      carry.over = el.dataset.catDrop;
      el.classList.add('drop-on');
    }
  }
  function endCarry(commit) {
    const c = carry;
    if (!c) return;
    carry = null;
    c.ghost.remove();
    clearDropMarks();
    c.main.classList.remove('carrying');
    if (c.main.hasPointerCapture(c.pointer)) c.main.releasePointerCapture(c.pointer);
    setTimeout(() => { suppressClick = false; }, 0);
    if (c.stale) render();
    if (!commit || !c.over) return;
    if (c.chip) {
      const ids = S.snap.categories.map(x => x.id).filter(id => id !== c.chip);
      ids.splice(ids.indexOf(c.over) + (c.after ? 1 : 0), 0, c.chip);
      reorderCategories(ids);
    } else if (c.over === 'new') editCategory(null, c.slugs);
    else moveToCategory(c.slugs, c.over === 'none' ? null : c.over);
  }

  // Swallow the click that follows a drag out of a card.
  $app.addEventListener('click', e => {
    if (!suppressClick) return;
    suppressClick = false;
    e.preventDefault();
    e.stopPropagation();
  }, true);
  for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) {
    $app.addEventListener(type, e => {
      if (carry && carry.pointer === e.pointerId) endCarry(type === 'pointerup');
      if (drag && drag.pointer === e.pointerId) endDrag(type !== 'pointerup');
      if (pendingDrag && pendingDrag.pointer === e.pointerId) pendingDrag = null;
    });
  }
  window.addEventListener('blur', () => { pendingDrag = null; endCarry(false); endDrag(true); closeMenu(); });

  // ───────────────────────── 메뉴 (우클릭 · 카테고리 고르기) ─────────────────────────
  let menu = null, menuClosed = null;
  /** `items`: { label, icon, dot, on, danger, disabled, run } 또는 'sep' 또는 { head }. `at`: 좌표 또는 기준 요소. */
  function openMenu(items, at, key) {
    // 연 버튼을 다시 누르면 (pointerdown에서 이미 닫혔으니) 그대로 닫아 둬요.
    if (key && menuClosed === key) { menuClosed = null; return; }
    menu = { items, at, key, back: menu ? menu.back : (document.activeElement || {}).id };
    const checks = items.some(x => x.on != null);
    $menu.innerHTML = items.map((x, i) => x === 'sep' ? '<div class="sep" role="separator"></div>'
      : x.head ? `<div class="head">${esc(x.head)}</div>`
        : `<button class="mi ${x.danger ? 'danger' : ''}" role="${checks && x.on != null ? 'menuitemradio' : 'menuitem'}" ${x.on != null ? `aria-checked="${!!x.on}"` : ''} data-mi="${i}" tabindex="-1" ${x.disabled ? 'disabled' : ''}>
          ${checks ? `<span class="ck">${x.on ? I.check : x.icon ? I[x.icon] : ''}</span>` : x.icon ? I[x.icon] : ''}${x.dot || ''}<span class="l">${esc(x.label)}</span></button>`).join('');
    $menu.hidden = false;
    $menu.scrollTop = 0;
    const w = $menu.offsetWidth, h = $menu.offsetHeight, m = 8;
    const r = at instanceof Element ? at.getBoundingClientRect() : { left: at.x, top: at.y, bottom: at.y };
    const gap = at instanceof Element ? 4 : 0;
    const top = r.bottom + gap + h <= innerHeight - m ? r.bottom + gap : Math.max(m, r.top - gap - h);
    Object.assign($menu.style, { left: Math.max(m, Math.min(r.left, innerWidth - w - m)) + 'px', top: top + 'px' });
    $menu.focus({ preventScroll: true });
  }
  function closeMenu() {
    if (!menu) return;
    const back = $menu.contains(document.activeElement) && document.getElementById(menu.back);
    menu = null;
    $menu.hidden = true;
    $menu.innerHTML = '';
    if (back) back.focus({ preventScroll: true });
  }
  function menuKey(e) {
    const list = [...$menu.querySelectorAll('.mi:not([disabled])')];
    const i = list.indexOf(document.activeElement);
    const to = { ArrowDown: (i + 1) % list.length, ArrowUp: i <= 0 ? list.length - 1 : i - 1, Home: 0, End: list.length - 1 }[e.key];
    if (to != null) { e.preventDefault(); list[to].focus(); return; }
    if (e.key === 'Enter' || e.key === ' ') return;
    e.preventDefault();
    if (e.key === 'Escape' || e.key === 'Tab') closeMenu();
  }
  $menu.addEventListener('click', e => {
    const el = e.target.closest('[data-mi]');
    if (!el || !menu) return;
    e.stopPropagation();
    const item = menu.items[el.dataset.mi];
    if (!item.keep) closeMenu();
    item.run();
  });
  document.addEventListener('pointerdown', e => {
    menuClosed = null;
    if (menu && !$menu.contains(e.target)) { menuClosed = menu.key || null; closeMenu(); }
  }, true);
  document.addEventListener('wheel', e => { if (menu && !$menu.contains(e.target)) closeMenu(); }, { capture: true, passive: true });
  window.addEventListener('resize', () => closeMenu());

  $app.addEventListener('contextmenu', e => {
    if (S.page !== 'library' || inTrash() || !(e.target instanceof Element)) return;
    const card = e.target.closest('.pick-tile'), chip = e.target.closest('[data-cat-id]');
    if (!card && !chip) return;
    e.preventDefault();
    pendingDrag = null;
    // 키보드(메뉴 키)로 열면 좌표가 없어서 카드 아래에 열어요.
    const at = e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : card || chip;
    if (chip) categoryMenu(chip.dataset.catId, at);
    else cardMenu(card.dataset.pick, at);
  });

  /** 고른 카드 위에서 열면 고른 것 전부, 아니면 그 카드 하나에 적용해요. */
  function cardMenu(slug, at) {
    const many = selected.has(slug) && selected.size > 1;
    const slugs = many ? [...selected] : [slug];
    const s = skillBy(slug);
    if (!s) return;
    openMenu([
      ...(many ? [{ head: t('{n}개 선택됨', { n: slugs.length }) }] : []),
      { label: favLabel(allFavorite(slugs)), icon: allFavorite(slugs) ? 'starOn' : 'star', run: () => toggleFavorite(slugs) },
      { label: s.category && !many ? t('카테고리 변경…') : t('카테고리 지정…'), icon: 'folder', keep: true, run: () => pickCategory(slugs, at) },
      { label: selected.has(slug) ? t('선택 해제') : t('선택'), icon: 'check', run: () => (many ? A.pickNone() : pick(slug)) },
      'sep',
      { label: t('휴지통으로 이동'), icon: 'trash', danger: true, run: () => applyTrash('move', slugs) },
    ], at);
  }

  // ───────────────────────── 즐겨찾기 · 카테고리 ─────────────────────────
  /** 하나라도 즐겨찾기가 아니면 모두 켜고, 모두 켜져 있으면 모두 꺼요. */
  async function toggleFavorite(slugs) {
    const favorite = !allFavorite(slugs);
    // 누르는 즉시 별이 바뀌게 화면부터 고치고, 저장에 실패하면 되돌려요.
    const before = S.snap;
    S.snap = Object.assign({}, before, { skills: before.skills.map(s => (slugs.includes(s.slug) ? Object.assign({}, s, { favorite }) : s)) });
    const mine = S.snap;
    render();
    const r = await run(() => call('skills_favorite', { slugs, favorite }));
    if (r) S.snap = r;
    else if (S.snap === mine) S.snap = before;
    render();
  }

  async function moveToCategory(slugs, category) {
    const move = slugs.filter(x => ((skillBy(x) || {}).category || null) !== category);
    if (!move.length) return;
    const r = await run(() => call('skills_category', { slugs: move, category }));
    if (!r) return;
    S.snap = r;
    render();
    const name = category ? categoryBy(category).name : t('미분류');
    toast(t('{n}개를 {name}(으)로 옮겼어요', { n: move.length, name }));
  }

  function pickCategory(slugs, at, key) {
    const now = new Set(slugs.map(x => (skillBy(x) || {}).category || null));
    const only = id => now.size === 1 && now.has(id);
    // 색을 쓰는 카테고리가 있으면 색 없는 줄도 점 자리를 비워서 글자를 맞춰요.
    const dot = c => catDot(c) || (S.snap.categories.some(x => x.color) ? '<i class="dot"></i>' : '');
    openMenu([
      { label: t('미분류'), dot: dot(null), on: only(null), run: () => moveToCategory(slugs, null) },
      ...S.snap.categories.map(c => ({ label: c.name, dot: dot(c), on: only(c.id), run: () => moveToCategory(slugs, c.id) })),
      'sep',
      { label: t('새 카테고리'), icon: 'plus', dot: dot(null), run: () => editCategory(null, slugs) },
    ], at, key);
  }

  function categoryMenu(id, at, key) {
    const ids = S.snap.categories.map(c => c.id), i = ids.indexOf(id);
    if (i < 0) return;
    const shift = d => () => { const next = ids.filter(x => x !== id); next.splice(i + d, 0, id); reorderCategories(next); };
    openMenu([
      { label: t('이름·색 바꾸기'), icon: 'edit', run: () => editCategory(id) },
      { label: t('앞으로 옮기기'), icon: 'left', disabled: i === 0, run: shift(-1) },
      { label: t('뒤로 옮기기'), icon: 'right', disabled: i === ids.length - 1, run: shift(1) },
      'sep',
      { label: t('카테고리 삭제'), icon: 'trash', danger: true, run: () => deleteCategory(id) },
    ], at, key);
  }

  const CAT_COLORS = ['', '#E07A6B', '#E0A458', '#8DB36B', '#5FB3B3', '#6C9BD9', '#A98BD6'];
  /** 만들거나(`id` 없음) 이름·색을 바꿔요. `slugs`가 있으면 만든 카테고리로 바로 옮겨요. */
  async function editCategory(id, slugs = []) {
    const c = id ? categoryBy(id) : { name: '', color: '' };
    if (!c) return;
    let value = c.name, color = c.color || '';
    for (;;) {
      const r = await ask({ title: id ? t('카테고리 바꾸기') : t('새 카테고리'), input: { value, placeholder: t('카테고리 이름'), plain: true, max: 24 }, colors: { options: CAT_COLORS.includes(color) ? CAT_COLORS : [...CAT_COLORS, color], value: color }, ok: id ? t('저장') : t('만들기') });
      if (r !== 'ok') return;
      value = S.lastInput; color = S.lastColor;
      // 이름이 비었거나 겹치면 이유를 알려주고, 적던 것을 그대로 두고 다시 물어봐요.
      const saved = await run(() => call('category_save', { id, name: value, color: color || null }));
      if (!saved) continue;
      S.snap = saved.snapshot;
      render();
      if (slugs.length) await moveToCategory(slugs, saved.id);
      return;
    }
  }

  async function deleteCategory(id) {
    const c = categoryBy(id);
    if (!c) return;
    const n = S.snap.skills.filter(s => s.category === id).length;
    // 비어 있으면 잃을 게 없으니 묻지 않아요.
    if (n && (await ask({ title: t('‘{name}’ 카테고리를 삭제할까요?', { name: c.name }), msg: t('안에 있는 스킬 {n}개는 지우지 않고 미분류로 옮겨요.', { n }), ok: t('카테고리 삭제'), danger: true, focusCancel: true })) !== 'ok') return;
    const r = await run(() => call('category_delete', { id }));
    if (!r) return;
    if (S.cat === id) S.cat = null;
    S.snap = r;
    render();
    toast(t('카테고리를 삭제했어요'));
  }

  async function reorderCategories(ids) {
    const r = await run(() => call('category_reorder', { ids }));
    if (r) { S.snap = r; render(); }
  }

  /** 상태 탭 바로 아래 한 줄. 칩에 카드를 떨어뜨리면 그 카테고리로 옮겨요. */
  function categoryBar(list) {
    const n = {};
    for (const s of list) n[s.category || 'none'] = (n[s.category || 'none'] || 0) + 1;
    const chip = (v, label, count, attrs = '', dot = '') =>
      `<button class="chip ${(S.cat || '') === v ? 'on' : ''}" data-act="catFilter" data-arg="${esc(v)}" aria-pressed="${(S.cat || '') === v}" ${attrs}>${dot}${esc(label)}<span class="n">${count || 0}</span></button>`;
    return `<div class="cat-bar" role="group" aria-label="${t('카테고리')}">
      ${chip('', t('전체'), list.length)}${chip('none', t('미분류'), n.none, 'data-cat-drop="none"')}
      ${S.snap.categories.map(c => chip(c.id, c.name, n[c.id], `id="cat-${esc(c.id)}" data-cat-id="${esc(c.id)}" data-cat-drop="${esc(c.id)}"`, catDot(c))
        + (S.cat === c.id ? `<button class="chip more" data-act="catMenu" data-arg="${esc(c.id)}" title="${t('카테고리 편집')}" aria-label="${t('카테고리 편집')}">${I.more}</button>` : '')).join('')}
      <button class="chip add" data-act="catNew" data-cat-drop="new">${I.plus}${t('새 카테고리')}</button></div>`;
  }

  async function applyTrash(action, ids, detail = false) {
    if (trashBusy || !ids.length) return;
    const move = action === 'move';
    let uninstall = false;
    if (action !== 'restore') {
      const names = move ? ids : ids.map(id => S.trash.find(item => item.id === id)?.slug || id);
      const msg = move
        ? t('휴지통으로 이동되며 언제든 복원할 수 있습니다.') + '<br/>' +
          t('설치본과 심링크는 기본적으로 유지됩니다. 원본을 복원할 때까지 심링크는 작동하지 않을 수 있습니다.')
        : t('원본과 휴지통 기록을 영구 삭제합니다. 이 작업은 되돌릴 수 없습니다.');
      const result = await ask({
        title: move ? t('스킬 {n}개를 휴지통으로 이동할까요?', { n: ids.length }) : t('스킬 {n}개를 영구 삭제할까요?', { n: ids.length }),
        msg: `<span class="trash-names">${names.map(esc).join(' · ')}</span>${msg}`,
        ok: move ? t('휴지통으로 이동') : t('영구 삭제'), danger: true, trashConfirm: true,
        check: move ? { label: t('활성 앱에서 이 도구가 설치한 미수정 설치본도 제거 (복원 시 재설치하지 않음)'), on: false } : null,
      });
      if (result !== 'ok') return;
      uninstall = move && S.lastCheck;
    }
    trashBusy = true;
    try {
      const r = take(await run(() => call('trash_apply', { action, ids, uninstall })));
      if (!r) return;
      selected.clear();
      anchor = null;
      await loadTrash();
      if (detail && !skillBy(ids[0])) {
        S.draft = null; S.file = null;
        await goto('library');
      } else render();
      if (r.errors.length) toast(r.errors.join('\n'), true);
      else toast(move ? t('지웠어요 — 휴지통에서 되살릴 수 있어요') :
        action === 'restore' ? t('라이브러리로 복원했어요') : t('영구 삭제했어요'));
    } finally { trashBusy = false; }
  }

  function pageLibrary() {
    if (S.cat && S.cat !== 'none' && !categoryBy(S.cat)) S.cat = null;
    const base = inTrash() ? [] : matching();
    const list = filtered(base);
    const tags = [...new Set(S.snap.skills.flatMap(s => s.tags))].sort();
    const total = S.snap.skills.length;
    const body = inTrash()
      ? S.trash.length ? `<div class="grid-cards pick-grid">${S.trash.map(trashCard).join('')}</div>`
        : `<div class="card"><div class="empty">${t('휴지통이 비어 있어요')}</div></div>`
      : !total
      ? `<div class="card"><div class="empty"><b>${t('아직 스킬이 없어요')}</b>${t('폴더·파일(ZIP·.md)·링크에서 가져오거나, 설치 위치에 있는 스킬을 가져와 보세요.')}<br/>${t('스킬 폴더나 ZIP, .md 파일을 이 창에 끌어다 놓아도 돼요.')}
          <div class="btns">${importGroup()}</div></div></div>`
      : list.length ? `<div class="grid-cards pick-grid">${list.map(s => tile(s.slug, s.slug, skillCard(s), s)).join('')}</div>`
        : `<div class="card"><div class="empty"><b>${t('찾는 스킬이 없어요')}</b>${t('검색어나 필터를 바꿔 보세요.')}</div></div>`;
    return `<div class="page">
      <div class="page-head"><div class="t"><h1>${t('라이브러리')}</h1><p>${t('스킬 원본을 모아 두는 곳이에요. 여기서 고치고, 필요한 곳에 설치해요.')}</p></div>
        <div class="actions lib-actions">${total ? exportGroup() + '<span class="vsep" aria-hidden="true"></span>' : ''}${importGroup()}</div></div>
      ${S.creating ? createCard() : ''}
      <div class="toolbar">
        ${inTrash() ? '' : `<div class="search">${I.search}<input class="inp" id="q" data-model="q" value="${esc(S.q)}" placeholder="${t('이름·설명·태그 검색')}" autocomplete="off" spellcheck="false"/></div>`}
        ${seg('filter', [['all', t('전체')], ['installed', t('설치됨')], ['none', t('설치 안 됨')], ['updates', t('할 일')], ['issues', t('문제')], ['trash', t('휴지통 ({n})', { n: S.trash.length })]], S.filter)}
        <span class="gap"></span>${inTrash() ? btn('emptyTrash', t('휴지통 비우기'), { cls: 'danger', disabled: !S.trash.length }) : seg('sort', [['name', t('이름순')], ['updated', t('최근 수정')]], S.settings.sort)}
      </div>
      ${!inTrash() && total ? categoryBar(base) : ''}
      ${!inTrash() && tags.length ? `<div class="chips toolbar">${tags.map(x => `<button class="chip ${S.tag === x ? 'on' : ''}" data-act="tagFilter" data-arg="${esc(x)}">${esc(x)}</button>`).join('')}</div>` : ''}
      ${body}
      <div id="pick-bar" data-no-marquee hidden></div>
      ${!inTrash() && total ? `<div class="spacer"></div><div class="tip-line">${I.info}<span>${t('스킬 폴더·ZIP·.skill·.md 파일을 창에 끌어다 놓으면 바로 가져와요. 라이브러리 폴더: <span class="mono">{dir}</span>', { dir: esc(S.snap.libraryDir) })}</span></div>` : ''}
    </div>`;
  }

  // ───────────────────────── 스킬 상세 ─────────────────────────
  function targetActions(s, tg) {
    const st = s.installs[tg.id];
    const a = (act, label, cls = 'sm', title = '') => btn(act, label, { cls, arg: s.slug, arg2: tg.id, title });
    switch (st) {
      case 'notInstalled': return a('install', t('설치'), 'sm primary');
      case 'synced': return a('uninstall', t('제거'), 'sm ghost', t('설치 위치에서 휴지통으로 옮겨요'));
      default: return a('install', t('업데이트'), 'sm primary') + a('uninstall', t('제거'), 'sm ghost');
    }
  }
  function targetRow(s, tg) {
    const attrs = `data-target-row="${esc(tg.id)}"`;
    const lead = `<td>${agentBadge(tg.agent)}</td><td class="nm">${esc(tName(tg))}<small class="mono">${esc(tg.path)}/${esc(s.slug)}</small></td>`;
    const st = s.installs[tg.id];
    if (isAttn(st)) return attnRow({ slug: s.slug, tid: tg.id, lead, cols: 2, attrs });
    return `<tr ${attrs}>${lead}<td>${stTag(st)}</td><td><div class="acts">${targetActions(s, tg)}</div></td></tr>`;
  }

  function tabInstall(s) {
    const ts = enabledTargets();
    const appSt = s.installs['claude-app'];
    const pending = ts.filter(tg => s.installs[tg.id] === 'notInstalled' || s.installs[tg.id] === 'libraryNewer').length;
    const issues = s.issues.length
      ? `<div class="issues">${s.issues.map(issueLine).join('')}</div>`
      : `<div class="ok-line">${I.check}<span>${t('Claude · Claude Code · Codex 규칙에 모두 맞아요.')}</span></div>`;
    const bulk = ts.length ? `<div class="toolbar"><span class="note">${pending
      ? t('켜진 설치 위치 {n}곳 중 {m}곳에 아직 설치되지 않았거나 업데이트가 있어요.', { n: ts.length, m: pending })
      : t('켜진 설치 위치 {n}곳에 모두 최신으로 설치돼 있어요.', { n: ts.length })}</span><span class="gap"></span>
      ${btn('installAll', pending ? t('{n}곳에 모두 설치', { n: pending }) : t('모두 설치됨'), { cls: pending ? 'primary' : '', icon: 'download', arg: s.slug, disabled: !pending, id: 'install-all' })}</div>` : '';
    return `${bulk}<div class="card flush"><table class="tbl"><colgroup><col class="c-agent"/><col/><col class="c-status"/><col class="c-act"/></colgroup>
        <thead><tr><th></th><th>${t('설치 위치')}</th><th>${t('상태')}</th><th class="r">${t('동작')}</th></tr></thead><tbody>
        ${ts.map(tg => targetRow(s, tg)).join('')}
        <tr><td>${agentBadge('claude-app')}</td><td class="nm">${t('Claude 앱')}<small>${t('claude.ai · 데스크톱 — 설정 › 기능 › 스킬에서 ZIP을 올려요')}</small></td>
          <td>${stTag(appSt, true)}</td><td><div class="acts">${btn('exportZip', t('ZIP 내보내기'), { cls: `sm ${appSt === 'libraryNewer' ? 'primary' : ''}`, arg: s.slug })}${btn('openClaudeApp', '', { cls: 'sm icon', icon: 'link', title: t('Claude 설정 열기') })}</div></td></tr>
        </tbody></table></div>
      ${ts.length ? '' : `<div class="spacer"></div><div class="note">${t('켜진 설치 위치가 없어요. 설치 위치에서 켜 주세요.')}</div>`}
      <div class="spacer"></div>
      <div class="grid2 fit-tbl">
        <div class="card"><h2>${t('검사')}</h2>${issues}${verdictWhy(s.slug)}</div>
        <div class="card"><div class="rows">
          ${row(t('즐겨찾기'), '', sw(`data-fav="${esc(s.slug)}" aria-label="${t('즐겨찾기')}"`, s.favorite))}
          <div class="row"><div class="lb">${t('태그')}<small>${s.tags.length ? '' : t('분류할 이름을 붙여요')}</small>
            <div class="chips tag-chips">${s.tags.map(x => `<button class="chip on" data-act="tagRemove" data-arg="${esc(x)}" title="${t('빼기')}">${esc(x)} ✕</button>`).join('')}</div>
            <input class="inp wide" id="tag-input" data-model="tagInput" value="${esc(S.tagInput)}" placeholder="${t('태그 입력 후 Enter')}" autocomplete="off"/></div></div>
          ${row(t('파일'), '', `<span class="num">${t('{n}개', { n: s.files })} · ${bytes(s.bytes)}</span>`)}
          ${row(t('마지막 수정'), '', `<span>${ago(s.updated)}</span>`)}
        </div></div>
      </div>`;
  }

  function draftFromDetail(d) {
    return { mode: (S.draft && S.draft.mode) || 'form', name: d.name || d.slug, description: d.description, body: d.body.replace(/^\n/, ''), raw: d.raw, dirty: false };
  }

  function tabEdit() {
    const d = S.detail;
    if (!d) return `<div class="card"><div class="empty">${t('불러오는 중…')}</div></div>`;
    if (!S.draft) S.draft = draftFromDetail(d);
    const r = S.draft;
    const issues = S.issues || d.issues;
    const descLen = r.description.length;
    const lines = (r.mode === 'form' ? r.body : r.raw).split('\n').length;
    const fields = r.mode === 'form'
      ? `<div class="field"><label for="ed-name">name <span class="meta">${r.name.length}/64</span></label>
          <input class="inp mono wide" id="ed-name" data-draft="name" value="${esc(r.name)}" autocomplete="off" spellcheck="false"/></div>
        <div class="field"><label for="ed-desc">description <span class="meta ${descLen > 1024 ? 'over' : ''}">${descLen}/1024</span></label>
          <textarea class="inp wide" id="ed-desc" rows="3" data-draft="description">${esc(r.description)}</textarea></div>
        <div class="field"><label for="ed-body">${t('본문 (마크다운)')} <span class="meta ${lines > 500 ? 'over' : ''}">${t('{n}줄', { n: lines })}</span></label>
          <textarea class="inp code wide body" id="ed-body" data-draft="body" spellcheck="false">${esc(r.body)}</textarea></div>`
      : `<div class="field"><label for="ed-raw">${t('SKILL.md 원본')} <span class="meta">${t('{n}줄', { n: lines })}</span></label>
          <textarea class="inp code wide body" id="ed-raw" data-draft="raw" spellcheck="false">${esc(r.raw)}</textarea></div>`;
    return `<div class="split"><div class="card"><div class="editor">
        <div class="bar">${seg('editMode', [['form', t('양식')], ['raw', t('원본')]], r.mode)}<span class="gap"></span>
          ${r.dirty ? `<span class="dirty-dot" title="${t('저장하지 않은 변경')}"></span>` : ''}
          ${btn('editRevert', t('되돌리기'), { cls: 'ghost', disabled: !r.dirty })}${btn('editSave', t('저장'), { cls: 'primary', disabled: !r.dirty, id: 'edit-save' })}</div>
        ${fields}
        <div class="note">${r.mode === 'form' ? t('license·allowed-tools 같은 다른 머리말 항목은 그대로 둬요. 전부 고치려면 ‘원본’을 쓰세요.') : t('맨 위 --- 사이가 머리말(YAML)이에요.')} <kbd>${mk('S')}</kbd> ${t('저장')}</div>
      </div></div>
      <div class="sticky"><div class="card"><h2>${t('검사')}</h2><div class="issues" id="live-issues">${issuesHtml(issues)}</div>
        <div class="spacer"></div><div class="note">${S.settings.autoSync ? t('저장하면 따로 고치지 않은 설치본에도 바로 반영돼요.') : t('자동 동기화가 꺼져 있어요. 저장한 뒤 설치 탭에서 업데이트하세요.')}</div></div></div>
    </div>`;
  }
  const issuesHtml = list => list.length ? list.map(issueLine).join('') : `<div class="ok-line">${I.check}<span>${t('문제가 없어요')}</span></div>`;

  function tabFiles() {
    const d = S.detail;
    if (!d) return `<div class="card"><div class="empty">${t('불러오는 중…')}</div></div>`;
    const f = S.file;
    const editor = f ? `<div class="card"><div class="editor">
        <div class="bar"><span class="mono">${esc(f.path)}</span>${f.content !== f.orig ? '<span class="dirty-dot"></span>' : ''}<span class="gap"></span>
          ${btn('fileClose', t('닫기'), { cls: 'ghost' })}${btn('fileSave', t('저장'), { cls: 'primary', disabled: f.content === f.orig && !f.isNew })}</div>
        <textarea class="inp code wide body" id="file-ed" data-model="file.content" spellcheck="false">${esc(f.content)}</textarea>
      </div></div><div class="spacer"></div>` : '';
    return `${editor}<div class="card flush"><table class="tbl"><colgroup><col/><col class="c-size"/><col class="c-act-sm"/></colgroup>
      <thead><tr><th>${t('경로')}</th><th class="r">${t('크기')}</th><th class="r">${t('동작')}</th></tr></thead><tbody>
      ${d.files.map(x => `<tr class="${x.text ? 'click' : ''}" ${x.text ? `data-act="fileOpen" data-arg="${esc(x.path)}"` : ''}>
        <td class="nm"><span class="mono">${esc(x.path)}</span>${x.text ? '' : `<small>${t('텍스트가 아니라 여기서 열 수 없어요')}</small>`}</td>
        <td class="r num">${bytes(x.bytes)}</td>
        <td><div class="acts">${x.path === 'SKILL.md' ? btn('tab', t('편집'), { cls: 'sm', arg: 'edit' }) : (x.text ? btn('fileOpen', t('열기'), { cls: 'sm', arg: x.path }) : '') + btn('fileDelete', '', { cls: 'sm icon ghost', icon: 'trash', arg: x.path, title: t('휴지통으로') })}</div></td></tr>`).join('')}
      </tbody></table></div>
      <div class="spacer"></div><div class="row-inline">${btn('fileNew', t('새 파일'), { icon: 'plus' })}${btn('openSkillDir', t('폴더 열기'), { icon: 'folder', arg: d.slug })}
      <span class="note">${t('스크립트·참고 문서·템플릿을 함께 넣을 수 있어요. 본문에서 상대 경로로 링크하세요.')}</span></div>`;
  }

  function catChip(s) {
    const c = s.category && categoryBy(s.category);
    return `<button class="chip" id="cat-chip" data-act="catPick" data-arg="${esc(s.slug)}" title="${t('카테고리 변경…')}">${catDot(c)}${c ? esc(c.name) : t('미분류')}${I.down}</button>`;
  }

  function pageSkill() {
    const s = skillBy(S.slug);
    if (!s) return `<div class="page"><button class="back" data-act="goto" data-arg="library">${I.back}${t('라이브러리')}</button><div class="card"><div class="empty"><b>${t('스킬을 찾지 못했어요')}</b>${t('지워졌거나 이름이 바뀌었어요.')}</div></div></div>`;
    const tab = S.tab === 'edit' ? tabEdit() : S.tab === 'files' ? tabFiles() : tabInstall(s);
    return `<div class="page">
      <button class="back" data-act="goto" data-arg="library">${I.back}${t('라이브러리')}</button>
      <div class="page-head"><div class="t"><div class="h1-line"><h1 class="mono">${esc(s.slug)}</h1>${catChip(s)}</div><p>${esc(s.description || t('설명이 없어요'))}</p></div>
        <div class="actions">${btn('shareSkill', '', { cls: 'icon', icon: 'share', arg: s.slug, title: t('이 스킬 공유') })}${btn('openSkillDir', '', { cls: 'icon', icon: 'folder', arg: s.slug, title: t('폴더 열기') })}${btn('duplicate', '', { cls: 'icon', icon: 'copy', arg: s.slug, title: t('복제') })}${btn('archiveSkill', '', { cls: 'icon', icon: 'archive', arg: s.slug, title: t('보관 — 지우지 않고 보관함으로 옮겨요') })}${btn('deleteSkill', '', { cls: 'icon danger', icon: 'trash', arg: s.slug, title: t('라이브러리에서 지우기') })}${btn('exportZip', t('ZIP 내보내기'), { icon: 'zip', arg: s.slug })}</div></div>
      ${healthLine(s.slug)}${secLine(s)}
      <div class="toolbar">${seg('tab', [['install', t('설치')], ['edit', t('편집') + (S.draft && S.draft.dirty ? ' •' : '')], ['files', t('파일 {n}', { n: s.files })]], S.tab)}</div>
      ${tab}
    </div>`;
  }

  // ───────────────────────── 설치 위치 ─────────────────────────
  /** 이 설치 위치에 라이브러리 스킬을 다 설치했는지 한 줄로 보여주고, 남은 것을 한 번에 설치해요. */
  function bulkBar(tg) {
    if (!tg.enabled) return '';
    const b = bulkStats(tg.id);
    if (!b.total) return '';
    const parts = [t('라이브러리 {total}개 중 {n}개 설치됨', { total: b.total, n: b.installed })];
    if (b.attention) parts.push(t('{n}개는 따로 바뀌어 그대로 둬요', { n: b.attention }));
    return `<div class="toolbar"><span class="note">${parts.join(' · ')}</span><span class="gap"></span>
      ${btn('bulkRun', b.pending ? t('{n}개 설치', { n: b.pending }) : t('모두 설치됨'), { cls: b.pending ? 'sm primary' : 'sm', icon: 'download', arg: tg.id, disabled: !b.pending })}</div>`;
  }

  function targetCard(tg) {
    const head = `<div class="t-head">${agentBadge(tg.agent, 'lg')}<div class="nmw"><div class="nm">${esc(tName(tg))}</div><div class="path" title="${esc(tg.fullPath)}">${esc(tg.path)}</div></div>
      ${btn('openPath', '', { cls: 'sm icon ghost', icon: 'folder', arg: tg.fullPath, title: t('폴더 열기') })}
      ${btn('targetPath', t('경로 바꾸기'), { cls: 'sm ghost', arg: tg.id })}
      ${tg.builtin ? btn('targetReset', t('기본값'), { cls: 'sm ghost', arg: tg.id, title: t('기본 경로로 되돌려요') }) : btn('targetRemove', t('빼기'), { cls: 'sm ghost danger', arg: tg.id, title: t('목록에서만 빼요. 폴더는 그대로예요') })}
      ${sw(`data-target-on="${esc(tg.id)}" aria-label="${t('{name} 켜기', { name: esc(tName(tg)) })}"`, tg.enabled)}</div>`;
    let body = '';
    if (!tg.enabled) body = `<div class="note">${t('꺼져 있어요. 켜면 이 폴더의 스킬을 보여주고 설치할 수 있어요.')}</div>`;
    else if (!tg.exists) body = `<div class="note">${t('폴더가 아직 없어요 — 처음 설치할 때 만들어요.')}</div>`;
    else if (!tg.skills.length) body = `<div class="note">${t('스킬이 없어요. 라이브러리에서 설치해 보세요.')}</div>`;
    else body = `<table class="tbl"><colgroup><col/><col class="c-status"/><col class="c-act"/></colgroup><tbody>
      ${tg.skills.map(k => {
        const open = btn('open', t('열기'), { cls: 'sm ghost', arg: k.dir });
        const lead = `<td class="nm"><span class="mono">${esc(k.dir)}</span>${k.symlink ? ` <span class="tag">${t('링크')}</span>` : ''}<small>${esc(k.description || '')}</small></td>`;
        const tags = k.errors ? ` <span class="tag crit">${t('오류')}</span>` : '';
        if (k.inLibrary && isAttn(k.status)) return attnRow({ slug: k.dir, tid: tg.id, lead, cols: 1, tags, more: open });
        const acts = !k.inLibrary
          ? btn('importTarget', t('라이브러리로 가져오기'), { cls: 'sm', arg: tg.id, arg2: k.dir })
          : (k.status === 'libraryNewer' ? btn('install', t('업데이트'), { cls: 'sm primary', arg: k.dir, arg2: tg.id }) : '') + open;
        return `<tr>${lead}
          <td>${k.inLibrary ? stTag(k.status) : `<span class="tag">${t('라이브러리에 없음')}</span>`}${tags}</td>
          <td><div class="acts">${acts}</div></td></tr>`;
      }).join('')}</tbody></table>`;
    return `<div class="card">${head}<div class="spacer"></div>${bulkBar(tg)}${body}</div>`;
  }

  function pageTargets() {
    const ext = S.snap.counts.external;
    const m = p => `<span class="mono">${p}</span>`;
    return `<div class="page">
      <div class="page-head"><div class="t"><h1>${t('설치 위치')}</h1><p>${t('에이전트가 스킬을 읽어 가는 폴더예요. 라이브러리의 스킬을 여기에 복사해서 설치해요.')}</p></div>
        <div class="actions">${ext ? btn('importAll', t('밖에 있는 스킬 {n}개 가져오기', { n: ext }), { icon: 'download' }) : ''}${bulkBtn()}${btn('addProject', t('프로젝트 추가'), { cls: 'primary', icon: 'plus' })}</div></div>
      ${S.snap.targets.map(targetCard).join('')}
      <div class="card"><div class="t-head">${agentBadge('claude-app', 'lg')}<div class="nmw"><div class="nm">${t('Claude 앱')}</div><div class="path">${t('claude.ai · Claude 데스크톱')}</div></div>
        ${btn('openClaudeApp', t('Claude 설정 열기'), { cls: 'sm', icon: 'link' })}</div>
        <div class="spacer"></div>
        <div class="tip-line">${I.info}<span>${t('Claude 앱은 스킬 폴더가 없어서 ZIP으로 올려요. 스킬 화면에서 <b>ZIP 내보내기</b> → Claude <b>설정 › 기능 › 스킬</b>에서 업로드하세요. 내보낸 뒤 라이브러리가 바뀌면 개요에 알려 드려요.')}</span></div></div>
      <div class="spacer"></div>
      <div class="note">${t('기본 폴더 — Claude Code {a}, Codex {b} (예전 {c}), Gemini CLI {d}, Grok Build {e}, Antigravity {f}, Cursor {g}, Windsurf {h}.', {
        a: m('~/.claude/skills'), b: m('~/.agents/skills'), c: m('~/.codex/skills'), d: m('~/.gemini/skills'), e: m('~/.grok/skills'),
        f: m('~/.gemini/antigravity/skills'), g: m('~/.cursor/skills'), h: m('~/.codeium/windsurf/skills'),
      })}<br/>${t('프로젝트 폴더 — {a} · {b} · {c} · {d} · {e} · {f} · {g}. 경로가 다르면 ‘경로 바꾸기’로 맞춰 주세요.', {
        a: m('.claude/skills'), b: m('.agents/skills'), c: m('.gemini/skills'), d: m('.grok/skills'), e: m('.agent/skills'), f: m('.cursor/skills'), g: m('.windsurf/skills'),
      })}</div>
    </div>`;
  }

  // ───────────────────────── 테마 ─────────────────────────
  function pageLook() {
    const th = S.settings.theme;
    const b = TH.base(th);
    const cTxt = TH.contrast(b.text, b.bg), cAcc = TH.contrast(b.accent, b.bg);
    const warns = [];
    if (cTxt < 4.5) warns.push(t('글자와 배경 대비가 {r}:1이에요 — 4.5:1 아래면 읽기 어려워요', { r: cTxt.toFixed(1) }));
    if (cAcc < 3) warns.push(t('강조색이 배경과 잘 구분되지 않아요 ({r}:1)', { r: cAcc.toFixed(1) }));
    const tile = (v, l, pv) => `<button class="mode-tile ${th.mode === v ? 'active' : ''}" data-seg="mode" data-v="${v}"><div class="pv ${pv}"><i></i><i></i></div>${l}</button>`;
    const sws = Object.entries(TH.PRESETS).map(([id, p]) => {
      const c = b.dark ? p.dark : p.light;
      return `<button class="swatch ${th.preset === id ? 'active' : ''}" data-seg="preset" data-v="${id}"><span class="chipset"><i style="background:${c.bg}"></i><i style="background:${c.text}"></i><i style="background:${c.accent}"></i></span>${t(p.name)}</button>`;
    }).join('');
    const custom = th.bg || th.text || th.accent;
    const sample = S.snap.skills[0] || { slug: 'example-skill', description: t('미리보기용 스킬이에요.'), installs: {}, tags: [t('예시')], issues: [], updated: Date.now() };
    return `<div class="page">
      <div class="page-head"><div class="t"><h1>${t('테마')}</h1><p>${t('배경·글자·강조색 세 가지만 고르면 나머지는 자동으로 맞춰요.')}</p></div></div>
      <div class="preview-wrap"><div class="grid2"><div>${skillCard(sample).replace('data-act="open"', 'data-act=""')}</div>
        <div class="card"><div class="rows">${row(t('예시 설정'), t('설명 문장은 이렇게 보여요'), sw(`aria-label="${t('예시')}" data-noop`, true))}${row(t('버튼'), '', btn('', t('보조'), { cls: 'sm' }) + btn('', t('주 버튼'), { cls: 'sm primary' }))}</div></div></div></div>
      <h2>${t('모드')}</h2>
      <div class="mode-tiles">${tile('system', t('시스템 설정 따라가기'), 'sys')}${tile('light', t('라이트'), 'light')}${tile('dark', t('다크'), 'dark')}</div>
      <h2>${t('색 테마')}</h2>
      <div class="swatches">${sws}</div>
      <h2>${t('직접 고르기')} <span class="sub">${custom ? t('프리셋 위에 덮어쓴 색이 있어요') : t('프리셋 색을 쓰는 중')}</span></h2>
      <div class="card"><div class="rows">
        ${row(t('배경'), '', `<span class="colorf"><input type="color" id="c-bg" data-color="bg" value="${b.bg}"/><span class="mono">${b.bg}</span></span>`)}
        ${row(t('글자'), '', `<span class="colorf"><input type="color" id="c-text" data-color="text" value="${b.text}"/><span class="mono">${b.text}</span></span>`)}
        ${row(t('강조색'), t('선택된 메뉴, 주 버튼, 업데이트 표시에만 써요'), `<span class="colorf"><input type="color" id="c-accent" data-color="accent" value="${b.accent}"/><span class="mono">${b.accent}</span></span>`)}
        ${row(t('프리셋 색으로 되돌리기'), '', btn('colorReset', t('되돌리기'), { cls: 'sm', disabled: !custom }))}
      </div>${warns.length ? `<div class="spacer"></div><div class="issues">${warns.map(w => `<div class="warn">${I.alert}<span>${w}</span></div>`).join('')}</div>` : ''}</div>
      <h2>${t('글자')}</h2>
      <div class="card"><div class="rows">
        ${row(t('글꼴'), '', seg('font', Object.entries(TH.FONTS).map(([id, f]) => [id, t(f.name)]), th.font))}
        ${row(t('화면 배율'), '', seg('zoom', TH.ZOOMS.map(z => [z, z + '%']), th.zoom))}
      </div></div>
    </div>`;
  }

  // ───────────────────────── 알림·단축키 ─────────────────────────
  function pageAlerts() {
    const s = S.settings;
    const hk = S.rec
      ? `<span class="tag attn">${t('새 단축키를 누르세요… (Esc 취소)')}</span>${btn('recCancel', t('취소'), { cls: 'sm ghost' })}`
      : `<kbd>${esc(accelLabel(s.hotkey, S.platform))}</kbd>${btn('recStart', t('바꾸기'), { cls: 'sm', disabled: !s.hotkeyEnabled })}`;
    return `<div class="page">
      <div class="page-head"><div class="t"><h1>${t('알림·단축키')}</h1><p>${t('알림은 드물게, 중요할 때만 보내요.')}</p></div></div>
      <h2>${t('단축키')}</h2>
      <div class="card"><div class="rows">
        ${row(t('어디서든 검색 열기'), t('다른 앱을 쓰다가도 이 단축키로 라이브러리를 열고 검색칸에 바로 입력해요. 한 번 더 누르면 숨겨요.'), sw('data-set="hotkeyEnabled"', s.hotkeyEnabled))}
        ${row(t('단축키'), isMac() ? t('⌘·⌥·⌃·⇧ 중 하나 이상과 글자·숫자·F키를 같이 눌러요.') : t('Ctrl·Alt·Shift 중 하나 이상과 글자·숫자·F키를 같이 눌러요.'), hk)}
      </div>${S.hotkeyError ? `<div class="spacer"></div><div class="err">${I.alert}<span>${esc(S.hotkeyError)}</span></div>` : ''}</div>
      <h2>${t('창 안 단축키')}</h2>
      <div class="card"><div class="rows">
        ${row(t('검색'), '', `<kbd>/</kbd> <kbd>${mk('F')}</kbd>`)}
        ${row(t('링크·코드 가져오기'), '', `<kbd>${mk('N')}</kbd>`)}
        ${row(t('저장 (편집 중)'), '', `<kbd>${mk('S')}</kbd>`)}
        ${row(t('뒤로 · 닫기'), '', '<kbd>Esc</kbd>')}
      </div></div>
      <h2>${t('알림')}</h2>
      <div class="card"><div class="rows">
        ${row(t('새 스킬 알림'), t('설치 위치에 라이브러리에 없는 스킬이 새로 생기면 알려요 (스킬마다 한 번, 앱을 다시 켜도 같은 걸로 또 울리지 않아요)'), sw('data-set="notifyExternal"', s.notifyExternal))}
      </div></div>
    </div>`;
  }

  // ───────────────────────── 일반 ─────────────────────────
  function pageGeneral() {
    const s = S.settings;
    const up = !S.release
      ? `<span class="note">${t('개발 빌드라 업데이트를 확인하지 않아요')}</span>`
      : S.update ? btn('updatePrompt', t('v{v} 업데이트', { v: esc(S.update.version) }), { cls: 'primary' }) : btn('updateCheck', t('지금 확인'), {});
    const sysName = L10N.detect() === 'ko' ? '한국어' : 'English';
    return `<div class="page">
      <div class="page-head"><div class="t"><h1>${t('일반')}</h1><p>${t('언어, 라이브러리 폴더, 동기화, 시작·업데이트 설정이에요.')}</p></div></div>
      <h2>${t('언어')}</h2>
      <div class="card"><div class="rows">
        ${row(t('화면 언어'), t('시스템을 고르면 운영체제 언어(지금 {name})를 따라가요.', { name: sysName }), seg('language', [['system', t('시스템')], ['en', 'English'], ['ko', '한국어']], s.language || 'system'))}
      </div></div>
      <h2>${t('동기화')}</h2>
      <div class="card"><div class="rows">
        ${row(t('자동 동기화'), t('라이브러리에서 고치면 설치된 곳에도 바로 반영해요 (설치 위치에서 따로 고친 설치본은 건드리지 않아요)'), sw('data-set="autoSync"', s.autoSync))}
      </div></div>
      <h2>${t('라이브러리 폴더')}</h2>
      <div class="card"><div class="rows">
        ${row(t('위치'), `<span class="mono">${esc(S.snap.libraryDir)}</span>${s.libraryDir ? '' : ' ' + t('(기본)')}`, btn('openSpecial', t('열기'), { cls: 'sm', icon: 'folder', arg: 'library' }) + btn('libraryChange', t('바꾸기'), { cls: 'sm' }) + (s.libraryDir ? btn('libraryReset', t('기본값'), { cls: 'sm ghost' }) : ''))}
        ${row(t('휴지통'), t('지우거나 덮어쓴 스킬은 여기로 옮겨져요. 실수로 지워도 되살릴 수 있어요.'), btn('openSpecial', t('휴지통 열기'), { cls: 'sm', arg: 'trash' }))}
      </div><div class="spacer"></div><div class="note">${t('Git이나 클라우드 드라이브로 동기화되는 폴더를 고르면 여러 컴퓨터에서 같은 라이브러리를 쓸 수 있어요. 빈 폴더를 고르면 지금 스킬을 복사해 가요.')}</div></div>
      <h2>${t('시작·창')}</h2>
      <div class="card"><div class="rows">
        ${row(t('시스템 시작 시 자동 실행'), t('켜 두면 트레이에서 설치 위치를 지켜보고 새 스킬을 알려요'), sw('data-set="autostart"', s.autostart))}
        ${row(t('창을 닫으면 트레이로'), t('끄면 창을 닫을 때 앱이 완전히 꺼져요'), sw('data-set="closeToTray"', s.closeToTray))}
      </div></div>
      <h2>${t('업데이트')}</h2>
      <div class="card"><div class="rows">
        ${row(t('지금 버전 v{v}', { v: esc(S.version) }), S.update ? t('새 버전 v{v}이 있어요', { v: esc(S.update.version) }) : '', up)}
        ${row(t('업데이트 자동 확인'), t('3시간마다 확인하고 설치 전에 알려드려요'), sw('data-set="autoUpdate"', s.autoUpdate))}
        ${row(t('패치노트'), '', btn('historyPage', t('패치노트 보기')))}
      </div></div>
      <h2>${t('데이터')}</h2>
      <div class="card"><div class="rows">
        ${row(t('데이터 폴더'), t('<span class="mono">{dir}</span> — 설정(settings.json)과 설치 기록(installs.json)', { dir: esc(S.dataDir) }), btn('openSpecial', t('열기'), { cls: 'sm', icon: 'folder', arg: 'data' }))}
      </div></div>
      <h2>${t('정보')}</h2>
      <div class="card"><div class="rows">
        ${row('Skills Library', t('오픈 소스(MIT)예요. 버그 제보·제안은 GitHub에 남겨 주세요.'), btn('openRepo', 'GitHub', { cls: 'sm', icon: 'github' }) + btn('openSponsor', t('후원'), { cls: 'sm', icon: 'heart' }))}
      </div></div>
    </div>`;
  }

  // ───────────────────────── 스킬 건강 ─────────────────────────
  // 고정비 = name + description이 매 세션 차지하는 토큰(추정). 발동 = 이 컴퓨터의 에이전트 로그에서 읽은 스킬 호출 횟수.
  // 로그가 없으면 0이 아니라 "측정 안 됨"으로 보여줘요 (값이 null).
  const tok = n => (n >= 1000 ? (n / 1000).toFixed(1) + 'k' : String(n || 0));
  const estTag = () => `<span class="tag est" title="${esc(t('토크나이저가 아니라 글자 종류별 가중치로 어림한 값이에요'))}">${t('추정')}</span>`;
  const healthOf = slug => (S.health ? S.health.skills.find(x => x.slug === slug) : null);
  const naCell = () => `<span class="na" title="${esc(t('측정 안 됨 — 0회와 달라요'))}">—</span>`;
  const usesCell = n => (n == null ? naCell() : String(n));
  const WHY = () => ({
    noLogs: t('에이전트 로그를 찾지 못했어요'),
    unreadable: t('에이전트 로그를 읽지 못했어요'),
    agentNotMeasured: t('로그를 읽는 에이전트(Claude Code)에는 설치돼 있지 않아요'),
    shortLogs: t('남아 있는 로그가 너무 짧아요'),
  });
  /** 판정 근거 하나 → { text: 실제 값, limit: 기준 }. 판단은 Rust core의 health::judge가 하고, 여기서는 문장만 만들어요. */
  function reasonParts(x, r) {
    const n = r.actual, d = r.limit, h = S.health;
    switch (r.code) {
      case 'lastUsed': return {
        text: n == null ? t('읽은 로그 {n}일치에 발동 기록 없음', { n: Math.min(h.usage.coverageDays || 0, Math.max(h.windows[1], h.config.deadAfterDays)) })
          : n === 0 ? t('마지막 발동 오늘') : t('마지막 발동 {n}일 전', { n }),
        limit: x.verdict === 'active' ? t('{d}일 이내', { d }) : t('{d}일 이상', { d }),
      };
      case 'uses': return { text: t('최근 {d}일 발동 {n}회', { d, n }), limit: x.verdict === 'active' ? t('1회 이상') : t('0회') };
      case 'measuredInstalls': return { text: t('발동을 셀 수 있는 에이전트에 설치 {n}곳', { n }), limit: t('{n}곳 이상', { n: d }) };
      case 'installs': return { text: t('켜진 설치 위치에 설치 {n}곳', { n }), limit: t('{n}곳 이상', { n: d }) };
      case 'age': return { text: n == null ? t('들어온 때를 몰라 오래된 스킬로 봄') : t('추가·설치한 지 {n}일', { n }), limit: t('{d}일 이상', { d }) };
      case 'logDays': return { text: n == null ? t('에이전트 로그 없음') : t('남아 있는 로그 {n}일치', { n }), limit: t('{d}일치 이상', { d }) };
      default: return { text: t('에이전트 로그를 읽지 못했어요'), limit: '' };
    }
  }
  const reasonLine = (x, r) => { const p = reasonParts(x, r); return p.limit ? t('{actual} (기준: {limit})', { actual: p.text, limit: p.limit }) : p.text; };
  /** 상세 화면 검사 칸: 판정과 그 근거를 실제 값 · 기준으로 나란히. */
  function verdictWhy(slug) {
    const x = healthOf(slug);
    if (!x || !x.reasons.length) return '';
    return `<div class="why"><div class="why-h">${t('사용 판정')} ${verdictTag(x)}</div>
      <table><thead><tr><th>${t('실제 값')}</th><th>${t('판정 기준')}</th></tr></thead><tbody>${x.reasons.map(r => { const p = reasonParts(x, r); return `<tr><td>${esc(p.text)}</td><td>${esc(p.limit) || '—'}</td></tr>`; }).join('')}</tbody></table>
      ${x.verdict === 'dead' ? `<div class="note">${t('기간 안에 쓴 기록이 없다는 뜻이고, 스킬에 문제가 있다는 뜻은 아니에요. 기간은 스킬 건강에서 바꿀 수 있어요.')}${esc(elsewhere(x.slug))}</div>` : ''}</div>`;
  }
  /** 로그를 읽지 않는 에이전트에도 설치돼 있으면, 거기서 쓴 건 모른다고 알려줘요. */
  function elsewhere(slug) {
    const s = skillBy(slug), read = S.health.usage.sources;
    const other = s && enabledTargets().some(tg => !read.includes(tg.agent) && s.installs[tg.id] && s.installs[tg.id] !== 'notInstalled');
    return other ? ' ' + t('Claude Code 기록만 읽어서, 다른 에이전트에서 썼는지는 알 수 없어요.') : '';
  }
  function verdictTag(x) {
    const days = S.health.config.deadAfterDays;
    switch (x.verdict) {
      case 'active': return `<span class="tag muted">${t('쓰는 중')}</span>`;
      case 'dead': return `<span class="tag idle" title="${esc(x.reasons.slice(0, 2).map(r => reasonLine(x, r)).concat(elsewhere(x.slug).trim() || []).join('\n'))}">${t('오래 안 씀')}</span>`;
      case 'tooNew': return `<span class="tag muted" title="${esc(t('만들거나 설치한 지 {d}일이 안 돼서 아직 판단하지 않아요', { d: days }))}">${t('새 스킬 · 판단 전')}</span>`;
      case 'unmeasured': return `<span class="tag muted" title="${esc(WHY()[x.unmeasured] || '')}">${t('측정 안 됨')}</span>`;
      default: return `<span class="tag muted">${t('설치 안 됨')}</span>`;
    }
  }

  async function loadHealth(quiet) {
    if (S.healthBusy) { S.healthAgain = true; return; }
    S.healthBusy = true;
    if (!quiet) render();
    let h = null;
    try { h = await call('health_report'); } catch (e) { if (!quiet) toast(typeof e === 'string' ? e : (e && e.message) || String(e), true); }
    S.healthBusy = false;
    if (h) S.health = h;
    render();
    if (S.healthAgain) { S.healthAgain = false; loadHealth(true); }
  }
  // 스킬이나 설치 상태가 바뀌면 조용히 다시 계산해요.
  const refreshHealth = debounce(() => loadHealth(true), 600);

  /** 개요 맨 위 한 줄 요약. */
  function healthBar() {
    const h = S.health;
    if (!h) return S.healthBusy ? `<div class="card hbar"><div class="tip-line">${I.pulse}<span>${t('스킬 건강을 계산하는 중…')}</span></div></div><div class="spacer"></div>` : '';
    if (!h.totals.skills) return '';
    const T = h.totals, d = h.windows[0];
    const parts = [t('컨텍스트 <b>{tok} tok</b>(추정)/세션', { tok: tok(T.installedTokens) })];
    if (T.uses30 == null) parts.push(t('최근 {d}일 발동 <b>측정 안 됨</b>', { d }));
    else {
      parts.push(t('최근 {d}일 발동 <b>{n}회</b>', { d, n: T.uses30 }));
      parts.push(h.usage.shortLogs ? t('오래 안 쓴 스킬 <b>판단 전</b>') : t('오래 안 쓴 스킬 <b>{n}개</b>', { n: T.dead }));
      if (T.dead) parts.push(t('정리 시 <b>{tok} tok</b> 절약', { tok: tok(T.deadTokens) }));
    }
    return `<div class="card hbar"><div class="tip-line">${I.pulse}<span>${parts.join(' · ')}</span></div>${btn('goto', t('건강 리포트'), { cls: T.dead ? 'primary sm' : 'sm', arg: 'health' })}</div><div class="spacer"></div>`;
  }

  /** 스킬 화면 머리말 아래 한 줄. */
  function healthLine(slug) {
    const x = healthOf(slug);
    if (!x) return '';
    const h = S.health, d = h.windows[0];
    const parts = [t('고정비 <b>{n} tok</b>(추정)', { n: x.cost.tokens })];
    if (x.uses30 == null) parts.push(t('발동 횟수 측정 안 됨'));
    else {
      parts.push(t('최근 {d}일 {n}회', { d, n: x.uses30 }));
      if (x.verdict === 'dead') parts.push(`<b>${esc(reasonLine(x, x.reasons[0]))}</b>`);
      else parts.push(x.lastUsed ? t('마지막 발동 {when}', { when: ago(x.lastUsed) }) : t('최근 {d}일 발동 기록 없음', { d: Math.max(h.windows[1], h.config.deadAfterDays) }));
    }
    return `<div class="hline">${I.pulse}<span>${parts.join(' · ')}</span>${verdictTag(x)}${x.bloated ? `<span class="tag warn">${t('압축 후보')}</span>` : ''}</div>`;
  }

  const H_SORT = {
    name: x => x.slug,
    cost: x => x.cost.tokens,
    uses30: x => (x.uses30 == null ? -1 : x.uses30),
    uses90: x => (x.uses90 == null ? -1 : x.uses90),
    last: x => x.lastUsed || 0,
    verdict: x => ['dead', 'unmeasured', 'tooNew', 'active', 'notInstalled'].indexOf(x.verdict),
  };
  function healthSorted() {
    const key = H_SORT[S.hSort] ? S.hSort : 'cost';
    const f = H_SORT[key];
    return S.health.skills.slice().sort((a, b) => {
      const x = f(a), y = f(b);
      const c = typeof x === 'string' ? x.localeCompare(y) : x - y;
      return c * S.hDir || a.slug.localeCompare(b.slug);
    });
  }
  const hTh = (key, label, cls) => `<th class="${cls || ''}" aria-sort="${S.hSort === key ? (S.hDir > 0 ? 'ascending' : 'descending') : 'none'}"><button class="th-sort ${S.hSort === key ? 'on' : ''}" data-act="hSort" data-arg="${key}" title="${esc(t('이 열로 정렬'))}">${label}<span class="dir">${S.hSort === key ? (S.hDir > 0 ? '▲' : '▼') : ''}</span></button></th>`;

  function usageNote(h) {
    const U = h.usage;
    if (!U.measured) {
      const why = U.reason === 'unreadable' ? t('에이전트 로그가 있는데 읽지 못했어요 (폴더 권한을 확인해 주세요).') : t('이 컴퓨터에서 Claude Code 로그를 찾지 못했어요.');
      return `<div class="card banner warn"><div class="tip-line">${I.info}<span>${why} ${t('그래서 발동 횟수는 <b>측정 안 됨</b>이에요 — 0회와 달라요. 오래 안 쓴 스킬도 판단하지 않아요. 고정비(추정)는 로그 없이도 계산해요.')}</span></div></div>`;
    }
    const out = [t('Claude Code 로그 파일 {n}개를 읽었어요 ({roots}).', { n: U.files, roots: U.roots.map(r => `<span class="mono">${esc(r)}</span>`).join(', ') })];
    if (U.coverageDays != null) out.push(t('남아 있는 로그는 약 {n}일치예요.', { n: U.coverageDays }));
    if (U.shortLogs) out.push(t('로그가 일주일치도 안 돼서 오래 안 쓴 스킬은 아직 판단하지 않아요.'));
    else if (U.coverageDays != null && U.coverageDays < h.windows[1]) out.push(t('그보다 오래된 발동은 셀 수 없어요 — Claude Code는 오래된 로그를 지워요 (기본 30일, cleanupPeriodDays 설정).'));
    if (U.filesFailed) out.push(t('읽지 못한 파일 {n}개는 건너뛰었어요.', { n: U.filesFailed }));
    if (U.badLines) out.push(t('깨진 줄 {n}개는 건너뛰었어요.', { n: U.badLines }));
    out.push(t('Codex·Gemini 같은 다른 에이전트의 로그는 아직 읽지 않아요. 로그는 읽기만 하고 어디로도 보내지 않아요.'));
    return `<div class="note hnote">${out.join(' ')}</div>`;
  }

  function suggestionCard(x) {
    const g = x.suggestion;
    return `<div class="card sg">
      <div class="sg-head"><button class="mono sg-nm" data-act="open" data-arg="${esc(x.slug)}">${esc(x.slug)}</button><span class="tag warn">${t('{n}자', { n: x.cost.descChars })}</span>
        <span class="note">${t('description {a} tok → 초안 {b} tok · 약 {c} tok 절약(추정)', { a: x.cost.descTokens, b: g.draftTokens, c: g.savesTokens })}</span><span class="gap"></span>
        ${btn('sgCopy', t('초안 복사'), { cls: 'sm', icon: 'copy', arg: x.slug })}${btn('openEdit', t('편집 열기'), { cls: 'sm', icon: 'edit', arg: x.slug })}</div>
      <div class="sg-draft">${esc(g.draft)}</div>
      ${g.triggers.length
        ? `<div class="note">${t('“언제 쓰는지”로 보이는 문장 (핵심 트리거)')}</div><ul class="sg-trig">${g.triggers.map(s => `<li>${esc(s)}</li>`).join('')}</ul>`
        : `<div class="note">${t('“언제 쓰는지”를 말하는 문장을 찾지 못했어요 — 어떤 요청에 써야 하는지 한 문장으로 직접 적어 주세요.')}</div>`}
    </div>`;
  }

  function pageHealth() {
    const h = S.health;
    const head = actions => `<div class="page-head"><div class="t"><h1>${t('스킬 건강')}</h1><p>${t('이 스킬, 값어치 있나? 매 세션 차지하는 컨텍스트(추정)와 실제로 불린 횟수를 같이 봐요.')}</p></div><div class="actions">${actions}</div></div>`;
    if (!h) {
      return `<div class="page">${head('')}<div class="card"><div class="empty"><b>${S.healthBusy ? t('계산하는 중…') : t('아직 계산하지 않았어요')}</b>${t('스킬 목록과 이 컴퓨터의 에이전트 로그를 읽어요.')}</div>${S.healthBusy ? '' : `<div class="center">${btn('healthRefresh', t('지금 계산'), { cls: 'primary' })}</div>`}</div></div>`;
    }
    const T = h.totals, U = h.usage, cfg = h.config, d1 = h.windows[0], d2 = h.windows[1];
    const dead = h.skills.filter(x => x.verdict === 'dead');
    const bloated = h.skills.filter(x => x.suggestion);
    const actions = btn('healthRefresh', t('다시 계산'), { icon: 'refresh', disabled: S.healthBusy })
      + (dead.length ? btn('archiveDead', t('오래 안 쓴 스킬 {n}개 보관', { n: dead.length }), { cls: 'primary', icon: 'archive' }) : '');

    const kUses = T.uses30 == null
      ? `<span class="v na">${t('측정 안 됨')}</span><span class="s">${WHY()[U.reason] || ''}</span>`
      : `<span class="v">${t('{n}<small>회</small>', { n: T.uses30 })}</span><span class="s">${t('최근 {d}일 {n}회', { d: d2, n: T.uses90 })}</span>`;
    const kDead = !U.measured || U.shortLogs
      ? `<span class="v na">${t('판단 전')}</span><span class="s">${t('로그가 충분해야 판단해요')}</span>`
      : `<span class="v">${t('{n}<small>개</small>', { n: T.dead })}</span><span class="s">${T.dead ? t('정리 시 {tok} tok 절약(추정)', { tok: tok(T.deadTokens) }) : t('{d}일 동안 안 불린 설치 스킬 없음', { d: cfg.deadAfterDays })}</span>`;

    const rows = healthSorted().map(x => `<tr class="click" data-act="open" data-arg="${esc(x.slug)}">
        <td class="nm"><span class="mono">${esc(x.slug)}</span><small>${t('description {n}자', { n: x.cost.descChars })}${x.bloated ? ` · <span class="warn-t">${t('압축 후보')}</span>` : ''}</small></td>
        <td class="r num">${x.cost.tokens}</td>
        <td class="r num">${usesCell(x.uses30)}</td>
        <td class="r num">${usesCell(x.uses90)}</td>
        <td>${x.lastUsed ? ago(x.lastUsed) : naCell()}</td>
        <td>${verdictTag(x)}</td>
        <td class="r">${btn('archiveSkill', t('보관'), { cls: x.verdict === 'dead' ? 'sm primary' : 'sm ghost', icon: 'archive', arg: x.slug, title: t('지우지 않고 보관함으로 옮겨요') })}</td></tr>`).join('');

    const tgRows = h.targets.map(tc => {
      const tg = S.snap.targets.find(z => z.id === tc.id);
      return `<tr><td>${agentBadge(tc.agent)}</td>
        <td class="nm">${esc(tg ? tName(tg) : tc.name)}${tg ? `<small class="mono">${esc(tg.path)}</small>` : ''}</td>
        <td class="r num">${tc.skills}</td><td class="r num">${tok(tc.tokens)}</td>
        <td>${tc.measured ? `<span class="status ok">${t('발동 횟수 읽음')}</span>` : `<span class="status">${t('발동 횟수 읽지 않음')}</span>`}</td></tr>`;
    }).join('');

    const arRows = h.archived.map(a => `<tr>
        <td class="nm"><span class="mono">${esc(a.slug)}</span><small>${esc(a.description || t('설명이 없어요'))}</small></td>
        <td class="r num">${a.cost.tokens}</td>
        <td>${a.at ? ago(a.at) : '—'}</td>
        <td class="r">${btn('unarchive', t('복원'), { cls: 'sm', icon: 'restore', arg: a.slug, title: a.uninstalled.length ? t('라이브러리로 되돌리고, 보관할 때 치운 설치 위치 {n}곳에 다시 설치해요', { n: a.uninstalled.length }) : t('라이브러리로 되돌려요') })}</td></tr>`).join('');

    return `<div class="page">
      ${head(actions)}
      ${U.measured ? '' : usageNote(h) + '<div class="spacer"></div>'}
      <div class="grid4">
        <div class="card kpi"><span class="k">${t('매 세션 고정비')} ${estTag()}</span><span class="v">${tok(T.installedTokens)}<small>tok</small></span><span class="s">${t('설치된 스킬 {n}개의 name + description', { n: T.installedSkills })}</span></div>
        <div class="card kpi"><span class="k">${t('최근 {d}일 발동', { d: d1 })}</span>${kUses}</div>
        <div class="card kpi"><span class="k">${t('오래 안 쓴 스킬')}</span>${kDead}</div>
        <div class="card kpi"><span class="k">${t('비대한 description')}</span><span class="v ${T.bloated ? 'warn' : ''}">${t('{n}<small>개</small>', { n: T.bloated })}</span><span class="s">${T.bloated ? t('줄이면 약 {tok} tok 절약(추정)', { tok: tok(T.bloatTokens) }) : t('{n}자를 넘는 description 없음', { n: cfg.descMaxChars })}</span></div>
      </div>
      ${U.measured ? usageNote(h) : ''}

      <h2>${t('스킬별')} <span class="sub">${t('{n}개 · 라이브러리 전체 {tok} tok(추정)', { n: T.skills, tok: tok(T.libraryTokens) })}</span></h2>
      <div class="card flush">${h.skills.length ? `<table class="tbl htbl"><colgroup><col/><col class="c-size"/><col class="c-num"/><col class="c-num"/><col class="c-when"/><col class="c-status"/><col class="c-act-sm"/></colgroup>
        <thead><tr>${hTh('name', t('스킬'))}${hTh('cost', t('고정비'), 'r')}${hTh('uses30', t('{d}일', { d: d1 }), 'r')}${hTh('uses90', t('{d}일', { d: d2 }), 'r')}${hTh('last', t('마지막 발동'))}${hTh('verdict', t('상태'))}<th class="r">${t('동작')}</th></tr></thead>
        <tbody>${rows}</tbody></table>`
        : `<div class="empty"><b>${t('라이브러리에 스킬이 없어요')}</b>${t('스킬을 만들거나 가져오면 여기에 나와요.')}</div>`}</div>

      <h2>${t('description 압축 제안')} <span class="sub">${bloated.length ? t('{n}자 초과 {m}개', { n: cfg.descMaxChars, m: bloated.length }) : ''}</span></h2>
      ${bloated.length
        ? `<div class="note hnote">${t('원문에서 첫 문장과 “언제 쓰는지” 문장만 추려 낸 초안이에요 (권장 길이 약 {n}자). 제안일 뿐이라 파일은 고치지 않아요 — 다듬어서 편집 화면에서 직접 저장해 주세요.', { n: bloated[0].suggestion.targetChars })}</div>${bloated.map(suggestionCard).join('')}`
        : `<div class="card"><div class="tip-line">${I.check}<span>${t('{n}자를 넘는 description이 없어요.', { n: cfg.descMaxChars })}</span></div></div>`}

      <h2>${t('설치 위치별 고정비')} <span class="sub">${t('그 폴더에 있는 스킬 전부 (라이브러리 밖 스킬 포함) · 추정')}</span></h2>
      <div class="card flush"><table class="tbl"><colgroup><col class="c-agent"/><col/><col class="c-num"/><col class="c-num"/><col class="c-status-w"/></colgroup>
        <thead><tr><th></th><th>${t('이름')}</th><th class="r">${t('스킬')}</th><th class="r">tok</th><th>${t('발동 횟수')}</th></tr></thead><tbody>${tgRows}</tbody></table></div>

      <h2>${t('보관함')} <span class="sub">${h.archived.length ? t('{n}개 · {tok} tok 절약 중(추정)', { n: T.archived, tok: tok(T.archivedTokens) }) : ''}</span></h2>
      <div class="card flush">${h.archived.length ? `<table class="tbl"><colgroup><col/><col class="c-num"/><col class="c-when"/><col class="c-act-sm"/></colgroup>
        <thead><tr><th>${t('스킬')}</th><th class="r">${t('고정비')}</th><th>${t('보관한 때')}</th><th class="r">${t('동작')}</th></tr></thead><tbody>${arRows}</tbody></table>`
        : `<div class="empty"><b>${t('보관한 스킬이 없어요')}</b>${t('보관하면 지우지 않고 라이브러리 폴더의 _archive/로 옮겨요. 여기서 언제든 복원할 수 있어요.')}</div>`}</div>
      ${h.archived.length ? `<div class="note hnote">${t('보관한 스킬은 라이브러리 폴더의 <span class="mono">_archive/</span>에 그대로 있어요. 따로 고친 설치본과 Claude 앱에 올린 ZIP은 이 앱이 치우지 않으니, 남아 있으면 직접 정리해 주세요.')}</div>` : ''}

      <h2>${t('기준')}</h2>
      <div class="card"><div class="rows">
        ${row(t('오래 안 쓴 스킬 기준 기간'), t('켜진 설치 위치에 설치돼 있는데 이 기간 동안 한 번도 안 불리면 오래 안 쓴 스킬로 봐요. 그보다 새 스킬은 판단하지 않아요.'), seg('hDead', [30, 60, 90].map(n => [n, t('{d}일', { d: n })]), cfg.deadAfterDays))}
        ${row(t('description 압축 후보 기준'), t('이 글자 수를 넘으면 압축 후보로 표시해요. 스킬 규칙의 상한은 1024자예요.'), seg('hDesc', [300, 500, 1024].map(n => [n, t('{n}자', { n })]), cfg.descMaxChars))}
      </div><div class="spacer"></div>
      <div class="note">${t('추정식: <span class="mono">{f}</span> — 스킬마다 name과 description 전체를 세요. 실제 토크나이저가 아니라 넉넉하게 잡은 어림값이라, 실제 값과 다를 수 있어요.', { f: esc(h.formula) })}</div></div>
    </div>`;
  }

  async function archiveSkills(slugs, dead) {
    if (!slugs.length) return;
    if (S.page === 'skill' && slugs.includes(S.slug) && !(await leaveOk())) return;
    const list = slugs.slice(0, 8).map(s => `<span class="mono">${esc(s)}</span>`).join(', ') + (slugs.length > 8 ? ' …' : '');
    const r = await ask({
      title: dead ? t('오래 안 쓴 스킬 {n}개를 보관할까요?', { n: slugs.length }) : t('{name}을(를) 보관할까요?', { name: slugs[0] }),
      msg: (dead ? list + '<br><br>' : '') + (dead && slugs.some(elsewhere) ? t('Claude Code 기록만 읽어서, 다른 에이전트에서 썼는지는 알 수 없어요.') + ' ' : '') + t('지우지 않아요. 라이브러리 폴더의 <span class="mono">_archive/</span>로 옮기고, 이 앱이 설치했고 따로 고치지 않은 설치본은 휴지통으로 옮겨요. 따로 고친 설치본은 그대로 둬요. 보관함에서 언제든 복원할 수 있어요.'),
      ok: t('보관'),
    });
    if (r !== 'ok') return;
    const res = await run(() => call('skill_archive', { slugs }));
    if (!res) return;
    take(res);
    S.health = res.health;
    if (S.page === 'skill' && slugs.includes(S.slug)) { S.draft = null; S.file = null; S.issues = null; S.detail = null; S.slug = null; S.page = 'health'; }
    render();
    const kept = [...new Set(res.archived.flatMap(a => a.kept))];
    if (res.errors.length) toast(res.errors[0], true);
    else if (kept.length) toast(t('보관했어요 — 따로 고친 설치본은 그대로 뒀어요: {names}', { names: kept.join(', ') }));
    else toast(t('{n}개 보관했어요 — 보관함에서 복원할 수 있어요', { n: res.archived.length }));
  }

  async function unarchiveSkill(slug) {
    const res = await run(() => call('skill_unarchive', { slug }));
    if (!res) return;
    take(res);
    S.health = res.health;
    render();
    const r = res.restored;
    if (r.errors.length) toast(r.errors[0], true);
    else toast(r.reinstalled.length ? t('복원했어요 — 다시 설치한 곳: {names}', { names: r.reinstalled.join(', ') }) : t('라이브러리로 복원했어요'));
  }

  async function setHealthCfg(patch) {
    await setSettings({ health: patch });
    await loadHealth(true);
  }

  // ───────────────────────── 정리 ─────────────────────────
  // 꼬이지 않게: 먼저 버전을 하나로 맞추고, 그다음 예전 위치를 옮겨요. 밀려난 내용은 모두 휴지통에 백업해요.
  function cleanupBanner() {
    const c = S.snap.counts;
    const parts = [];
    if (c.divergent) parts.push(t('이름이 같은데 내용이 다른 스킬 <b>{n}개</b>', { n: c.divergent }));
    if (c.legacySkills) parts.push(t('예전 Codex 위치에 남은 스킬 <b>{n}개</b>', { n: c.legacySkills }));
    if (!parts.length) return '';
    return `<div class="card banner"><div class="tip-line">${I.sync}<span>${t('{parts} — 한 번에 맞출 수 있어요.', { parts: parts.join(' · ') })}</span></div>${btn('cleanupOpen', t('정리하기'), { cls: 'primary' })}</div><div class="spacer"></div>`;
  }

  function pickFor(d, mode) {
    if (mode === 'skip') return '';
    if (mode === 'library') return (d.versions.find(v => v.inLibrary) || d.versions[0]).hash;
    return d.suggested;
  }

  function versionRow(d, v) {
    const on = S.cleanup.picks[d.slug] === v.hash;
    const places = v.places.map(pl => pl.id === 'library'
      ? `<span class="pl"><span class="tag">${t('라이브러리')}</span></span>`
      : `<span class="pl">${agentBadge(pl.agent)}${esc(t(pl.name))}</span>`).join('');
    return `<button class="ver ${on ? 'on' : ''}" data-act="cuPick" data-arg="${esc(d.slug)}" data-arg2="${esc(v.hash)}">
      <span class="radio"></span><span class="places">${places}</span>
      ${v.hash === d.suggested ? `<span class="tag attn">${t('가장 최근')}</span>` : ''}
      <span class="vmeta num">${ago(v.updated)} · ${t('파일 {n}개', { n: v.files })} · ${bytes(v.bytes)}</span></button>`;
  }

  function divergentBlock(d) {
    const skip = !S.cleanup.picks[d.slug];
    return `<div class="cu-skill"><div class="cu-name"><span class="mono">${esc(d.slug)}</span><small>${esc(d.description || '')}</small></div>
      <div class="vers">${d.versions.map(v => versionRow(d, v)).join('')}
        <button class="ver ${skip ? 'on' : ''}" data-act="cuPick" data-arg="${esc(d.slug)}" data-arg2=""><span class="radio"></span><span class="places muted">${t('그대로 두기')}</span></button></div></div>`;
  }

  function cleanupResult(r) {
    const done = [];
    if (r.imported) done.push(t('{n}개 가져옴', { n: r.imported }));
    if (r.unified) done.push(t('{n}개 버전 맞춤', { n: r.unified }));
    if (r.moved) done.push(t('{n}개 옮김', { n: r.moved }));
    if (r.duplicates) done.push(t('겹치는 {n}개 치움', { n: r.duplicates }));
    const lines = [...r.errors.map(e => `<div class="err">${I.alert}<span>${esc(e)}</span></div>`), ...r.skipped.map(e => `<div class="warn">${I.info}<span>${esc(e)}</span></div>`)];
    return `<div class="card"><div class="ok-line">${I.check}<span>${done.length ? t('{done} — 밀려난 내용은 휴지통에 있어요.', { done: done.join(' · ') }) : t('바뀐 게 없어요.')}</span>
      <span class="gap"></span>${btn('openSpecial', t('휴지통 열기'), { cls: 'sm ghost', arg: 'trash' })}</div>
      ${lines.length ? `<div class="spacer"></div><div class="issues">${lines.join('')}</div>` : ''}</div><div class="spacer"></div>`;
  }

  function pageCleanup() {
    const cu = S.cleanup;
    const head = (actions = '') => `<button class="back" data-act="goto" data-arg="overview">${I.back}${t('개요')}</button>
      <div class="page-head"><div class="t"><h1>${t('정리')}</h1><p>${t('흩어진 스킬을 한 번에 맞춰요. 밀려나는 내용은 모두 휴지통에 백업해서 되돌릴 수 있어요.')}</p></div><div class="actions">${actions}</div></div>`;
    if (!cu || !cu.plan) return `<div class="page">${head()}<div class="card"><div class="empty">${t('살펴보는 중…')}</div></div></div>`;
    const p = cu.plan;
    const nPick = p.divergent.filter(d => cu.picks[d.slug]).length;
    const willDo = nPick > 0 || (p.legacy && cu.legacy) || (p.external > 0 && cu.external);
    const result = cu.result ? cleanupResult(cu.result) : '';
    if (!p.divergent.length && !p.legacy && !p.external) {
      return `<div class="page">${head()}${result}<div class="card"><div class="empty"><b>${t('정리할 게 없어요')}</b>${t('라이브러리와 설치 위치가 깔끔해요.')}</div></div></div>`;
    }
    const lg = p.legacy;
    const lgCount = s => lg.skills.filter(x => x.state === s).length;
    const lgParts = lg ? [
      lgCount('move') ? t('옮길 것 {n}개', { n: lgCount('move') }) : '',
      lgCount('duplicate') ? t('현 위치에 이미 같은 게 있어 치울 것 {n}개', { n: lgCount('duplicate') }) : '',
      lgCount('differs') ? t('내용이 달라 위에서 버전을 골라야 하는 것 {n}개', { n: lgCount('differs') }) : '',
    ].filter(Boolean).join(' · ') : '';
    return `<div class="page">
      ${head(btn('cuApply', cu.busy ? t('정리하는 중…') : t('정리하기'), { cls: 'primary', icon: 'sync', disabled: !willDo || cu.busy }))}
      ${result}
      ${p.external ? `<h2>${t('1. 라이브러리에 없는 스킬')}</h2><div class="card"><div class="rows">
        ${row(t('설치 위치에만 있는 스킬 {n}개 가져오기', { n: p.external }), t('원본은 그대로 두고 라이브러리로 복사해 와요. 여러 곳에 이름이 같고 내용이 다르면, 가져온 뒤 다시 정리를 열어 버전을 골라 주세요.'), sw('data-cu="external"', cu.external))}
      </div></div>` : ''}
      ${p.divergent.length ? `<h2>${t('{i}. 이름이 같은데 내용이 다른 스킬', { i: p.external ? 2 : 1 })} <span class="sub">${t('{n}개 중 {m}개 맞춤', { n: p.divergent.length, m: nPick })}</span></h2>
        <div class="toolbar"><span class="note">${t('남길 버전을 하나 고르면 라이브러리와 설치된 곳 전부를 그 버전으로 맞춰요. 내용을 섞지는 않아요.')}</span><span class="gap"></span>
          ${seg('cuBulk', [['newest', t('모두 가장 최근 것')], ['library', t('모두 라이브러리 것')], ['skip', t('모두 그대로')]], cu.bulk)}</div>
        <div class="card flush">${p.divergent.map(divergentBlock).join('')}</div>` : ''}
      ${lg ? `<h2>${t('{i}. 예전 Codex 위치', { i: 1 + (p.external ? 1 : 0) + (p.divergent.length ? 1 : 0) })}</h2><div class="card"><div class="rows">
        ${row(t('예전 위치의 스킬 {n}개를 현 위치로 옮기기', { n: lg.skills.length }), `<span class="mono">${esc(lg.fromPath)}</span> → <span class="mono">${esc(lg.toPath)}</span><br/>${lgParts}`, sw('data-cu="legacy"', cu.legacy))}
      </div><div class="spacer"></div>
      <div class="tip-line">${I.info}<span>${t('내용이 같은 것만 옮기고, 다 옮겨지면 예전 위치는 꺼요. 쓰는 Codex가 예전 위치만 읽는 버전이면 옮긴 뒤 스킬이 안 보일 수 있어요 — 그럴 땐 설치 위치에서 ‘Codex (예전 위치)’를 다시 켜고 설치하면 돼요.')}</span></div></div>` : ''}
    </div>`;
  }

  async function loadPlan() {
    const plan = await run(() => call('cleanup_plan'));
    if (!plan || !S.cleanup) return;
    const picks = {};
    for (const d of plan.divergent) {
      const prev = S.cleanup.picks[d.slug];
      picks[d.slug] = prev !== undefined && (prev === '' || d.versions.some(v => v.hash === prev)) ? prev : pickFor(d, S.cleanup.bulk || 'newest');
    }
    Object.assign(S.cleanup, { plan, picks });
    render();
  }

  async function openCleanup() {
    if (!(await leaveOk())) return;
    S.page = 'cleanup'; S.slug = null; S.detail = null;
    S.cleanup = { plan: null, picks: {}, legacy: true, external: true, bulk: 'newest', result: null, busy: false };
    render();
    await loadPlan();
  }

  // ───────────────────────── 차이 비교 (어느 쪽으로 맞출지 고르기 전에) ─────────────────────────
  const CHANGE = () => ({
    modified: { label: t('바뀜'), cls: 'warn' },
    added: { label: t('설치본에만'), cls: 'attn' },
    removed: { label: t('라이브러리에만'), cls: 'crit' },
    same: { label: t('같음'), cls: 'muted' },
  });

  function diffFile(f) {
    const c = CHANGE()[f.change];
    const counts = f.text ? `<span class="num dstat"><span class="plus">+${f.added}</span> <span class="minus">−${f.removed}</span></span>` : '';
    let body = '';
    if (!f.text) body = `<div class="d-note">${t('텍스트가 아니라서 내용은 비교하지 않아요 ({a} → {b})', { a: bytes(f.aBytes), b: bytes(f.bBytes) })}</div>`;
    else if (!f.hunks.length) body = `<div class="d-note">${t('줄 내용은 같아요 (줄바꿈·인코딩만 달라요)')}</div>`;
    else {
      body = f.hunks.map(h => `<div class="d-hunk">@@ −${h.aStart} +${h.bStart} @@</div>` + h.lines.map(l => {
        const cls = l.op === '+' ? 'add' : l.op === '-' ? 'del' : '';
        return `<div class="dl ${cls}"><span class="ln">${l.a || ''}</span><span class="ln">${l.b || ''}</span><span class="sg">${l.op === ' ' ? '' : l.op === '-' ? '−' : '+'}</span><span class="tx">${esc(l.text) || ' '}</span></div>`;
      }).join('')).join('');
      if (f.truncated) body += `<div class="d-note">${t('너무 많이 달라서 앞부분만 보여줘요')}</div>`;
    }
    return `<div class="d-file"><div class="d-head"><span class="mono">${esc(f.path)}</span><span class="tag ${c.cls}">${c.label}</span><span class="gap"></span>${counts}</div><div class="d-body">${body}</div></div>`;
  }

  function diffHtml() {
    const v = S.diff;
    const tg = targetBy(v.target);
    const s = skillBy(v.slug);
    const st = s && s.installs[v.target];
    let content;
    if (!v.data) content = `<div class="empty">${t('비교하는 중…')}</div>`;
    else {
      const d = v.data.diff;
      const changed = d.files.filter(f => f.change !== 'same');
      const same = d.files.length - changed.length;
      const summary = [
        d.modified ? t('바뀐 파일 {n}개', { n: d.modified }) : '',
        d.added ? t('설치본에만 있는 파일 {n}개', { n: d.added }) : '',
        d.removed ? t('라이브러리에만 있는 파일 {n}개', { n: d.removed }) : '',
        same ? t('같은 파일 {n}개', { n: same }) : '',
      ].filter(Boolean).join(' · ');
      content = `<div class="d-legend"><span class="minus">− ${t('라이브러리 원본')}</span><span class="plus">+ ${t('설치본 ({name})', { name: esc(tg ? tName(tg) : v.data.targetName) })}</span><span class="gap"></span><span class="note">${summary}</span></div>
        <div class="d-files">${changed.length ? changed.map(diffFile).join('') : `<div class="empty"><b>${t('차이가 없어요')}</b>${t('라이브러리와 설치본이 같아요.')}</div>`}</div>`;
    }
    const canAct = v.data && st && isAttn(st);
    return `<div class="modal-back" data-act="diffBack"><div class="modal wide" role="dialog" aria-modal="true" aria-label="${t('차이 비교')}">
      <div class="d-top"><h3>${t('차이 비교')} <span class="mono">${esc(v.slug)}</span></h3>${st ? syncTag(v.slug, v.target) : ''}<span class="gap"></span>${btn('diffClose', '', { cls: 'sm icon ghost', icon: 'close', title: t('닫기') })}</div>
      ${content}
      <div class="btns">${canAct ? `<span class="note">${t('어느 쪽을 골라도 밀려나는 내용은 휴지통에 백업해요.')}</span>` : ''}<span class="gap"></span>
        ${btn('diffClose', t('닫기'), { cls: 'ghost' })}
        ${canAct ? btn('diffPull', PULL().label, { cls: newerCls(v.slug, v.target, 'installed'), icon: 'pull', title: PULL().title })
          + btn('diffOverwrite', REVERT().label, { cls: newerCls(v.slug, v.target, 'library'), icon: 'download', id: 'diff-ok', title: REVERT().title }) : ''}</div>
    </div></div>`;
  }

  async function openDiff(slug, target) {
    S.diff = { slug, target, data: null };
    renderModal();
    const data = await run(() => call('diff', { slug, target }));
    if (!S.diff || S.diff.slug !== slug) return;
    if (!data) { S.diff = null; renderModal(); return; }
    S.diff.data = data;
    renderModal();
  }
  function closeDiff() { S.diff = null; renderModal(); }

  // ───────────────────────── 대화상자 ─────────────────────────
  function noteBody(notes) {
    // HTML과 링크는 실행하지 않고 제목과 강조만 표시해요.
    const text = esc(notes?.trim() || t('이 버전의 패치노트가 없어요.'))
      .replace(/^#{1,6} +(.+)$/gm, '<strong>$1</strong>')
      .replace(/\*\*([^*\n]+)\*\*/g, '<b>$1</b>');
    return `<div class="release-text">${text}</div>`;
  }

  let notifiedVersion = '';
  async function showUpdate(manual = false) {
    const u = S.update;
    if (!u || S.modal || S.sec || S.diff || S.share || S.bulk || (!manual && notifiedVersion === u.version)) return;
    notifiedVersion = u.version;
    const choice = await ask({
      title: t('v{v} 업데이트', { v: u.version }), releaseBody: noteBody(u.notes),
      ok: t('지금 업데이트'), cancel: t('나중에'), updatePrompt: true,
    });
    if (choice === 'ok' && await leaveOk()) await run(() => call('update_install'));
  }

  async function showHistory(page = 1) {
    if (!S.modal) ask({ title: t('패치노트'), history: true, ok: t('닫기') });
    const m = S.modal;
    if (!m.history) return;
    m.releaseBody = esc(t('불러오는 중…'));
    renderModal();
    let data;
    try { data = await call('patch_notes', { page }); } catch { /* 오프라인 안내 */ }
    if (S.modal !== m) return;
    const notes = data?.entries.map((u, i) =>
      `<details ${i === 0 ? 'open' : ''}><summary>v${esc(u.version)}</summary>${noteBody(u.notes)}</details>`).join('');
    const fallback = t('패치노트를 불러오지 못했어요. 연결을 확인하고 다시 시도해 주세요.');
    m.releaseBody = (notes || esc(fallback)) + `<div class="row-inline">
      ${page > 1 ? btn('historyPage', t('최신 쪽으로'), { arg: page - 1 }) : ''}
      ${data?.more ? btn('historyPage', t('이전 버전 더 보기'), { arg: page + 1 }) : ''}
      ${!data ? btn('historyPage', t('다시 시도'), { arg: page }) : ''}</div>`;
    renderModal();
    document.getElementById('modal-ok')?.focus();
  }

  function modalHtml() {
    const m = S.modal;
    if (!m) return '';
    return `<div class="modal-back" data-act="modalBack"><div class="modal${m.releaseBody ? ' releases' : ''}" role="dialog" aria-modal="true">
      <h3>${esc(m.title)}</h3>${m.releaseBody ? `<div class="release-body">${m.releaseBody}</div>` : ''}${m.msg ? `<p>${m.msg}</p>` : ''}
      ${m.warn ? `<div class="warn">${I.alert}<span>${m.warn}</span></div>` : ''}
      ${m.input ? `<input class="inp wide ${m.input.plain ? '' : 'mono'}" id="modal-input" data-model="modal.input.value" value="${esc(m.input.value)}" ${m.input.max ? `maxlength="${m.input.max}"` : ''} placeholder="${esc(m.input.placeholder || '')}" autocomplete="off" spellcheck="false"/>` : ''}
      ${m.colors ? `<div class="colors" role="group" aria-label="${t('색')}">${m.colors.options.map(c => `<button class="color ${c === m.colors.value ? 'on' : ''} ${c ? '' : 'none'}" data-act="modalColor" data-arg="${esc(c)}" aria-pressed="${c === m.colors.value}" title="${c ? esc(c) : t('색 없음')}" aria-label="${c ? esc(c) : t('색 없음')}">${c ? `<i style="background:${esc(c)}"></i>` : '<i></i>'}</button>`).join('')}</div>` : ''}
      ${m.examples ? `<div class="chips ex">${m.examples.map(x => `<button class="chip" data-act="modalExample" data-arg="${esc(x)}">${esc(x.replace('https://github.com/', ''))}</button>`).join('')}</div>` : ''}
      ${m.seg ? seg('modalSeg', m.seg.options, m.seg.value) : ''}
      ${m.chips ? `<div class="chips">${m.chips.options.map(([v, l]) => `<button class="chip ${m.chips.value.includes(v) ? 'on' : ''}" data-act="modalChip" data-arg="${esc(v)}">${agentBadge(v)}${esc(l)}</button>`).join('')}</div>` : ''}
      ${m.check ? `<label class="chk"><input type="checkbox" id="modal-check" ${m.check.on ? 'checked' : ''}/> ${esc(m.check.label)}</label>` : ''}
      ${m.busy ? `<div class="note busy">${esc(m.busy)}</div>` : ''}
      <div class="btns">${m.history ? '' : btn('modalCancel', m.cancel || t('취소'), { cls: 'ghost' })}${m.alt ? btn('modalAlt', m.alt, { icon: m.altIcon || '' }) : ''}${btn('modalOk', m.ok || t('확인'), { cls: m.danger ? 'danger solid' : 'primary', id: 'modal-ok', disabled: !!m.busy })}</div>
    </div></div>`;
  }

  function ask(opts) {
    return new Promise(resolve => {
      S.modal = Object.assign({}, opts, { resolve });
      S.lastInput = opts.input ? opts.input.value : '';
      S.lastSeg = opts.seg ? opts.seg.value : '';
      S.lastColor = opts.colors ? opts.colors.value : '';
      S.lastChips = opts.chips ? opts.chips.value.slice() : [];
      renderModal();
      setTimeout(() => {
        const el = opts.trashConfirm || opts.updatePrompt || opts.focusCancel ? $modal.querySelector('[data-act="modalCancel"]')
          : document.getElementById(opts.input ? 'modal-input' : 'modal-ok');
        if (el) el.focus();
      }, 0);
    });
  }
  function closeModal(result) {
    const m = S.modal;
    if (!m || m.busy) return;
    S.modal = null;
    renderModal();
    m.resolve(result);
  }
  function renderModal() {
    $modal.innerHTML = S.modal ? modalHtml() : S.sec ? secHtml() : S.diff ? diffHtml() : S.share ? shareHtml() : S.bulk ? bulkHtml() : S.backup ? backupHtml() : '';
    // 기존 확인 창을 덮어쓰지 않고 닫힌 뒤에 새 버전을 알려요.
    if (!$modal.firstChild && S.update && S.update.version !== notifiedVersion) setTimeout(() => showUpdate(), 0);
  }

  // ───────────────────────── 그리기 ─────────────────────────
  function page() {
    switch (S.page) {
      case 'library': return pageLibrary();
      case 'skill': return pageSkill();
      case 'targets': return pageTargets();
      case 'look': return pageLook();
      case 'alerts': return pageAlerts();
      case 'general': return pageGeneral();
      case 'cleanup': return pageCleanup();
      case 'health': return pageHealth();
      default: return pageOverview();
    }
  }

  function render() {
    if (!S.settings || !S.snap) return;
    // 끄는 중에 다시 그리면 손에서 놓쳐요. 놓은 뒤에 그려요.
    if (carry) { carry.stale = true; return; }
    pendingDrag = null;
    if (drag) endDrag(false);
    const main = document.getElementById('main');
    const key = S.page + '/' + (S.slug || '') + '/' + S.tab;
    const scroll = main && key === S.lastKey ? main.scrollTop : 0;
    const a = document.activeElement;
    let focus = null;
    if (a && a.id && $app.contains(a)) {
      focus = { id: a.id };
      try { focus.sel = [a.selectionStart, a.selectionEnd]; focus.top = a.scrollTop; } catch (e) { /* 선택 없는 요소 */ }
    }
    $app.innerHTML = titlebar() + `<div class="body">${side()}<main class="main" id="main">${page()}</main></div>`;
    paintSelection();
    S.lastKey = key;
    const m2 = document.getElementById('main');
    if (m2) m2.scrollTop = scroll;
    if (focus) {
      const el = document.getElementById(focus.id);
      if (el) {
        el.focus({ preventScroll: true });
        try {
          if (focus.sel && focus.sel[0] != null) el.setSelectionRange(focus.sel[0], focus.sel[1]);
          if (focus.top != null) el.scrollTop = focus.top;
        } catch (e) { /* 무시 */ }
      }
    }
  }

  // ───────────────────────── 이동 ─────────────────────────
  async function leaveOk() {
    if (S.rec) recEnd(false);
    const dirtyDraft = S.draft && S.draft.dirty;
    const dirtyFile = S.file && S.file.content !== S.file.orig;
    if (!dirtyDraft && !dirtyFile) return true;
    const r = await ask({ title: t('저장하지 않은 변경이 있어요'), msg: t('저장할까요? 버리면 되돌릴 수 없어요.'), ok: t('저장'), alt: t('버리기'), cancel: t('계속 편집') });
    if (r === 'ok') {
      if (dirtyDraft && !(await saveDraft())) return false;
      if (dirtyFile && !(await saveFile())) return false;
      return true;
    }
    if (r === 'alt') { S.draft = null; S.file = null; S.issues = null; return true; }
    return false;
  }

  async function goto(pg) {
    if (!(await leaveOk())) return;
    S.page = pg;
    if (pg !== 'skill') { S.slug = null; S.detail = null; S.draft = null; S.file = null; S.issues = null; }
    render();
  }

  async function openSkill(slug, tab) {
    if (S.slug !== slug && !(await leaveOk())) return;
    if (S.slug !== slug) { S.detail = null; S.draft = null; S.file = null; S.issues = null; S.tagInput = ''; }
    S.page = 'skill'; S.slug = slug; S.tab = tab || 'install';
    render();
    detectScanner();
    await loadDetail();
  }

  async function loadDetail() {
    if (!S.slug) return;
    const d = await run(() => call('skill_get', { slug: S.slug }));
    if (d && d.slug === S.slug) {
      S.detail = d;
      if (S.draft && !S.draft.dirty) S.draft = draftFromDetail(d);
      render();
    }
  }
  const reloadDetail = debounce(() => { if (S.page === 'skill' && !(S.draft && S.draft.dirty)) loadDetail(); }, 300);

  // ───────────────────────── 편집 ─────────────────────────
  function draftRaw() {
    const r = S.draft;
    if (r.mode === 'raw') return r.raw;
    return `---\nname: ${JSON.stringify(r.name)}\ndescription: ${JSON.stringify(r.description)}\n---\n${r.body}`;
  }
  const liveCheck = debounce(async () => {
    if (!S.draft || !S.slug) return;
    const issues = await run(() => call('skill_check', { slug: S.slug, raw: draftRaw() }));
    if (!issues) return;
    S.issues = issues;
    const box = document.getElementById('live-issues');
    if (box) box.innerHTML = issuesHtml(issues);
  }, 250);

  const syncedNames = list => [...new Set(list)].map(n => t(n)).join(', ');

  async function saveDraft() {
    const r = S.draft;
    if (!r || !r.dirty) return true;
    const res = await run(() => r.mode === 'form'
      ? call('skill_save_fields', { slug: S.slug, name: r.name, description: r.description, body: r.body })
      : call('skill_save', { slug: S.slug, raw: r.raw }));
    if (!res) return false;
    take(res);
    const renamed = res.slug !== S.slug;
    S.slug = res.slug;
    S.draft = null; S.issues = null;
    let msg = renamed ? t('저장하고 이름을 {name}(으)로 바꿨어요', { name: res.slug }) : t('저장했어요');
    if (res.synced.length) msg += ' · ' + t('{names}에도 반영했어요', { names: syncedNames(res.synced) });
    toast(res.errors.length ? res.errors[0] : msg, res.errors.length > 0);
    await loadDetail();
    return true;
  }

  async function saveFile() {
    const f = S.file;
    if (!f) return true;
    const res = await run(() => call('file_write', { slug: S.slug, path: f.path, content: f.content }));
    if (!res) return false;
    take(res);
    S.file = Object.assign({}, f, { orig: f.content, isNew: false });
    toast(res.synced.length ? t('저장했어요') + ' · ' + t('{names}에도 반영했어요', { names: syncedNames(res.synced) }) : t('저장했어요'));
    await loadDetail();
    return true;
  }

  // ───────────────────────── 단축키 녹음 (HANDOFF §5.5) ─────────────────────────
  async function recStart() {
    S.rec = true;
    await run(() => call('hotkey_suspend'));
    render();
  }
  async function recEnd(save, accel) {
    if (!S.rec) return;
    S.rec = false;
    if (save && accel) await run(async () => { S.settings = await api.setSettings({ hotkey: accel }); });
    const err = await run(() => call('hotkey_resume'));
    S.hotkeyError = err || null;
    if (save && accel && !err) toast(t('단축키를 {key}(으)로 바꿨어요', { key: accelLabel(accel, S.platform) }));
    render();
  }

  // ───────────────────────── 동작 ─────────────────────────
  async function setSettings(patch) {
    const s = await run(() => api.setSettings(patch));
    if (s) {
      S.settings = s;
      TH.apply(s.theme);
      if (patch.language !== undefined) await applyLang(true);
      render();
    }
  }

  /** 덮어쓰기 전에 방향을 보여주고 물어봐요. 더 최신이거나 더 긴 쪽이 밀려나면(롤백) 경고하고, 기본 선택은 취소예요.
      `pull`이면 설치본 → 라이브러리, 아니면 라이브러리 → 설치본이에요. 비교 화면(`fromDiff`)에서는 롤백일 때만 물어요. */
  async function confirmSync(slug, target, { pull = false, fromDiff = false } = {}) {
    const d = driftOf(slug, target);
    const risky = !!d && (pull ? d.pullRollback : d.rollback);
    if (fromDiff && !risky) return true;
    const tg = targetBy(target);
    const place = key => {
      const f = d && sideFacts(d, key);
      const name = key === 'library' ? t('라이브러리') : `<span class="mono">${esc(tg.path)}/${esc(slug)}</span>`;
      return `<span class="place">${name}${f ? `(${[f.time, ...f.size].join(', ')})` : ''}</span>`;
    };
    const dir = pull ? `${place('installed')} → ${place('library')}` : `${place('library')} → ${place('installed')}`;
    const note = pull
      ? t('라이브러리의 지금 내용은 휴지통에 백업해 둬요.') + (S.settings.autoSync ? ' ' + t('다른 설치 위치에도 퍼져요.') : '')
      : t('설치 위치에서 바뀐 내용은 휴지통에 백업해 둬요.');
    const msg = `${dir}<small>${note}</small>`;
    const opts = {
      title: pull ? t('설치본 내용으로 라이브러리를 갱신할까요?') : t('라이브러리 내용으로 설치본을 되돌릴까요?'), msg,
      ok: pull ? PULL().label : REVERT().label, danger: !pull,
    };
    if (!risky) Object.assign(opts, { alt: t('차이 보기'), altIcon: 'diff' });
    else if (d.newer === (pull ? 'library' : 'installed')) {
      Object.assign(opts, {
        title: t('이전 내용으로 되돌릴까요?'), ok: t('이전 내용으로 되돌리기'), focusCancel: true, danger: true,
        warn: pull ? t('더 최신 라이브러리가 이전 내용으로 덮어써집니다.') : t('더 최신 설치본이 이전 내용으로 덮어써집니다.'),
      });
    } else Object.assign(opts, { focusCancel: true, danger: true, warn: t('줄이나 파일이 더 적은 내용으로 덮어써집니다.') });
    const ok = await ask(opts);
    if (ok === 'alt') openDiff(slug, target);
    return ok === 'ok';
  }

  async function doPull(slug, target) {
    const r = await run(() => call('pull', { slug, target }));
    if (!r) return r;
    take(r);
    toast(t('라이브러리를 설치본 내용으로 갱신했어요') + (r.synced.length ? ' · ' + t('{names}에도 반영했어요', { names: syncedNames(r.synced) }) : ''));
    render(); reloadDetail();
    await offerRest(slug, target);
    return r;
  }
  /** 갱신한 뒤 같은 스킬이 아직 다른 곳에 남아 있으면 마저 적용할지 물어봐요. 더 최신일 수 있는 곳은 빼고 알려만 줘요. */
  async function offerRest(slug, target) {
    const { differ } = otherCopies(slug, target);
    const safe = differ.filter(x => { const d = driftOf(slug, x.id); return d ? d.newer === 'library' && !d.rollback : skillBy(slug).installs[x.id] === 'libraryNewer'; });
    if (!safe.length) return;
    const kept = differ.filter(x => !safe.includes(x));
    const list = xs => xs.map(x => `<span class="place">${esc(tName(x))} · <span class="mono">${esc(x.path)}</span></span>`).join('<br/>');
    const ok = await ask({
      title: t('다른 설치 위치 {n}곳에도 적용할까요?', { n: safe.length }),
      msg: list(safe) + (kept.length ? `<small>${t('{names} — 더 최신이거나 내용이 더 많을 수 있어 그대로 둬요.', { names: esc(kept.map(tName).join(', ')) })}</small>` : ''),
      ok: t('나머지에도 적용'), cancel: t('나중에'),
    });
    if (ok !== 'ok') return;
    const g = await installGate(slug, t('이 스킬을 설치할게요'), t('그래도 설치'));
    if (!g) return;
    let done = 0;
    for (const x of safe) {
      const snap = await run(() => call('install', { slug, target: x.id, force: g.force }));
      if (!snap) break;
      S.snap = snap; done++;
    }
    render();
    if (done === safe.length) toast(t('{n}곳을 업데이트했어요', { n: done }));
  }
  async function doInstall(slug, target, msg) {
    const g = await installGate(slug, t('이 스킬을 설치할게요'), t('그래도 설치'));
    if (!g) return undefined;
    const r = await run(() => call('install', { slug, target, force: g.force }));
    if (r) { S.snap = r; render(); toast(msg || t('설치했어요')); }
    return r;
  }

  // ───────────────────────── 보안 검사 ─────────────────────────
  // 검사 엔진은 앱 안(Rust)에 있어요. 화면은 결과를 보여주고, 가져오기·설치 직전에 한 번 더 물어봐요.
  const SEC_CLS = { SAFE: 'safe', CAUTION: 'warn', BLOCK: 'crit' };
  const SEV_CLS = { critical: 'crit', high: 'crit', medium: 'warn', low: '', info: 'muted' };
  const secWord = v => (v === 'SAFE' ? t('안전') : v === 'BLOCK' ? t('차단') : t('주의'));
  const sevWord = v => ({ critical: t('치명'), high: t('높음'), medium: t('중간'), low: t('낮음'), info: t('참고') }[v] || v);
  const engineWord = v => ({
    'prompt-injection': t('프롬프트 인젝션'), obfuscation: t('난독화'), 'supply-chain': t('설치 훅·공급망'),
    exfiltration: t('정보 유출'), 'sandbox-escape': t('셸 실행·격리 우회'), 'trust-signals': t('신뢰 신호'),
  }[v] || v);

  /** SAFE / CAUTION / BLOCK 배지와 위험 점수. slug를 주면 누를 수 있어요 (근거 보기). */
  function secTag(sec, slug) {
    const act = slug ? ` data-act="secOpen" data-arg="${esc(slug)}" role="button"` : '';
    if (!sec) return `<span class="tag sec"${act} title="${esc(t('보안 검사를 기다리는 중이에요'))}">${I.shield}${t('검사 중')}</span>`;
    const tip = t('보안 검사: {v} · 위험 점수 {n}/100', { v: secWord(sec.verdict), n: sec.score }) + (slug ? ' — ' + t('눌러서 근거를 봐요') : '');
    return `<span class="tag sec ${SEC_CLS[sec.verdict] || ''}"${act} title="${esc(tip)}">${I.shield}<b>${esc(sec.verdict)}</b><span class="num">${sec.score}</span></span>`;
  }

  const installCommand = 'uv tool install --python 3.13 skillspector';
  let available = null;
  async function detectScanner() {
    let found = false;
    try { found = await call('skillspector_available'); } catch { /* 선택 기능 */ }
    if (available === found) return;
    available = found;
    if (S.page === 'skill') render();
    if (S.sec?.kind === 'report') renderModal();
  }

  function deepControl(slug) {
    if (available === null) return '';
    if (!available) return btn('copyInstall', installCommand, { cls: 'sm ghost mono', icon: 'copy', title: t('설치 명령 복사') });
    return btn('deepScan', S.sec?.scanning ? t('검사하는 중…') : t('심층 검사 (SkillSpector)'), {
      arg: slug, cls: 'sm', disabled: !!(S.sec?.scanning || S.sec?.busy),
      title: t('CLI 설정에 따라 외부 AI 서비스로 스킬 내용이 전송될 수 있어요.'),
    });
  }

  function deepBody(v) {
    if (v.scanning) return `<div class="note busy">SkillSpector · ${t('검사하는 중…')}</div>`;
    if (v.deepError) return `<div class="err">${esc(v.deepError)}</div>`;
    if (!v.deep) return '';
    const { risk_assessment: risk, issues, analysis_completeness: coverage } = v.deep;
    const severity = value => esc(sevWord(value.toLowerCase()));
    return `<section class="deep-result">
      <b>SkillSpector · ${t('위험 점수 {n}/100', { n: risk.score })} · ${severity(risk.severity)} · ${t('탐지 {n}건', { n: issues.length })}</b>
      ${coverage?.is_complete === false ? `<div class="warn">${t('일부만 검사했어요.')}</div>` : ''}
      ${issues.map(f => {
        const loc = f.location;
        const where = loc?.file ? esc(loc.file) + (loc.start_line ? ':' + esc(loc.start_line) : '') : '';
        return `<div class="sec-f"><div class="sec-fh"><b>${severity(f.severity)} · ${esc(f.category || 'SkillSpector')}</b>
          <span class="mono sec-where">${where}</span></div>
          <p>${esc(f.finding)}</p><p class="note">${esc(f.explanation)}</p></div>`;
      }).join('')}
    </section>`;
  }

  async function deepScan(slug) {
    if (!S.sec) await openSec(slug);
    const v = S.sec;
    if (v?.kind !== 'report' || v.slug !== slug || v.scanning || v.busy) return;
    v.scanning = true;
    v.deepError = '';
    renderModal();
    try { v.deep = await call('deep_scan', { slug }); }
    catch (e) { v.deepError = String(e); detectScanner(); }
    v.scanning = false;
    if (S.sec === v) renderModal();
  }

  function secLine(s) {
    const b = s.security;
    const parts = b
      ? [b.findings ? t('탐지 {n}건', { n: b.findings }) : t('탐지 없음'), t('{when} 검사', { when: ago(b.scannedAt) })]
      : [t('보안 검사를 기다리는 중이에요')];
    return `<div class="hline sec">${I.shield}<span>${t('보안 검사')}</span>${secTag(b, s.slug)}<span>${parts.join(' · ')}</span>
      ${btn('secOpen', t('근거 보기'), { cls: 'sm ghost', arg: s.slug })}${btn('secRescan', t('재스캔'), { cls: 'sm', icon: 'refresh', arg: s.slug, title: t('지금 내용으로 다시 검사해요') })}${deepControl(s.slug)}</div>`;
  }

  /** 탐지 한 건: 심각도 · 룰 ID · 제목 · 파일:줄 · 걸린 줄 · 왜 위험한지 · 조치 */
  function secFinding(f) {
    const where = f.file ? `<span class="mono sec-where">${esc(f.file)}${f.line ? ':' + f.line : ''}</span>` : '';
    return `<div class="sec-f sev-${SEV_CLS[f.severity] || 'low'}">
      <div class="sec-fh"><span class="tag ${SEV_CLS[f.severity] || ''}">${sevWord(f.severity)}</span><span class="mono sec-id">${esc(f.ruleId)}</span><b>${esc(f.title)}</b><span class="gap"></span>${where}</div>
      ${f.snippet ? `<pre class="sec-snip">${esc(f.snippet)}</pre>` : ''}
      <p>${esc(f.description)}</p>
      ${f.detail ? `<p class="note"><b>${t('근거')}</b> ${esc(f.detail)}</p>` : ''}
      ${f.remediation ? `<p class="note"><b>${t('조치')}</b> ${esc(f.remediation)}</p>` : ''}
    </div>`;
  }

  function secNotes(rep) {
    const n = rep.notes || {}, out = [];
    if (rep.contentVerified === false) out.push(t('분석할 파일이 없어서 안전하다고 판단하지 않았어요.'));
    if (n.capped) out.push(t('파일이 너무 많아 일부만 검사했어요 (5,000개 · 80MB까지).'));
    if (n.truncated) out.push(t('큰 파일 {n}개는 앞부분(2MB)만 검사했어요.', { n: n.truncated }));
    if (n.symlinks) out.push(t('심볼릭 링크 {n}개는 따라가지 않았어요.', { n: n.symlinks }));
    if (n.unreadable && n.unreadable.length) out.push(t('읽지 못한 파일 {n}개: {names}', { n: n.unreadable.length, names: n.unreadable.slice(0, 3).map(esc).join(', ') }));
    return out.map(x => `<div class="warn">${I.info}<span>${x}</span></div>`).join('');
  }

  /** 검사 결과 본문: 판정·점수, 요약, 탐지 목록, 엔진별 결과 */
  function secBody(rep) {
    const cls = SEC_CLS[rep.verdict] || '';
    const sum = `<div class="sec-sum sev-${cls}">${I.shield}
      <div class="sec-v"><b>${esc(rep.verdict)}</b><span>${secWord(rep.verdict)}</span></div>
      <div class="meter" role="img" aria-label="${esc(t('위험 점수 {n}/100', { n: rep.score }))}"><i style="width:${Math.max(2, Math.min(100, rep.score))}%"></i></div>
      <div class="sec-score"><b class="num">${rep.score}</b><span>/ 100</span></div></div>`;
    const lead = rep.guidance && rep.guidance.summary
      ? `<p class="sec-lead">${esc(rep.guidance.summary)}</p>`
      : rep.findings.length ? '' : `<div class="ok-line">${I.check}<span>${t('위험한 패턴을 찾지 못했어요.')}</span></div>`;
    const list = rep.findings.length ? `<div class="sec-list">${rep.findings.map(secFinding).join('')}</div>` : '';
    const engines = (rep.engines || []).map(e => {
      const skipped = e.status !== 'ran';
      const tip = skipped ? t('GitHub 저장소 정보가 없어서 건너뛰었어요 (내 컴퓨터의 파일이거나 정보를 받지 못했어요)') : t('탐지 {n}건', { n: e.findings });
      return `<span class="tag ${skipped ? 'stale' : e.findings ? 'attn' : ''}" title="${esc(tip)}">${engineWord(e.engine)}<span class="num">${skipped ? t('건너뜀') : e.findings}</span></span>`;
    }).join('');
    const meta = [t('파일 {n}개 검사', { n: rep.filesScanned }), t('엔진 6개 · 룰 65개'), `mcp-firewall v${esc(rep.engineVersion || '')}`];
    if (rep.scannedAt) meta.push(t('{when} 검사', { when: ago(rep.scannedAt) }));
    return `${sum}${lead}${secNotes(rep)}${list}
      <div class="sec-foot"><div class="chips">${engines}</div><div class="note">${meta.join(' · ')}</div></div>`;
  }

  function secHtml() {
    const v = S.sec;
    const wrap = (label, inner) => `<div class="modal-back" data-act="secBack"><div class="modal sec-modal" role="dialog" aria-modal="true" aria-label="${esc(label)}">${inner}</div></div>`;
    const busy = msg => `<div class="sec-body"><div class="note busy">${esc(msg)}</div></div>`;
    if (v.kind === 'report') {
      const body = v.busy ? busy(t('검사하는 중…'))
        : `<div class="sec-body">${deepBody(v)}<b>mcp-firewall</b>
          ${v.error ? `<div class="err">${I.alert}<span>${esc(v.error)}</span></div>` : secBody(v.report)}</div>`;
      const src = v.report && v.report.source ? `<div class="note">${t('가져온 곳: {src}', { src: `<span class="mono">${esc(v.report.source)}</span>` })}</div>` : '';
      return wrap(t('보안 검사'), `
        <div class="d-top"><h3>${t('보안 검사')}<span class="mono">${esc(v.slug)}</span></h3></div>
        ${src}
        <div class="row-inline">${deepControl(v.slug)}</div>
        ${body}
        <div class="btns">${btn('secRescan', t('재스캔'), { icon: 'refresh', arg: v.slug, disabled: !!(v.busy || v.scanning), title: t('지금 내용으로 다시 검사해요') })}<span class="gap"></span>${btn('secClose', t('닫기'), { cls: 'primary', id: 'sec-ok' })}</div>`);
    }
    if (v.kind === 'install') {
      return wrap(t('차단된 스킬이에요'), `
        <div class="d-top"><h3>${t('차단된 스킬이에요')}<span class="mono">${esc(v.slug)}</span></h3></div>
        <div class="err">${I.alert}<span>${t('마지막 보안 검사에서 차단(BLOCK) 판정을 받았어요. 설치하면 에이전트가 이 스킬의 지시와 스크립트를 그대로 따를 수 있어요.')}</span></div>
        <div class="sec-body">${secBody(v.report)}</div>
        <label class="chk"><input type="checkbox" data-sec-ack="1"${v.ack ? ' checked' : ''}/> ${t('위험을 확인했고, 그래도 {what}', { what: esc(v.what) })}</label>
        <div class="btns">${btn('secForce', v.ok, { cls: 'danger solid', id: 'sec-force', disabled: !v.ack })}<span class="gap"></span>${btn('secClose', t('취소'), { cls: 'primary', id: 'sec-ok' })}</div>`);
    }
    // 가져오기 전 확인 — 한 건씩 물어봐요.
    const p = v.queue[0];
    const rep = p.report;
    const block = rep.verdict === 'BLOCK';
    const n = v.total - v.queue.length + 1;
    const head = `<div class="d-top"><h3>${block ? t('차단된 스킬이에요') : t('가져오기 전에 확인해 주세요')}<span class="mono">${esc(p.name)}</span></h3><span class="gap"></span>${v.total > 1 ? `<span class="note num">${n} / ${v.total}</span>` : ''}</div>`;
    const lead = block
      ? `<div class="err">${I.alert}<span>${t('보안 검사에서 차단(BLOCK) 판정을 받아서 라이브러리에 넣지 않았어요. 아래 근거를 확인해 주세요.')}</span></div>`
      : `<div class="warn">${I.info}<span>${t('보안 검사에서 주의(CAUTION) 판정을 받았어요. 아래 내용을 확인하고 가져올지 정해 주세요.')}</span></div>`;
    const src = `<div class="note">${t('가져온 곳: {src}', { src: `<span class="mono">${esc(p.source)}</span>` })}</div>`;
    const btns = v.busy
      ? `<div class="note busy">${t('가져오는 중…')}</div>`
      : block
        ? `${btn('secImport', t('그래도 가져오기'), { cls: 'danger solid', id: 'sec-force', disabled: !v.ack })}<span class="gap"></span>${btn('secSkip', t('가져오지 않기'), { cls: 'primary', id: 'sec-ok' })}`
        : `<span class="gap"></span>${btn('secSkip', t('가져오지 않기'), { cls: 'ghost' })}${btn('secImport', t('확인하고 가져오기'), { cls: 'primary', id: 'sec-ok' })}`;
    return wrap(t('보안 검사'), `
      ${head}${src}${lead}
      <div class="sec-body">${secBody(rep)}</div>
      ${block && !v.busy ? `<label class="chk"><input type="checkbox" data-sec-ack="1"${v.ack ? ' checked' : ''}/> ${t('위험을 확인했고, 그래도 이 스킬을 라이브러리에 넣을게요')}</label>` : ''}
      <div class="btns">${btns}</div>`);
  }

  function showSec(v) {
    S.sec = v;
    renderModal();
    setTimeout(() => { const el = document.getElementById('sec-ok'); el && el.focus(); }, 0);
  }

  /** 스킬의 마지막 검사 결과와 근거를 보여줘요. rescan이면 지금 내용으로 다시 검사해요. */
  async function openSec(slug, rescan) {
    if (available !== true) detectScanner();
    const prev = S.sec && S.sec.kind === 'report' && S.sec.slug === slug ? S.sec.report : null;
    const v = { kind: 'report', slug, busy: true, report: prev, error: '' };
    showSec(v);
    try {
      v.report = rescan ? await call('scan_skill_security', { targetOrPath: slug }) : await call('security_report', { slug });
    } catch (e) { v.error = typeof e === 'string' ? e : (e && e.message) || String(e); }
    v.busy = false;
    if (S.sec !== v) return;
    renderModal();
    if (rescan && !v.error) toast(t('다시 검사했어요 — {v} · {n}점', { v: v.report.verdict, n: v.report.score }));
  }

  /** 대화상자를 닫아요. 가져오기 확인 중이었다면 남은 건 가져오지 않고 버려요. */
  function closeSec() {
    const v = S.sec;
    if (!v || v.busy) return;
    S.sec = null;
    renderModal();
    if (v.kind === 'install') v.resolve(false);
    else if (v.kind === 'import') {
      const ids = v.queue.map(p => p.id);
      if (ids.length) run(() => call('import_discard', { ids }));
      finishImport(v);
    }
  }

  /** 가져오기 결과에 확인할 건이 있으면 대화상자를 띄워요. 이미 떠 있으면 뒤에 줄을 세워요. */
  function reviewImports(pending, slugs, errors) {
    const v = S.sec && S.sec.kind === 'import' ? S.sec : null;
    if (v) {
      v.queue.push(...pending); v.total += pending.length;
      v.slugs.push(...slugs); v.errors.push(...errors);
      renderModal();
      return;
    }
    if (S.sec && S.sec.kind === 'install') S.sec.resolve(false);
    showSec({ kind: 'import', queue: pending.slice(), total: pending.length, slugs: slugs.slice(), errors: errors.slice(), skipped: 0, ack: false, busy: false });
  }

  function finishImport(v) {
    const skipped = v.skipped + v.queue.length;
    if (!v.slugs.length) {
      toast(v.errors.length ? v.errors[0] : t('가져오지 않았어요'), v.errors.length > 0);
      render();
      return;
    }
    const done = t('{n}개를 가져왔어요', { n: v.slugs.length });
    const rest = v.errors.length ? v.errors[0] : skipped ? t('{n}개는 가져오지 않았어요', { n: skipped }) : '';
    toast(rest ? `${done} · ${rest}` : done, v.errors.length > 0);
    if (v.slugs.length === 1) openSkill(v.slugs[0]); else render();
  }

  /** 지금 보고 있는 보류 건을 처리해요 (가져오기 또는 버리기). */
  async function decideImport(accept) {
    const v = S.sec;
    if (!v || v.kind !== 'import' || v.busy || !v.queue.length) return;
    const p = v.queue[0];
    const block = p.report.verdict === 'BLOCK';
    if (accept && block && !v.ack) return;
    v.busy = true;
    renderModal();
    if (accept) {
      try {
        const r = await call('import_confirm', { id: p.id, acknowledged: block });
        take(r);
        v.slugs.push(...r.slugs); v.errors.push(...r.errors);
      } catch (e) { v.errors.push(typeof e === 'string' ? e : (e && e.message) || String(e)); }
    } else {
      await run(() => call('import_discard', { ids: [p.id] }));
      v.skipped++;
    }
    v.queue.shift();
    v.busy = false; v.ack = false;
    if (S.sec !== v) return;
    if (v.queue.length) { showSec(v); return; }
    S.sec = null;
    renderModal();
    finishImport(v);
  }

  /** 설치 게이트. 마지막 검사가 BLOCK이면 근거를 보여주고 체크박스로 한 번 더 확인받아요.
      돌려주는 값: 진행하면 { force }, 그만두면 null. */
  async function installGate(slug, what, ok) {
    const b = (skillBy(slug) || {}).security;
    if (b && b.verdict !== 'BLOCK') return { force: false };
    // 아직 검사 전이거나 BLOCK이면 지금 내용의 결과를 받아 와요.
    const rep = await run(() => call('security_report', { slug }));
    if (!rep) return null;
    if (rep.verdict !== 'BLOCK') return { force: false };
    const go = await new Promise(resolve => showSec({ kind: 'install', slug, report: rep, what, ok, ack: false, resolve }));
    return go ? { force: true } : null;
  }

  // ───────────────────────── 공유 (7자리 코드로 주고받기) ─────────────────────────
  const SHARE_CODE_RE = /^[A-Za-z0-9]{7}$/;
  /** 붙여 넣은 글자가 공유 코드(7자리)나 공유 링크인지 — 아니면 GitHub 주소로 봐요. */
  const isShareRef = v => SHARE_CODE_RE.test(v.trim()) || /skills-library-share/i.test(v);

  /** 스킬을 골라 공유 코드(기본)나 JSON 백업 파일(`json`)로 만드는 창. */
  function openShare(slugs, json = false) {
    const all = S.snap.skills.map(s => s.slug);
    if (!all.length) { toast(t('공유할 스킬이 없어요 — 먼저 라이브러리에 스킬을 넣어 주세요'), true); return; }
    const wanted = new Set(slugs || []);
    const some = all.filter(s => wanted.has(s));
    const picked = some.length ? some : all.slice();
    // 고른 채로 연 스킬을 목록 맨 위에 모아요. 창 안에서 체크를 바꿔도 순서는 그대로예요.
    S.share = { json, picked, first: new Set(picked), busy: false, result: null };
    renderModal();
  }

  function closeShare() {
    if (S.share && S.share.busy) return;
    S.share = null;
    renderModal();
  }

  async function shareNow() {
    const v = S.share;
    if (!v || v.busy) return;
    if (!v.picked.length) { toast(v.json ? t('내보낼 스킬을 골라 주세요') : t('공유할 스킬을 골라 주세요'), true); return; }
    v.busy = true;
    renderModal();
    const r = await run(() => call(v.json ? 'backup_export' : 'share_upload', { slugs: v.picked.slice() }));
    if (!r) { v.busy = false; renderModal(); return; }
    S.share = { ...v, busy: false, result: r };
    renderModal();
  }

  function shareHtml() {
    const v = S.share;
    const r = v.result;
    const open = label => `<div class="modal-back" data-act="shareBack"><div class="modal" role="dialog" aria-modal="true" aria-label="${esc(label)}">`;
    if (r && v.json) {
      const files = list => list.map(x => `<span class="mono">${esc(x)}</span>`).join(', ');
      return `${open(t('JSON 내보내기'))}
        <h3>${t('JSON 백업을 저장했어요')}</h3>
        <div class="ok-line">${I.check}<span>${t('스킬 {n}개 · {size}', { n: r.count, size: bytes(r.bytes) })}</span></div>
        <div class="path" title="${esc(r.path)}">${esc(r.path)}</div>
        <div class="issues export-notes">
          ${r.redacted.length ? `<div class="warn">${I.info}<span>${t('비밀값이나 이 컴퓨터의 경로를 가렸어요 — 되돌린 뒤 다시 채워 주세요: {files}', { files: files(r.redacted) })}</span></div>` : ''}
          ${r.omitted.length ? `<div class="warn">${I.info}<span>${t('비밀값이 들었거나 옮길 수 없는 파일이라 뺐어요: {files}', { files: files(r.omitted) })}</span></div>` : ''}
          ${r.errors.map(e => `<div class="err">${I.alert}<span>${esc(e)}</span></div>`).join('')}
        </div>
        <div class="btns">${btn('shareClose', t('닫기'), { cls: 'primary' })}</div>
      </div></div>`;
    }
    if (r) {
      return `${open(t('공유 코드'))}
        <h3>${t('공유 코드를 만들었어요')}</h3>
        <p>${t('다른 컴퓨터에서 Skills Library를 열고 가져오기에서 아래 코드나 링크를 붙여 넣으면 스킬이 들어와요.')}</p>
        <div class="share">
          <div class="share-code mono">${esc(r.code)}</div>
          <div class="share-btns">${btn('copyCode', t('코드 복사'), { cls: 'sm', icon: 'copy' })}${btn('copyLink', t('링크 복사'), { cls: 'sm', icon: 'link' })}</div>
          <div class="path share-url" title="${esc(r.url)}">${esc(r.url)}</div>
          <div class="note">${t('스킬 {n}개 · {size}', { n: r.count, size: bytes(r.bytes) })} · ${t('{days}일 뒤에 자동으로 만료돼요', { days: r.expiresInDays })}</div>
        </div>
        <div class="btns"><span class="gap"></span>${btn('shareClose', t('닫기'), { cls: 'ghost' })}${btn('shareAgain', t('다시 만들기'), { cls: 'primary', icon: 'share' })}</div>
      </div></div>`;
    }
    const all = S.snap.skills.map(s => s.slug);
    const rows = [...all.filter(s => v.first.has(s)), ...all.filter(s => !v.first.has(s))].map(s => `<label class="chk" data-act="sharePick" data-arg="${esc(s)}"><input type="checkbox"${v.picked.includes(s) ? ' checked' : ''}/><span class="mono">${esc(s)}</span></label>`).join('');
    const go = v.json ? [t('JSON 내보내기'), 'upload'] : [t('공유 코드 만들기'), 'share'];
    return `${open(v.json ? t('JSON 내보내기') : t('공유'))}
      <h3>${v.json ? t('JSON 내보내기') : t('공유 링크 만들기')}</h3>
      <p>${v.json ? t('고른 스킬을 JSON 백업 파일 하나로 이 컴퓨터에 저장해요. 알려진 모양의 토큰·비밀 키와 홈 폴더 경로는 가리지만, 다른 사람에게 주기 전에는 한 번 확인해 주세요.') : t('고른 스킬을 ZIP 하나로 묶어 7자리 코드를 만들어요. 코드나 링크를 받은 사람은 가져오기에서 붙여 넣으면 라이브러리에 들어와요.')}</p>
      <div class="chips"><button class="chip" data-act="shareAll">${t('전체')}</button><button class="chip" data-act="shareNone">${t('없음')}</button></div>
      <div class="share-list">${rows}</div>
      ${v.busy ? `<div class="note busy">${v.json ? t('백업을 저장하는 중…') : t('공유 코드를 만드는 중…')}</div>` : ''}
      <div class="btns"><span class="note">${t('{n}개 고름', { n: v.picked.length })}</span><span class="gap"></span>${btn('shareClose', t('취소'), { cls: 'ghost' })}${btn('shareNow', go[0], { cls: 'primary', icon: go[1], disabled: v.busy || !v.picked.length })}</div>
    </div></div>`;
  }

  function toggleSharePick(slug) {
    const v = S.share;
    if (!v) return;
    const i = v.picked.indexOf(slug);
    if (i < 0) v.picked.push(slug);
    else v.picked.splice(i, 1);
    renderModal();
  }

  /** 클립보드에 넣어요. 클립보드 API가 막혀 있으면 예전 방식으로 한 번 더 해 봐요. */
  async function copyText(text) {
    try { await navigator.clipboard.writeText(text); return true; } catch (e) { /* 아래 방식 */ }
    try {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.setAttribute('readonly', '');
      ta.style.position = 'fixed';
      ta.style.top = '-1000px';
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand('copy');
      document.body.removeChild(ta);
      return ok;
    } catch (e) { return false; }
  }

  async function copyShare(what) {
    const r = S.share && S.share.result;
    if (!r) return;
    const ok = await copyText(what === 'link' ? r.url : r.code);
    toast(ok ? t('복사했어요') : t('복사하지 못했어요 — 화면의 글자를 직접 선택해 복사해 주세요'), !ok);
  }

  // ───────────────────────── 라이브러리 전체 설치 ─────────────────────────
  /** 결과 한 줄: 설치·업데이트 / 이미 최신 / 그대로 둔 것 */
  function bulkCounts(r) {
    const parts = [];
    if (r.installed.length) parts.push(t('{n}개 설치·업데이트', { n: r.installed.length }));
    if (r.upToDate) parts.push(t('{n}개는 이미 최신', { n: r.upToDate }));
    if (r.skipped.length) parts.push(t('{n}개는 그대로 둠', { n: r.skipped.length }));
    if (r.blocked && r.blocked.length) parts.push(t('{n}개는 보안 검사에서 차단', { n: r.blocked.length }));
    return parts.length ? parts.join(' · ') : t('바뀐 게 없어요.');
  }

  function openBulk(tid) {
    if (!S.snap.skills.length) { toast(t('설치할 스킬이 없어요 — 먼저 라이브러리에 스킬을 넣어 주세요'), true); return; }
    const ts = enabledTargets();
    if (!ts.length) { toast(t('켜진 설치 위치가 없어요. 설치 위치에서 켜 주세요.'), true); return; }
    // 설치할 게 남은 곳을 먼저 골라 둬요 (없으면 첫 번째).
    const first = ts.find(x => bulkStats(x.id).pending) || ts[0];
    S.bulk = { target: tid && ts.some(x => x.id === tid) ? tid : first.id, busy: false, result: null };
    renderModal();
  }

  function closeBulk() {
    if (S.bulk && S.bulk.busy) return;
    S.bulk = null;
    renderModal();
  }

  async function bulkNow() {
    const v = S.bulk;
    if (!v || v.busy || !v.target) return;
    const tid = v.target;
    v.busy = true;
    renderModal();
    const r = await run(() => call('install_library', { target: tid }));
    if (!S.bulk) return;
    if (!r) { S.bulk.busy = false; renderModal(); return; }
    take(r);
    S.bulk = { target: tid, busy: false, result: r };
    renderModal();
    render();
    toast(r.errors.length ? r.errors[0] : bulkCounts(r), r.errors.length > 0);
  }

  /** 설치 위치 카드의 ‘n개 설치’ — 그 자리에서 바로 설치하고 결과만 알려줘요. */
  async function bulkRun(tid) {
    const tg = targetBy(tid);
    const r = await run(() => call('install_library', { target: tid }));
    if (!r) return;
    take(r);
    render();
    const name = tg ? tName(tg) : r.targetName;
    toast(r.errors.length ? r.errors[0] : `${name} · ${bulkCounts(r)}`, r.errors.length > 0);
  }

  function bulkHtml() {
    const v = S.bulk;
    const r = v.result;
    const wrap = inner => `<div class="modal-back" data-act="bulkBack"><div class="modal" role="dialog" aria-modal="true" aria-label="${esc(t('라이브러리 전체 설치'))}">${inner}</div></div>`;
    if (r) {
      const skipped = r.skipped.length
        ? `<div class="warn">${I.info}<span>${t('{names} — 설치 위치에서 따로 바뀐 스킬이라 그대로 뒀어요. 개요의 할 일에서 어느 쪽으로 맞출지 고르세요.', { names: r.skipped.map(x => `<span class="mono">${esc(x)}</span>`).join(', ') })}</span></div>`
        : '';
      const errors = r.errors.map(e => `<div class="err">${I.alert}<span>${esc(e)}</span></div>`).join('');
      const blocked = r.blocked && r.blocked.length
        ? `<div class="err">${I.shield}<span>${t('{names} — 보안 검사에서 차단(BLOCK) 판정을 받아서 설치하지 않았어요. 스킬 화면에서 근거를 확인해 주세요.', { names: r.blocked.map(x => `<span class="mono">${esc(x)}</span>`).join(', ') })}</span></div>`
        : '';
      return wrap(`
        <h3>${t('설치했어요')}</h3>
        <p>${t('{name}에 라이브러리 스킬을 맞췄어요.', { name: esc(r.targetName) })}</p>
        <div class="ok-line">${I.check}<span>${bulkCounts(r)}</span></div>
        ${skipped || errors || blocked ? `<div class="issues">${blocked}${skipped}${errors}</div>` : ''}
        <div class="btns">${r.skipped.length ? btn('bulkTodo', t('할 일 보기'), { cls: 'ghost' }) : ''}<span class="gap"></span>${btn('bulkClose', t('닫기'), { cls: 'primary' })}</div>`);
    }
    const ts = enabledTargets();
    const off = S.snap.targets.filter(x => !x.enabled).length;
    const rows = ts.map(tg => {
      const b = bulkStats(tg.id);
      return `<label class="chk" data-act="bulkPick" data-arg="${esc(tg.id)}">
        <input type="radio" name="bulk-target"${v.target === tg.id ? ' checked' : ''}/>
        ${agentBadge(tg.agent)}<span>${esc(tName(tg))}</span><span class="gap"></span>
        <span class="note">${b.pending ? t('{n}개 남음', { n: b.pending }) : t('모두 최신이에요')}</span></label>`;
    }).join('');
    const sel = ts.find(x => x.id === v.target) || ts[0];
    const b = bulkStats(sel.id);
    return wrap(`
      <h3>${t('라이브러리 전체 설치')}</h3>
      <p>${t('고른 설치 위치에 라이브러리의 스킬을 한 번에 설치해요. 이미 최신인 스킬은 건너뛰고, 설치 위치에서 따로 고친 스킬은 그대로 둬요.')}</p>
      <div class="share-list picks">${rows}</div>
      ${off ? `<div class="note">${t('꺼진 설치 위치 {n}곳은 목록에 없어요 — 쓰려면 설치 위치에서 먼저 켜 주세요.', { n: off })}</div>` : ''}
      ${v.busy ? `<div class="note busy">${t('설치하는 중…')}</div>` : `<div class="note"><span class="mono">${esc(sel.path)}</span>${b.pending ? ' — ' + t('{n}개를 설치해요', { n: b.pending }) : ''}</div>`}
      <div class="btns"><span class="gap"></span>${btn('bulkClose', t('취소'), { cls: 'ghost' })}${btn('bulkNow', b.pending ? t('{n}개 설치', { n: b.pending }) : t('모두 최신이에요'), { cls: 'primary', icon: 'download', disabled: v.busy || !b.pending, id: 'bulk-ok' })}</div>`);
  }

  // ───────────────────────── JSON 백업 되돌리기 ─────────────────────────
  /** 백업을 골라 미리보기를 열어요. 형식·체크섬 검증과 보안 검사는 이미 끝난 상태로 와요. */
  async function importJson() {
    const plan = await run(() => call('backup_pick'));
    if (!plan) return;
    if (!plan.items.length) { toast(plan.errors[0] || t('백업에 스킬이 없어요'), true); return; }
    closeBackup();
    // 겹치는 스킬은 고르기 전까지 건드리지 않아요.
    S.backup = { plan, picks: Object.fromEntries(plan.items.map(i => [i.id, i.existing ? 'skip' : 'copy'])), busy: false };
    renderModal();
  }

  function closeBackup() {
    const v = S.backup;
    if (!v || v.busy) return;
    S.backup = null;
    renderModal();
    run(() => call('import_discard', { ids: v.plan.items.map(i => i.id) }));
  }

  async function backupNow() {
    const v = S.backup;
    if (!v || v.busy) return;
    v.busy = true;
    renderModal();
    const r = await run(() => call('backup_apply', { choices: Object.entries(v.picks) }));
    v.busy = false;
    if (!r) { renderModal(); return; }
    S.backup = null;
    renderModal();
    take(r);
    afterImport(r.slugs, [...v.plan.errors, ...r.errors], r.pending);
  }

  /** 목록의 스크롤 위치를 지키면서 다시 그려요. */
  function renderBackup() {
    const top = $modal.querySelector('.bk-list')?.scrollTop || 0;
    renderModal();
    const list = $modal.querySelector('.bk-list');
    if (list) list.scrollTop = top;
  }

  function backupHtml() {
    const { plan, picks, busy } = S.backup;
    const hits = plan.items.filter(i => i.existing);
    const n = Object.values(picks).filter(c => c !== 'skip').length;
    const risky = plan.items.filter(i => i.security.verdict !== 'SAFE').length;
    const modes = id => [['skip', t('건너뛰기')], ['overwrite', t('덮어쓰기')], ['copy', t('사본으로 추가')]].map(([v, l]) => [`${id}|${v}`, l]);
    const shared = new Set(hits.map(i => picks[i.id]));
    const rows = plan.items.map(i => `<div class="bk-row">
        <div class="bk-t"><span class="mono">${esc(i.slug)}</span>${i.existing ? `<span class="tag ${i.same ? 'ok' : 'warn'}">${i.same ? t('내용이 같음') : t('겹침')}</span>` : `<span class="tag attn">${t('새 스킬')}</span>`}${secTag(i.security)}</div>
        ${i.existing ? seg('backupOne', modes(i.id), `${i.id}|${picks[i.id]}`) : ''}
        <small>${esc(i.description)}</small>
        ${i.existing && i.existing !== i.slug ? `<small>${t('라이브러리의 {name}과 이름이 같아요', { name: `<span class="mono">${esc(i.existing)}</span>` })}</small>` : ''}
        ${i.changed ? `<small class="warn-t">${t('내보낼 때 값을 가리거나 뺀 파일이 {n}개 있어요', { n: i.changed })}</small>` : ''}
      </div>`).join('');
    return `<div class="modal-back" data-act="backupBack"><div class="modal sec-modal" role="dialog" aria-modal="true" aria-label="${t('JSON 백업 가져오기')}">
      <h3>${t('JSON 백업 가져오기')}</h3>
      <div class="note"><span class="mono">${esc(plan.name)}</span> · ${esc(new Date(plan.exportedAt).toLocaleString(S.lang))}</div>
      <p>${t('새 스킬 {a}개 · 겹치는 스킬 {b}개 (내용이 같은 것 {c}개)', { a: plan.items.length - hits.length, b: hits.length, c: hits.filter(i => i.same).length })}</p>
      ${risky ? `<div class="warn">${I.shield}<span>${t('{n}개는 보안 검사에서 SAFE가 아니에요. 가져오기를 누르면 근거를 보여주고 하나씩 물어봐요.', { n: risky })}</span></div>` : ''}
      ${plan.errors.map(e => `<div class="err">${I.alert}<span>${esc(e)}</span></div>`).join('')}
      ${hits.length > 1 ? `<div class="row-inline"><span class="note">${t('겹치는 스킬 모두')}</span>${seg('backupAll', modes('all'), shared.size === 1 ? `all|${[...shared][0]}` : '')}</div>` : ''}
      <div class="sec-body bk-list">${rows}</div>
      ${hits.length ? `<div class="note">${t('덮어쓰면 지금 내용은 휴지통 폴더에 백업해 둬요.')}</div>` : ''}
      ${busy ? `<div class="note busy">${t('가져오는 중…')}</div>` : ''}
      <div class="btns"><span class="gap"></span>${btn('backupClose', t('취소'), { cls: 'ghost', disabled: busy })}${btn('backupNow', t('{n}개 가져오기', { n }), { cls: 'primary', icon: 'download', disabled: busy || !n })}</div>
    </div></div>`;
  }

  async function importAny(preset) {
    const examples = ['https://github.com/anthropics/skills', 'https://github.com/anthropics/skills/tree/main/skills/pdf'];
    const opts = {
      title: t('가져오기'),
      msg: t('공유 코드(7자리)나 주소를 붙여 넣으세요. 공유 코드는 그 묶음의 스킬을 그대로 받고, 주소는 GitHub 저장소·스킬 폴더에서 SKILL.md가 있는 폴더를 찾아 넣어요. (공개 저장소만)'),
      input: { value: preset || '', placeholder: 'AB3K9MZ · https://github.com/owner/repo/tree/main/skills/my-skill' },
      examples, ok: t('가져오기'),
    };
    const r = await ask(opts);
    if (r !== 'ok') return;
    const v = (S.lastInput || '').trim();
    if (!v) return;
    const sharing = isShareRef(v);
    // 받는 동안 대화상자를 그대로 두고 진행 중이라고 보여줘요.
    S.modal = Object.assign({}, opts, { input: { value: v, placeholder: opts.input.placeholder }, busy: sharing ? t('공유 코드로 받는 중…') : t('GitHub에서 받는 중…'), resolve: () => {} });
    renderModal();
    let res;
    try {
      res = sharing ? await call('import_share', { input: v }) : await call('import_github', { url: v });
    } catch (e) { res = { failed: typeof e === 'string' ? e : (e && e.message) || String(e) }; }
    S.modal = null; renderModal();
    if (res.failed) { toast(res.failed, true); setTimeout(() => importAny(v), 0); return; }
    take(res);
    afterImport(res.slugs, res.errors, res.pending);
  }

  async function importGithub(preset) {
    return importAny(preset);
  }

  const A = {
    goto: el => goto(el.dataset.arg),
    open: el => el.dataset.arg && openSkill(el.dataset.arg),
    openEdit: el => openSkill(el.dataset.arg, 'edit'),
    refresh: async () => { const s = await run(() => call('refresh')); if (s) { S.snap = s; render(); toast(t('다시 검사했어요')); } },
    winMin: () => run(() => call('win_minimize')),
    winMax: () => run(() => call('win_toggle_maximize')),
    winClose: async () => { if (await leaveOk()) run(() => call('win_close')); },
    openRepo: () => openUrl(REPO_URL),
    openSponsor: () => openUrl(SPONSOR_URL),

    install: el => doInstall(el.dataset.arg, el.dataset.arg2),
    installAll: async el => {
      const slug = el.dataset.arg;
      const g = await installGate(slug, t('이 스킬을 설치할게요'), t('그래도 설치'));
      if (!g) return;
      const r = await run(() => call('install_all', { slug, force: g.force }));
      if (!r) return;
      take(r); render();
      if (r.errors.length) toast(r.errors[0], true);
      else toast(r.done.length ? t('{names}에 설치했어요', { names: syncedNames(r.done) }) : t('모두 최신이에요'));
    },
    overwrite: async el => {
      const slug = el.dataset.arg, target = el.dataset.arg2;
      if (await confirmSync(slug, target)) await doInstall(slug, target, t('설치본을 라이브러리 내용으로 되돌렸어요'));
    },
    uninstall: async el => {
      const r = await run(() => call('uninstall', { slug: el.dataset.arg, target: el.dataset.arg2 }));
      if (r) { S.snap = r; render(); toast(t('제거했어요 — 휴지통으로 옮겼어요')); }
    },
    pull: async el => {
      const slug = el.dataset.arg, target = el.dataset.arg2;
      if (await confirmSync(slug, target, { pull: true })) await doPull(slug, target);
    },
    diffOpen: el => openDiff(el.dataset.arg, el.dataset.arg2),
    diffClose: () => closeDiff(),
    diffBack: (el, e) => { if (e.target === el) closeDiff(); },
    // 취소하면 비교 화면으로 돌아가요.
    diffPull: async () => { const v = S.diff; if (await confirmSync(v.slug, v.target, { pull: true, fromDiff: true })) { closeDiff(); await doPull(v.slug, v.target); } },
    diffOverwrite: async () => { const v = S.diff; if (await confirmSync(v.slug, v.target, { fromDiff: true })) { closeDiff(); await doInstall(v.slug, v.target, t('설치본을 라이브러리 내용으로 되돌렸어요')); } },
    importTarget: async el => {
      const r = await run(() => call('import_target', { target: el.dataset.arg, dir: el.dataset.arg2 }));
      if (r) { take(r); render(); toast(t('{name}을(를) 라이브러리로 가져왔어요', { name: r.slug })); }
    },
    importAll: async () => {
      const r = await run(() => call('import_all_external'));
      if (r) { take(r); render(); toast(r.errors.length ? r.errors[0] : t('{n}개를 가져왔어요', { n: r.slugs.length }), r.errors.length > 0); }
    },
    syncAll: async () => {
      const r = await run(() => call('sync_all'));
      if (r) { take(r); render(); toast(r.errors.length ? r.errors[0] : t('{n}곳을 업데이트했어요', { n: r.done }), r.errors.length > 0); }
    },
    importFolder: () => importPick('folder'),
    importFile: () => importPick('file'),
    importLink: () => importAny(),
    importJson: () => importJson(),
    backupNow: () => backupNow(),
    backupClose: () => closeBackup(),
    // 고른 걸 실수로 잃지 않게 바깥을 눌러도 닫지 않아요.
    backupBack: () => {},
    importGithub: () => importAny(),
    // 카드에서 고른 스킬이 있으면 그것만 골라 둬요. 휴지통의 선택은 스킬 이름이 아니라 휴지통 id라서 쓰지 않아요.
    shareOpen: () => openShare(inTrash() ? [] : [...selected]),
    exportOpen: () => openShare(inTrash() ? [] : [...selected], true),
    shareSkill: el => openShare([el.dataset.arg]),
    shareAll: () => { const v = S.share; if (v) { v.picked = S.snap.skills.map(s => s.slug); renderModal(); } },
    shareNone: () => { const v = S.share; if (v) { v.picked = []; renderModal(); } },
    shareNow: () => shareNow(),
    sharePick: el => toggleSharePick(el.dataset.arg),
    shareClose: () => closeShare(),
    shareBack: (el, e) => { if (e.target === el) closeShare(); },
    shareAgain: () => { const v = S.share; if (v) { S.share = { ...v, busy: false, result: null }; renderModal(); } },
    copyCode: () => copyShare('code'),
    copyLink: () => copyShare('link'),
    bulkOpen: el => openBulk(el.dataset.arg),
    bulkPick: el => { if (S.bulk && !S.bulk.busy) { S.bulk.target = el.dataset.arg; renderModal(); } },
    bulkNow: () => bulkNow(),
    bulkClose: () => closeBulk(),
    bulkBack: (el, e) => { if (e.target === el) closeBulk(); },
    bulkRun: el => bulkRun(el.dataset.arg),
    bulkTodo: () => { S.bulk = null; renderModal(); goto('overview'); },
    exportZip: async el => {
      const slug = el.dataset.arg;
      const g = await installGate(slug, t('ZIP으로 내보낼게요'), t('그래도 내보내기'));
      if (!g) return;
      const p = await run(() => call('export_zip', { slug, force: g.force }));
      if (p) {
        toast(t('ZIP을 만들었어요 — Claude 설정 › 기능 › 스킬에서 올려 주세요'));
        const r = await run(() => call('refresh'));
        if (r) { S.snap = r; render(); }
      }
    },
    openClaudeApp: () => openUrl(S.snap.claudeAppUrl),
    openSkillDir: el => run(() => call('open_skill_dir', { slug: el.dataset.arg })),
    openPath: el => run(() => call('open_path', { path: el.dataset.arg })),
    openSpecial: el => run(() => call('open_special', { which: el.dataset.arg })),

    createOpen: async () => {
      if (S.page !== 'library') await goto('library');
      if (inTrash()) segH.filter('all');
      S.creating = S.creating || { name: '', description: '' };
      render();
      setTimeout(() => { const e = document.getElementById('new-name'); e && e.focus(); }, 0);
    },
    createCancel: () => { S.creating = null; render(); },
    createDo: async () => {
      const c = S.creating;
      const r = await run(() => call('skill_create', { name: c.name.trim(), description: c.description.trim() }));
      if (r) { take(r); S.creating = null; toast(t('만들었어요 — 본문을 채워 주세요')); openSkill(r.slug, 'edit'); }
    },
    duplicate: async el => {
      const r = await run(() => call('skill_duplicate', { slug: el.dataset.arg }));
      if (r) { take(r); toast(t('{name}(으)로 복제했어요', { name: r.slug })); openSkill(r.slug); }
    },
    deleteSkill: el => applyTrash('move', [el.dataset.arg], true),
    pickAll: () => { selected = new Set(tiles().map(c => c.dataset.pick)); paintSelection(); },
    pickNone: () => { selected.clear(); anchor = null; paintSelection(); },
    movePicked: () => applyTrash('move', [...selected]),
    favToggle: el => toggleFavorite([el.dataset.arg]),
    favPicked: () => toggleFavorite([...selected]),
    catPicked: el => pickCategory([...selected], el, 'picked'),
    catPick: el => pickCategory([el.dataset.arg], el, 'detail'),
    catFilter: el => { S.cat = el.dataset.arg || null; render(); },
    catMenu: el => categoryMenu(el.dataset.arg, el, 'cat'),
    catNew: () => editCategory(null),
    modalColor: el => { const m = S.modal; if (!m || !m.colors) return; m.colors.value = S.lastColor = el.dataset.arg; renderModal(); document.getElementById('modal-input')?.focus(); },
    restore: el => applyTrash('restore', el.dataset.arg ? [el.dataset.arg] : [...selected]),
    purge: el => applyTrash('purge', el.dataset.arg ? [el.dataset.arg] : [...selected]),
    emptyTrash: () => applyTrash('purge', S.trash.map(item => item.id)),
    tab: async el => {
      const v = el.dataset.arg || el.dataset.v;
      S.tab = v;
      render();
      if (!S.detail) loadDetail();
    },
    tagFilter: el => { S.tag = S.tag === el.dataset.arg ? null : el.dataset.arg; render(); },
    tagRemove: async el => {
      const s = skillBy(S.slug);
      const r = await run(() => call('skill_meta', { slug: S.slug, tags: s.tags.filter(x => x !== el.dataset.arg) }));
      if (r) { S.snap = r; render(); }
    },

    editSave: () => saveDraft(),
    editRevert: () => { S.draft = draftFromDetail(S.detail); S.issues = null; render(); },

    fileOpen: async el => {
      const path = el.dataset.arg;
      if (S.file && S.file.content !== S.file.orig && !(await leaveOk())) return;
      const content = await run(() => call('file_read', { slug: S.slug, path }));
      if (content != null) { S.file = { path, content, orig: content }; render(); }
    },
    fileClose: async () => { if (S.file && S.file.content !== S.file.orig && !(await leaveOk())) return; S.file = null; render(); },
    fileSave: () => saveFile(),
    fileNew: async () => {
      const r = await ask({ title: t('새 파일'), msg: t('스킬 폴더 안의 경로를 적어 주세요. 하위 폴더도 돼요.'), input: { value: 'reference.md', placeholder: 'scripts/run.py' }, ok: t('만들기') });
      if (r !== 'ok') return;
      const path = (S.lastInput || '').trim();
      if (!path) return;
      S.file = { path, content: '', orig: '', isNew: true };
      render();
      setTimeout(() => { const e = document.getElementById('file-ed'); e && e.focus(); }, 0);
    },
    fileDelete: async el => {
      const r = await ask({ title: t('{name}을(를) 지울까요?', { name: el.dataset.arg }), msg: t('휴지통으로 옮겨요.'), ok: t('지우기'), danger: true });
      if (r !== 'ok') return;
      const res = await run(() => call('file_delete', { slug: S.slug, path: el.dataset.arg }));
      if (res) { take(res); if (S.file && S.file.path === el.dataset.arg) S.file = null; toast(t('지웠어요')); loadDetail(); }
    },

    addProject: async () => {
      // 기본 선택: 지금 켜 둔 에이전트들
      const on = [...new Set(enabledTargets().map(x => x.agent).filter(a => a !== 'other'))];
      const value = on.length ? on : ['claude-code', 'codex'];
      const r = await ask({
        title: t('프로젝트 추가'),
        msg: t('어떤 에이전트로 쓸지 고르고 프로젝트 폴더를 고르면, 그 안의 스킬 폴더를 설치 위치로 추가해요.'),
        chips: { options: AGENT_CHOICES(), value },
        ok: t('폴더 고르기'),
      });
      if (r !== 'ok' || !S.lastChips.length) return;
      const s = await run(() => call('target_add_project', { agent: S.lastChips.join(',') }));
      if (s) { S.settings = s; toast(t('추가했어요')); const snap = await run(() => call('refresh')); if (snap) S.snap = snap; render(); }
    },
    modalChip: el => {
      const v = el.dataset.arg;
      const c = S.modal && S.modal.chips;
      if (!c) return;
      c.value = c.value.includes(v) ? c.value.filter(x => x !== v) : [...c.value, v];
      S.lastChips = c.value;
      renderModal();
    },
    modalExample: el => {
      if (!S.modal || !S.modal.input || S.modal.busy) return;
      S.modal.input.value = el.dataset.arg;
      S.lastInput = el.dataset.arg;
      renderModal();
      const i = document.getElementById('modal-input');
      if (i) { i.focus(); i.setSelectionRange(i.value.length, i.value.length); }
    },
    targetPath: async el => {
      const s = await run(() => call('target_pick_path', { id: el.dataset.arg }));
      if (s) { S.settings = s; const snap = await run(() => call('refresh')); if (snap) S.snap = snap; render(); }
    },
    targetReset: async el => {
      const s = await run(() => call('target_reset_path', { id: el.dataset.arg }));
      if (s) { S.settings = s; const snap = await run(() => call('refresh')); if (snap) S.snap = snap; render(); }
    },
    targetRemove: async el => {
      const r = await ask({ title: t('설치 위치를 뺄까요?'), msg: t('목록에서만 빼요. 폴더 안의 스킬은 그대로 남아요.'), ok: t('빼기'), danger: true });
      if (r !== 'ok') return;
      const s = await run(() => call('target_remove', { id: el.dataset.arg }));
      if (s) { S.settings = s; const snap = await run(() => call('refresh')); if (snap) S.snap = snap; render(); }
    },
    libraryChange: async () => {
      const s = await run(() => call('library_change_dir'));
      if (s) { S.settings = s; const snap = await run(() => call('refresh')); if (snap) S.snap = snap; render(); toast(t('라이브러리 폴더를 바꿨어요')); }
    },
    libraryReset: () => setSettings({ libraryDir: '' }),
    colorReset: () => setSettings({ theme: { bg: '', text: '', accent: '' } }),

    recStart: () => recStart(),
    recCancel: () => recEnd(false),
    updateCheck: async () => {
      const u = await run(() => call('update_check'));
      if (u === undefined) return;
      S.update = u;
      if (u) showUpdate(); else toast(t('최신 버전이에요'));
      render();
    },
    updatePrompt: () => showUpdate(true),
    historyPage: el => showHistory(Number(el.dataset.arg) || 1),

    healthRefresh: () => loadHealth(),
    hSort: el => {
      const k = el.dataset.arg;
      if (S.hSort === k) S.hDir = -S.hDir;
      else { S.hSort = k; S.hDir = k === 'name' || k === 'verdict' ? 1 : -1; }
      render();
    },
    archiveSkill: el => archiveSkills([el.dataset.arg]),
    archiveDead: () => archiveSkills(S.health ? S.health.skills.filter(x => x.verdict === 'dead').map(x => x.slug) : [], true),
    unarchive: el => unarchiveSkill(el.dataset.arg),
    sgCopy: async el => {
      const x = healthOf(el.dataset.arg);
      if (!x || !x.suggestion) return;
      const ok = await copyText(x.suggestion.draft);
      toast(ok ? t('복사했어요') : t('복사하지 못했어요 — 화면의 글자를 직접 선택해 복사해 주세요'), !ok);
    },

    cleanupOpen: () => openCleanup(),
    cuPick: el => {
      S.cleanup.picks[el.dataset.arg] = el.dataset.arg2 || '';
      S.cleanup.bulk = '';
      render();
    },
    cuApply: async () => {
      const cu = S.cleanup;
      if (!cu || cu.busy) return;
      cu.busy = true; render();
      const picks = {};
      for (const d of cu.plan.divergent) if (cu.picks[d.slug]) picks[d.slug] = cu.picks[d.slug];
      const r = await run(() => call('cleanup_apply', { choices: { picks, legacy: !!(cu.plan.legacy && cu.legacy), external: !!(cu.plan.external && cu.external) } }));
      cu.busy = false;
      if (r) { S.snap = r.snapshot; S.settings = r.settings; cu.result = r.report; cu.picks = {}; cu.bulk = 'newest'; toast(r.report.errors.length ? t('일부는 정리하지 못했어요') : t('정리했어요'), r.report.errors.length > 0); }
      render();
      await loadPlan();
    },
    deepScan: el => deepScan(el.dataset.arg),
    copyInstall: async () => {
      const ok = await copyText(installCommand);
      toast(ok ? t('복사했어요') : t('복사하지 못했어요 — 화면의 글자를 직접 선택해 복사해 주세요'), !ok);
    },
    secOpen: el => openSec(el.dataset.arg),
    secRescan: el => openSec(el.dataset.arg, true),
    secClose: () => closeSec(),
    // 가져오기 확인은 바깥을 눌러도 닫지 않아요 (실수로 버리지 않게).
    secBack: (el, e) => { if (e.target === el && S.sec && S.sec.kind !== 'import') closeSec(); },
    secForce: () => { const v = S.sec; if (!v || v.kind !== 'install' || !v.ack) return; S.sec = null; renderModal(); v.resolve(true); },
    secImport: () => decideImport(true),
    secSkip: () => decideImport(false),
    modalOk: () => { if (S.modal && S.modal.busy) return; S.lastCheck = !!(document.getElementById('modal-check') || {}).checked; closeModal('ok'); },
    modalAlt: () => closeModal('alt'),
    modalCancel: () => closeModal('cancel'),
    modalBack: (el, e) => { if (e.target === el) closeModal('cancel'); },
  };

  async function importPick(kind) {
    const r = await run(() => call('import_pick', { kind }));
    if (!r) return;
    take(r);
    afterImport(r.slugs, r.errors, r.pending);
  }
  function afterImport(slugs, errors, pending) {
    // 보안 검사에서 SAFE가 아닌 스킬은 아직 들어오지 않았어요 — 근거를 보여주고 물어봐요.
    if (pending && pending.length) { render(); reviewImports(pending, slugs, errors); return; }
    if (errors.length && !slugs.length) { toast(errors[0], true); render(); return; }
    const done = t('{n}개를 가져왔어요', { n: slugs.length });
    toast(errors.length ? `${done} · ${errors[0]}` : done, errors.length > 0);
    if (slugs.length === 1) openSkill(slugs[0]); else render();
  }

  const segH = {
    cuBulk: v => {
      const cu = S.cleanup;
      cu.bulk = v;
      for (const d of cu.plan.divergent) cu.picks[d.slug] = pickFor(d, v);
      render();
    },
    filter: v => { selected.clear(); anchor = null; S.filter = v; render(); if (inTrash()) loadTrash(); },
    sort: v => setSettings({ sort: v }),
    tab: v => A.tab({ dataset: { v } }),
    editMode: async v => {
      if (!S.draft || S.draft.mode === v || !S.detail) return;
      if (S.draft.dirty && !(await saveDraft())) return;
      S.draft = Object.assign(draftFromDetail(S.detail), { mode: v });
      S.issues = null;
      render();
    },
    mode: v => setSettings({ theme: { mode: v } }),
    preset: v => setSettings({ theme: { preset: v, bg: '', text: '', accent: '' } }),
    font: v => setSettings({ theme: { font: v } }),
    zoom: v => setSettings({ theme: { zoom: Number(v) } }),
    language: v => setSettings({ language: v }),
    hDead: v => setHealthCfg({ deadAfterDays: Number(v) }),
    hDesc: v => setHealthCfg({ descMaxChars: Number(v) }),
    backupOne: v => { const b = S.backup; if (!b || b.busy) return; const [id, c] = v.split('|'); b.picks[id] = c; renderBackup(); },
    backupAll: v => { const b = S.backup; if (!b || b.busy) return; for (const i of b.plan.items) if (i.existing) b.picks[i.id] = v.split('|')[1]; renderBackup(); },
    modalSeg: v => { if (S.modal) { S.modal.seg.value = v; S.lastSeg = v; renderModal(); } },
  };

  // ───────────────────────── 이벤트 연결 ─────────────────────────
  document.addEventListener('click', e => {
    const card = e.target.closest('[data-pick]');
    if (card) {
      const act = e.target.closest('[data-act]')?.dataset.act;
      if (!act || (act === 'open' && (selected.size || e.ctrlKey || e.metaKey || e.shiftKey))) {
        pick(card.dataset.pick, e.shiftKey);
        return;
      }
    }
    const s = e.target.closest('[data-seg]');
    if (s) { e.preventDefault(); const h = segH[s.dataset.seg]; h && h(s.dataset.v); return; }
    const el = e.target.closest('[data-act]');
    if (!el || el.disabled) return;
    const fn = A[el.dataset.act];
    if (!fn) return;
    // 대화상자 바깥(…Back)은 바로 그 자리를 눌렀을 때만 닫아요. 안쪽을 누른 건 그대로 둬야
    // 체크박스 같은 기본 동작이 막히지 않아요.
    if (e.target !== el && /Back$/.test(el.dataset.act)) return;
    // 표 안의 버튼을 누르면 행 클릭은 하지 않아요. (스킬 카드 안의 보안 배지처럼 버튼 안에 든 것은 그대로 받아요.)
    const inner = e.target.closest('button');
    if (el.tagName !== 'BUTTON' && inner && inner !== el && el.contains(inner)) return;
    e.preventDefault();
    fn(el, e);
  });

  const setPath = (obj, path, val) => {
    const ks = path.split('.');
    let o = obj;
    for (let i = 0; i < ks.length - 1; i++) o = o[ks[i]];
    o[ks[ks.length - 1]] = val;
  };

  // 한글 입력(IME) 조합 중에는 다시 그리지 않아요 — 다시 그리면 조합 중인 글자가 깨져요.
  function updateMeta(el) {
    const meta = el.closest('.field') && el.closest('.field').querySelector('.meta');
    if (!meta) return;
    const k = el.dataset.draft || el.dataset.model;
    const n = el.value.length;
    if (k === 'name' || k === 'creating.name') meta.textContent = `${n}/64`;
    else if (k === 'description' || k === 'creating.description') { meta.textContent = `${n}/1024`; meta.classList.toggle('over', n > 1024); }
    else { const l = el.value.split('\n').length; meta.textContent = t('{n}줄', { n: l }); meta.classList.toggle('over', l > 500); }
  }

  function onInput(el, composing) {
    if (el.dataset.model) {
      const m = el.dataset.model;
      const wasDirty = S.file && S.file.content !== S.file.orig;
      setPath(S, m, el.value);
      if (m === 'modal.input.value') S.lastInput = el.value;
      if (composing) return;
      if (m === 'q' || m === 'creating.name') render();
      else if (m === 'creating.description') {
        updateMeta(el);
        const b = document.getElementById('create-do');
        const c = S.creating;
        if (b) b.disabled = !(NAME_RE.test(c.name) && c.name.length <= 64 && c.description.trim());
      } else if (m === 'file.content' && wasDirty !== (S.file.content !== S.file.orig)) render();
      return;
    }
    if (el.dataset.draft && S.draft) {
      S.draft[el.dataset.draft] = el.value;
      const wasDirty = S.draft.dirty;
      S.draft.dirty = true;
      liveCheck();
      updateMeta(el);
      if (!wasDirty && !composing) render();
      return;
    }
    if (el.dataset.color) {
      const v = el.value.toUpperCase();
      const patch = { theme: { [el.dataset.color]: v } };
      TH.apply(Object.assign({}, S.settings.theme, patch.theme));
      colorSave(patch);
    }
  }
  document.addEventListener('input', e => onInput(e.target, e.isComposing));
  document.addEventListener('compositionend', e => onInput(e.target, false));
  const colorSave = debounce(patch => setSettings(patch), 200);

  document.addEventListener('change', e => {
    const el = e.target;
    if (el.dataset.secAck && S.sec) {
      // 다시 그리지 않아요 — 근거 목록의 스크롤 위치를 지켜요.
      S.sec.ack = el.checked;
      const b = document.getElementById('sec-force');
      if (b) b.disabled = !el.checked;
    } else if (el.dataset.cu && S.cleanup) { S.cleanup[el.dataset.cu] = el.checked; render(); }
    else if (el.dataset.set) setSettings({ [el.dataset.set]: el.checked });
    else if (el.dataset.targetOn) {
      const targets = S.settings.targets.map(x => x.id === el.dataset.targetOn ? Object.assign({}, x, { enabled: el.checked }) : x);
      setSettings({ targets });
    } else if (el.dataset.fav) {
      toggleFavorite([el.dataset.fav]);
    }
  });

  document.addEventListener('keydown', e => {
    if (S.rec) {
      e.preventDefault(); e.stopPropagation();
      if (e.key === 'Escape') { recEnd(false); return; }
      const accel = accelFromEvent(e, S.platform);
      if (accel) recEnd(true, accel);
      return;
    }
    if (menu) { menuKey(e); return; }
    // 어디서든 검색 단축키. 보통은 OS가 먼저 받아서(hotkeys.rs) 여기까지 오지 않고, 등록에 실패했을 때도 창 안에서는 되게 해요.
    // 키 자리로 비교하고 조합 중인지는 보지 않아서, 한글 입력 상태에서도 똑같이 동작해요.
    const dialog = S.modal || S.sec || S.diff || S.share || S.bulk || S.backup;
    if (!dialog && S.settings && S.settings.hotkeyEnabled && accelMatches(e, S.settings.hotkey, S.platform)) {
      e.preventDefault();
      if (!e.repeat) focusSearch();
      return;
    }
    if (e.isComposing) return;
    // macOS는 ⌘, 그 밖은 Ctrl (⌘가 없는 키보드도 있어서 Windows·Linux에서는 둘 다 받아요)
    const mod = isMac() ? e.metaKey : (e.ctrlKey || e.metaKey);
    const inField = /^(INPUT|TEXTAREA|SELECT)$/.test((e.target && e.target.tagName) || '');
    if (S.modal) {
      if (e.key === 'Escape') { e.preventDefault(); closeModal('cancel'); }
      if (S.modal?.trashConfirm || S.modal?.updatePrompt || S.modal?.focusCancel || S.modal?.history) return;
      if (e.key === 'Enter' && e.target.tagName !== 'TEXTAREA') { e.preventDefault(); A.modalOk(); }
      return;
    }
    if (S.sec) {
      if (e.key === 'Escape') { e.preventDefault(); closeSec(); }
      return;
    }
    if (S.diff) {
      if (e.key === 'Escape') { e.preventDefault(); closeDiff(); }
      return;
    }
    if (S.share) {
      if (e.key === 'Escape') { e.preventDefault(); closeShare(); }
      return;
    }
    if (S.bulk) {
      if (e.key === 'Escape') { e.preventDefault(); closeBulk(); }
      return;
    }
    if (S.backup) {
      if (e.key === 'Escape') { e.preventDefault(); closeBackup(); }
      return;
    }
    if (e.key === 'Escape' && (carry || drag || selected.size)) {
      pendingDrag = null;
      if (carry) endCarry(false); else if (drag) endDrag(true); else A.pickNone();
      return;
    }
    if (mod && letterKey(e, 's')) {
      e.preventDefault();
      if (S.file) saveFile(); else if (S.draft && S.draft.dirty) saveDraft();
      return;
    }
    if (mod && letterKey(e, 'n')) { e.preventDefault(); if (!e.repeat) importAny(); return; }
    if ((mod && letterKey(e, 'f')) || (!inField && e.key === '/')) { e.preventDefault(); focusSearch(); return; }
    if (e.target.id === 'tag-input' && e.key === 'Enter') {
      e.preventDefault();
      const v = S.tagInput.trim();
      if (!v) return;
      const s = skillBy(S.slug);
      run(async () => { const r = await call('skill_meta', { slug: S.slug, tags: [...s.tags, v] }); S.snap = r; S.tagInput = ''; render(); });
      return;
    }
    if (e.target.id === 'new-name' && e.key === 'Enter') { e.preventDefault(); const d = document.getElementById('new-desc'); d && d.focus(); return; }
    if (e.key === 'Escape') {
      if (inField) { e.target.blur(); return; }
      if (S.creating) { S.creating = null; render(); return; }
      if (S.page === 'skill') goto('library');
      else if (S.page === 'cleanup') goto('overview');
    }
  }, true);

  // 녹음은 어떤 이탈 경로에서도 취소해요: 포커스 잃음, 숨김, 페이지 닫힘.
  window.addEventListener('blur', () => recEnd(false));
  document.addEventListener('visibilitychange', () => { if (document.hidden) recEnd(false); });
  window.addEventListener('beforeunload', () => { if (S.rec) call('hotkey_resume'); });
  // 시스템 언어를 따라가는 중이면 OS 언어가 바뀔 때 같이 바꿔요.
  window.addEventListener('languagechange', async () => { if (S.settings && (S.settings.language || 'system') === 'system') { await applyLang(); render(); } });

  async function focusSearch() {
    if (S.page !== 'library') await goto('library');
    if (inTrash()) segH.filter('all');
    const q = document.getElementById('q');
    if (q) { q.focus(); q.select(); }
  }

  // ───────────────────────── 시작 ─────────────────────────
  async function start() {
    const d = await api.init();
    Object.assign(S, {
      settings: d.settings, snap: d.snapshot, version: d.version, platform: d.platform, release: d.release,
      update: d.update, dataDir: d.dataDir, defaultLibrary: d.defaultLibrary, hotkeyError: d.hotkeyError,
      firstImported: d.firstImported || 0,
    });
    // macOS는 기본 신호등 버튼을 쓰고 자체 창 버튼을 숨겨요 (windows.rs의 Overlay 타이틀바).
    document.body.classList.toggle('mac', S.platform === 'macos');
    TH.apply(S.settings.theme);
    TH.watch(() => S.settings.theme);
    S.lang = '';
    await applyLang(true);
    render();

    showUpdate();
    loadHealth(true);
    loadTrash();

    api.on('snapshot', snap => {
      S.snap = snap;
      render();
      refreshHealth();
      if (!trashBusy) loadTrash();
      if (S.page === 'skill') reloadDetail();
    });
    api.on('settings', async s => {
      const langChanged = (s.language || 'system') !== (S.settings.language || 'system');
      S.settings = s; TH.apply(s.theme);
      if (langChanged) await applyLang(true);
      render();
    });
    api.on('event', ev => {
      if (!ev) return;
      if (ev.type === 'toast') toast(ev.msg);
      else if (ev.type === 'focusSearch') focusSearch();
      else if (ev.type === 'drag') $drop.classList.toggle('on', !!ev.over);
      else if (ev.type === 'imported') afterImport(ev.slugs || [], ev.errors || [], ev.pending || []);
      else if (ev.type === 'update') { S.update = ev.info || null; render(); showUpdate(); }
      else if (ev.type === 'hotkey') { S.hotkeyError = ev.error || null; render(); }
    });
  }

  start().catch(e => {
    $app.innerHTML = `<div class="page"><div class="err">${I.alert}<span>${t('앱을 시작하지 못했어요 — {e}', { e: esc(e && e.message || e) })}</span></div></div>`;
  });

  // 미리보기·테스트용
  window.__SL = { S, render, goto, openSkill, openCleanup, openDiff, importGithub: importAny, openShare, openBulk, loadHealth, openSec, reviewImports, t };
})();
