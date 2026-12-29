'use strict';

// ---------- small helpers ----------
const $ = (sel, root = document) => root.querySelector(sel);
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const pad = n => String(n).padStart(2, '0');
const iso = d => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const parse = s => { const [y, m, d] = s.split('-').map(Number); return new Date(y, m - 1, d); };
const addDays = (s, n) => { const d = parse(s); d.setDate(d.getDate() + n); return iso(d); };
const monday = s => addDays(s, -((parse(s).getDay() + 6) % 7));
const today = () => iso(new Date());
const WDS = { en: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'], es: ['Lun', 'Mar', 'Mié', 'Jue', 'Vie', 'Sáb', 'Dom'] };
let LANG = localStorage.getItem('rumbo-lang') || ((navigator.language || '').toLowerCase().startsWith('es') ? 'es' : 'en');
let WD = WDS[LANG];
const fmt = (s, opts) => parse(s).toLocaleDateString(LANG === 'es' ? 'es-ES' : 'en-GB', opts);
const KINDS = { task: 'Task', event: 'Event', meal: 'Meal', training: 'Training' };
const SLOTS = ['breakfast', 'lunch', 'snack', 'dinner'];
const INTENSITY = ['easy', 'medium', 'hard'];
const TYPES = ['strength', 'cardio', 'mobility', 'sport'];
const VIEWS = ['day', 'week', 'month', 'food', 'training', 'routine', 'insights', 'more'];
const GOALS = [['lose', 'Lose fat'], ['maintain', 'Stay the same'], ['gain', 'Gain muscle']];
const ACTIVITY = [['1.2', 'Mostly sitting'], ['1.375', '1-3 sessions'], ['1.55', '3-5 sessions'], ['1.725', '6-7 sessions']];
const MACROS = [['protein', 'Protein'], ['carbs', 'Carbs'], ['fat', 'Fat']];
const cap = s => s ? s[0].toUpperCase() + s.slice(1) : '';

function weekNo(s) {
  const d = parse(s); d.setDate(d.getDate() + 3 - ((d.getDay() + 6) % 7));
  const first = new Date(d.getFullYear(), 0, 4);
  return 1 + Math.round(((d - first) / 864e5 - 3 + ((first.getDay() + 6) % 7)) / 7);
}

const ICON = {
  day: '<path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4 7 17M17 7l1.4-1.4"/><circle cx="12" cy="12" r="4"/>',
  week: '<rect x="3" y="5" width="18" height="15" rx="3"/><path d="M3 10h18M8 3v4M16 3v4"/>',
  month: '<rect x="3" y="3" width="7" height="7" rx="2"/><rect x="14" y="3" width="7" height="7" rx="2"/><rect x="3" y="14" width="7" height="7" rx="2"/><rect x="14" y="14" width="7" height="7" rx="2"/>',
  routine: '<path d="M17 2l4 4-4 4"/><path d="M3 11V9a3 3 0 0 1 3-3h15M7 22l-4-4 4-4"/><path d="M21 13v2a3 3 0 0 1-3 3H3"/>',
  insights: '<path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/>',
  food: '<path d="M6 3v6a2 2 0 0 0 4 0V3M8 11v10M17 21V3c-2.2 1.5-3 4-3 7 0 1.5.8 2 3 2"/>',
  training: '<path d="M6.5 6.5v11M3.5 9v6M17.5 6.5v11M20.5 9v6M6.5 12h11"/>',
  more: '<circle cx="5" cy="12" r="1.4"/><circle cx="12" cy="12" r="1.4"/><circle cx="19" cy="12" r="1.4"/>',
  left: '<path d="M15 5l-7 7 7 7"/>', right: '<path d="M9 5l7 7-7 7"/>',
  plus: '<path d="M12 5v14M5 12h14"/>', check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
};
const icon = (name, cls = '') => `<svg class="ic ${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICON[name]}</svg>`;

function toast(msg, bad) {
  const t = $('#toast');
  t.textContent = tr(msg); t.className = bad ? 'show bad' : 'show';
  clearTimeout(toast.t); toast.t = setTimeout(() => t.className = '', 3200);
}

async function api(method, path, body) {
  const res = await fetch('/api' + path, {
    method, credentials: 'same-origin',
    headers: body ? { 'Content-Type': 'application/json' } : {},
    body: body ? JSON.stringify(body) : undefined,
  });
  if (res.status === 401 && path !== '/login') { drawLogin(); throw new Error('Signed out'); }
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(data.error || `Something went wrong (${res.status})`);
  return data;
}

// ---------- language ----------
// Screens are written in English and put into Spanish as they are drawn: every piece of text is
// looked up with its numbers taken out ("# kcal left of #"), so what you typed is never touched.
const MISS = new Set();
function trOne(s) {
  const nums = [];
  const hit = ES[s.replace(/\d+(?:[.,]\d+)?/g, n => (nums.push(n), '#'))];
  if (hit == null) return null;
  let i = 0;
  return hit.replace(/#/g, () => nums[i++] ?? '');
}
// Whole text first; failing that, its parts ("Food · Today", "Mark as done: <your title>").
function trDeep(s, seps) {
  const whole = trOne(s.trim());
  if (whole != null) return s.replace(s.trim(), whole);
  const sep = seps.find(x => s.includes(x));
  if (!sep) return null;
  const rest = seps.slice(seps.indexOf(sep) + 1);
  let any = false;
  const parts = s.split(sep).map(p => { const x = trDeep(p, rest); if (x == null) return p; any = true; return x; });
  return any ? parts.join(sep) : null;
}
function tr(text) {
  if (LANG === 'en' || typeof text !== 'string') return text;
  const m = text.match(/^(\s*)([\s\S]*?)(\s*)$/), core = m[2];
  if (!/[A-Za-z]{2}/.test(core)) return text;
  const out = trDeep(core, [' · ', ': ', ', ']);
  if (out == null) { MISS.add(core); return text; }
  return m[1] + out + m[3];
}
function localize(root) {
  document.documentElement.lang = LANG;
  if (LANG === 'en' || !root) return;
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    if (n.parentElement.closest('textarea, .entry-title, .entry-notes, .clip, .about, .last span, .plan-head h3, .lang')) continue;
    const x = tr(n.nodeValue);
    if (x !== n.nodeValue) n.nodeValue = x;
  }
  for (const el of root.querySelectorAll('[placeholder], [aria-label], [title]')) for (const a of ['placeholder', 'aria-label', 'title']) if (el.hasAttribute(a)) el.setAttribute(a, tr(el.getAttribute(a)));
}
function setLang(v) { LANG = v === 'es' ? 'es' : 'en'; WD = WDS[LANG]; localStorage.setItem('rumbo-lang', LANG); }
// A device with no choice yet follows the language saved on the server; otherwise the server follows the device.
async function syncLang() {
  try {
    const saved = (await api('GET', '/prefs')).lang;
    if (!localStorage.getItem('rumbo-lang') && saved) { setLang(saved); draw(); }
    else if (saved !== LANG) { localStorage.setItem('rumbo-lang', LANG); await api('PUT', '/prefs', { lang: LANG }); }
  } catch { /* not signed in */ }
}
window.rumboMissing = () => [...MISS];

// ---------- state and routing ----------
const S = { catalog: [], view: 'day', sub: '', date: today(), data: null, routines: [], habits: [], foods: [], workouts: [], plans: [], stats: null, form: null, signedIn: false };

function readRoute() {
  const [, view, arg] = location.hash.split('/');
  S.view = VIEWS.includes(view) ? view : 'day';
  const subs = { food: ['meals', 'plans'], training: ['workouts', 'plans'] }[S.view] || [];
  S.sub = subs.includes(arg) ? arg : '';
  S.date = /^\d{4}-\d{2}-\d{2}$/.test(arg || '') ? arg : (S.view === 'day' && !arg ? today() : S.date);
}
const go = (view, date) => { location.hash = `#/${view}${date ? '/' + date : ''}`; };

function rangeFor() {
  if (S.view === 'month') {
    const first = S.date.slice(0, 8) + '01';
    const from = monday(first);
    return [from, addDays(from, 41)];
  }
  const from = monday(S.date);
  return [S.view === 'training' ? addDays(from, -21) : from, addDays(from, 6)];
}

async function load() {
  if (S.view === 'routine') {
    [S.routines, S.habits] = await Promise.all([api('GET', '/routines'), api('GET', '/habits')]);
  } else if (S.view === 'insights') {
    S.stats = await api('GET', '/stats?days=30');
  } else if (S.view === 'more') {
    await api('GET', '/me');
  } else {
    const [from, to] = rangeFor(), lib = S.view === 'food' ? 'foods' : S.view === 'training' ? 'workouts' : '';
    const jobs = [];
    if (!S.sub) jobs.push(api('GET', `/range?from=${from}&to=${to}`).then(d => S.data = d));
    if (lib) jobs.push(api('GET', '/' + lib).then(d => S[lib] = d));
    if (lib && S.sub !== 'meals' && S.sub !== 'workouts') jobs.push(api('GET', '/plans').then(d => S.plans = d));
    if (S.sub === 'plans') jobs.push(api('GET', '/catalog').then(d => S.catalog = d));
    await Promise.all(jobs);
  }
}

async function refresh() {
  try { await load(); S.signedIn = true; draw(); }
  catch (e) { if (S.signedIn && e.message !== 'Signed out') toast(e.message, true); }
}

// ---------- shell ----------
const NAV = [['day', 'Today'], ['week', 'Week'], ['month', 'Month', 'wide'], ['food', 'Food'], ['training', 'Training'], ['routine', 'Routine', 'wide'], ['insights', 'Insights', 'wide'], ['more', 'More', 'narrow']];
const DATED = ['week', 'month', 'food', 'training'];

function draw() {
  const body = { day: drawDay, week: drawWeek, month: drawMonth, food: drawFood, training: drawTraining, routine: drawRoutine, insights: drawInsights, more: drawMore }[S.view]();
  const on = v => S.view === v || (v === 'more' && ['month', 'routine', 'insights'].includes(S.view));
  $('#app').innerHTML = `
    <nav class="nav" aria-label="Main">
      <a class="brand" href="#/day"><img src="/icon.svg" alt="" width="30" height="30"><span>Rumbo</span></a>
      ${NAV.map(([v, label, only]) => `<a href="#/${v}${DATED.includes(v) ? '/' + S.date : ''}" class="${on(v) ? 'on' : ''} ${only || ''}" ${S.view === v ? 'aria-current="page"' : ''}>${icon(v)}<span>${label}</span></a>`).join('')}
    </nav>
    <main id="view" class="v-${S.view}">${body}</main>
    ${S.view === 'insights' || S.view === 'more' ? '' : `<button class="fab" data-act="new" aria-label="Add">${icon('plus')}</button>`}`;
  localize($('#app'));
}

const dayEntries = d => S.data.entries.filter(e => e.date === d);
const ratio = list => list.length ? list.filter(e => e.done).length / list.length : 0;

function ring(value, size, label) {
  const r = size / 2 - 5, c = 2 * Math.PI * r;
  return `<svg class="ring" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}" role="img" aria-label="${esc(label)}">
    <circle cx="${size / 2}" cy="${size / 2}" r="${r}" class="ring-bg"/>
    <circle cx="${size / 2}" cy="${size / 2}" r="${r}" class="ring-fg" stroke-dasharray="${c}" stroke-dashoffset="${c * (1 - value)}" transform="rotate(-90 ${size / 2} ${size / 2})"/>
  </svg>`;
}

function meta(e) {
  const m = [];
  if (e.kind === 'meal') { if (e.kcal != null) m.push(`${e.kcal} kcal`); if (e.protein != null) m.push(`${e.protein} g protein`); }
  if (e.kind === 'training') { if (e.duration != null) m.push(`${e.duration} min`); if (e.intensity) m.push(cap(e.intensity)); }
  return m.join(' · ');
}
const tag = e => e.kind === 'meal' ? cap(e.slot || 'meal') : e.kind === 'task' ? (e.priority ? 'Priority' : '') : KINDS[e.kind];

function entryCard(e) {
  const t = tag(e), m = meta(e);
  return `<article class="entry k-${e.kind} ${e.done ? 'is-done' : ''}">
    <button class="tick" data-act="toggle" data-id="${e.id}" aria-pressed="${e.done ? 'true' : 'false'}" aria-label="${e.done ? 'Mark as not done' : 'Mark as done'}: ${esc(e.title)}">${icon('check')}</button>
    <button class="entry-body" data-act="edit" data-id="${e.id}">
      <span class="entry-top">${e.start ? `<span class="time">${e.start}${e.end ? `<small>–${e.end}</small>` : ''}</span>` : ''}${t ? `<span class="tag">${esc(t)}</span>` : ''}${e.routine_id ? `<span class="rep" title="From your weekly routine">${icon('routine')}</span>` : ''}</span>
      <span class="entry-title">${esc(e.title)}</span>
      ${m ? `<span class="entry-meta">${esc(m)}</span>` : ''}
      ${e.notes ? `<span class="entry-notes">${esc(e.notes)}</span>` : ''}
    </button>
  </article>`;
}

// ---------- day ----------
function drawDay() {
  const d = S.date, t = today(), list = dayEntries(d), week = monday(d);
  const done = list.filter(e => e.done).length;
  const rel = d === t ? 'Today' : d === addDays(t, 1) ? 'Tomorrow' : d === addDays(t, -1) ? 'Yesterday' : fmt(d, { year: 'numeric' });
  const anytime = list.filter(e => !e.start), timed = list.filter(e => e.start);
  const meals = list.filter(e => e.kind === 'meal');
  const sum = (xs, k) => xs.reduce((a, e) => a + (e[k] || 0), 0);
  const log = S.data.days.find(x => x.date === d) || {};
  const checked = new Set(S.data.habit_log.filter(l => l.date === d).map(l => l.habit_id));

  const strip = Array.from({ length: 7 }, (_, i) => {
    const x = addDays(week, i), xs = dayEntries(x);
    return `<a href="#/day/${x}" class="strip-day ${x === d ? 'on' : ''} ${x === t ? 'now' : ''}" aria-label="${fmt(x, { weekday: 'long', day: 'numeric', month: 'long' })}, ${xs.filter(e => e.done).length} of ${xs.length} done">
      <span>${WD[i]}</span><b>${parse(x).getDate()}</b><i><em style="width:${Math.round(ratio(xs) * 100)}%"></em></i></a>`;
  }).join('');

  const T = S.data.targets || {};
  const fuel = meals.length || T.kcal ? `<section class="card"><h2>Food <a href="#/food/${d}">Open</a></h2>
      <div class="fuel"><div><b>${sum(meals.filter(e => e.done), 'kcal')}</b><span>of ${T.kcal || sum(meals, 'kcal')} kcal</span></div>
      <div><b>${sum(meals.filter(e => e.done), 'protein')} g</b><span>of ${T.protein || sum(meals, 'protein')} g protein</span></div>
      <div><b>${meals.filter(e => e.done).length}/${meals.length}</b><span>meals</span></div></div></section>` : '';

  const habits = `<section class="card c-habits"><h2>Habits</h2>${S.data.habits.length
    ? `<div class="habits">${S.data.habits.map(h => `<button class="habit ${checked.has(h.id) ? 'on' : ''}" data-act="habit" data-id="${h.id}" aria-pressed="${checked.has(h.id)}"><span class="habit-dot">${checked.has(h.id) ? icon('check') : esc(h.emoji || '')}</span>${esc(h.name)}</button>`).join('')}</div>`
    : `<p class="hint">Small things you want to do every day. <a href="#/routine">Add your first habit</a>.</p>`}</section>`;

  const moods = ['😞', '😕', '😐', '🙂', '😄'];
  const daylog = `<section class="card"><h2>How the day went</h2>
    <div class="log-row"><span>Mood</span><div class="moods">${moods.map((m, i) => `<button data-act="mood" data-v="${i + 1}" class="${log.mood === i + 1 ? 'on' : ''}" aria-pressed="${log.mood === i + 1}" aria-label="Mood ${i + 1} of 5">${m}</button>`).join('')}</div></div>
    <div class="log-row"><span>Water</span><div class="stepper"><button data-act="water" data-v="-1" aria-label="One glass less">−</button><b>${log.water || 0}</b><button data-act="water" data-v="1" aria-label="One glass more">+</button><small>glasses</small></div></div>
    <div class="log-row"><label for="log-sleep">Sleep</label><div class="num"><input id="log-sleep" data-log="sleep" type="number" inputmode="decimal" step="0.25" min="0" max="24" value="${log.sleep ?? ''}" placeholder="–"><small>hours</small></div></div>
    <div class="log-row"><label for="log-weight">Weight</label><div class="num"><input id="log-weight" data-log="weight" type="number" inputmode="decimal" step="0.1" min="20" max="400" value="${log.weight ?? ''}" placeholder="–"><small>kg</small></div></div>
    <label class="sr" for="log-note">Note about the day</label>
    <textarea id="log-note" data-log="note" rows="3" placeholder="A line about the day…">${esc(log.note || '')}</textarea></section>`;

  const overdue = S.data.overdue && d === t ? `<div class="banner"><span><b>${S.data.overdue}</b> unfinished ${S.data.overdue === 1 ? 'task' : 'tasks'} from earlier days</span><button class="btn small" data-act="carry">Move to today</button></div>` : '';

  const lists = list.length ? `
      ${anytime.length ? `<h2 class="sec">Anytime</h2><div class="entries">${anytime.map(entryCard).join('')}</div>` : ''}
      ${timed.length ? `<h2 class="sec">Schedule</h2><div class="entries timeline">${timed.map(entryCard).join('')}</div>` : ''}`
    : `<div class="empty"><b>Nothing planned yet.</b><span>Type a task above, or press + to add a meal, a training or an event.</span></div>`;

  return `
    <header class="top">
      <div><p class="eyebrow">${rel} · Week ${weekNo(d)}</p><h1>${fmt(d, { weekday: 'long' })} <span>${fmt(d, { day: 'numeric', month: 'long' })}</span></h1></div>
      <div class="top-side">
        <div class="pager"><button data-act="prev" aria-label="Previous day">${icon('left')}</button>${d !== t ? `<a class="btn small ghost" href="#/day/${t}">Today</a>` : ''}<button data-act="next" aria-label="Next day">${icon('right')}</button></div>
        <div class="score">${ring(ratio(list), 64, `${done} of ${list.length} done`)}<span><b>${done}</b>/${list.length}</span></div>
      </div>
    </header>
    <div class="strip">${strip}</div>
    <div class="weeknav"><a href="#/day/${addDays(d, -7)}">${icon('left')} Previous week</a>${d !== t ? `<a href="#/day/${t}">Today</a>` : ''}<a href="#/day/${addDays(d, 7)}">Next week ${icon('right')}</a></div>
    ${overdue}
    <div class="cols">
      <div class="col-main">
        <form class="quick" data-form="quick"><label class="sr" for="quick">Add a task</label><input id="quick" name="title" autocomplete="off" maxlength="200" placeholder="${d === t ? 'Add a task for today…' : 'Add a task for this day…'}"><button class="btn" aria-label="Add task">${icon('plus')}</button></form>
        ${lists}
      </div>
      <aside class="col-side">${habits}${fuel}${daylog}</aside>
    </div>`;
}

// ---------- week ----------
function pagerHead(title, sub, prev, next, home) {
  return `<header class="top"><div><p class="eyebrow">${sub}</p><h1>${title}</h1></div>
    <div class="top-side"><div class="pager"><a href="${prev}" aria-label="Previous">${icon('left')}</a><a class="btn small ghost" href="${home}">Today</a><a href="${next}" aria-label="Next">${icon('right')}</a></div></div></header>`;
}

function drawWeek() {
  const from = monday(S.date), t = today();
  const cols = Array.from({ length: 7 }, (_, i) => {
    const d = addDays(from, i), list = dayEntries(d);
    const meals = list.filter(e => e.kind === 'meal').sort((x, y) => (SLOTS.indexOf(x.slot) + 9) % 9 - (SLOTS.indexOf(y.slot) + 9) % 9), rest = list.filter(e => e.kind !== 'meal');
    const kcal = Math.round(sumOf(meals, 'kcal'));
    const row = e => `<div class="mini k-${e.kind} ${e.done ? 'is-done' : ''}">
          <button class="tick" data-act="toggle" data-id="${e.id}" aria-pressed="${e.done ? 'true' : 'false'}" aria-label="${e.done ? 'Mark as not done' : 'Mark as done'}: ${esc(e.title)}">${icon('check')}</button>
          <button class="mini-body" data-act="edit" data-id="${e.id}" title="${esc(e.title)}"><span class="mini-top">${e.start ? `<span class="time">${e.start}</span>` : ''}<span>${cap(e.kind === 'meal' ? e.slot || 'meal' : e.kind)}</span>${e.kind === 'meal' && e.kcal ? `<i>${Math.round(e.kcal)}</i>` : e.duration ? `<i>${e.duration} min</i>` : ''}</span><span class="mini-title">${esc(e.title)}</span></button></div>`;
    return `<section class="wk-day ${d === t ? 'now' : ''}">
      <a class="wk-head" href="#/day/${d}"><span>${WD[i]}</span><b>${parse(d).getDate()}</b><small>${list.length ? `${list.filter(e => e.done).length}/${list.length}` : ''}</small></a>
      ${list.length ? `<i class="wk-bar"><i style="width:${list.filter(e => e.done).length / list.length * 100}%"></i></i>` : ''}
      <div class="wk-list">${rest.map(row).join('')}${!list.length ? '<p class="wk-none">Nothing planned</p>' : ''}</div>
      ${meals.length ? `<h3 class="wk-sub"><span>Meals</span>${kcal ? `<small>${kcal} kcal</small>` : ''}</h3><div class="wk-list">${meals.map(row).join('')}</div>` : ''}
      <button class="wk-add" data-act="new" data-date="${d}" aria-label="Add: ${fmt(d, { weekday: 'long' })}">${icon('plus')}</button>
    </section>`;
  }).join('');
  const to = addDays(from, 6);
  const title = `${fmt(from, { day: 'numeric', month: parse(from).getMonth() === parse(to).getMonth() ? undefined : 'short' })} – ${fmt(to, { day: 'numeric', month: 'long' })}`;
  return pagerHead(title, `Week ${weekNo(from)} · ${fmt(addDays(from, 3), { year: 'numeric' })}`, `#/week/${addDays(from, -7)}`, `#/week/${addDays(from, 7)}`, `#/week/${t}`) + `<div class="wk">${cols}</div>`;
}

// ---------- month ----------
function drawMonth() {
  const first = S.date.slice(0, 8) + '01', from = monday(first), t = today(), month = parse(first).getMonth();
  const shift = n => { const d = parse(first); d.setMonth(d.getMonth() + n); return iso(d); };
  const cells = Array.from({ length: 42 }, (_, i) => {
    const d = addDays(from, i), list = dayEntries(d), out = parse(d).getMonth() !== month;
    const kinds = Object.keys(KINDS).filter(k => list.some(e => e.kind === k));
    return `<a href="#/day/${d}" class="cell ${out ? 'out' : ''} ${d === t ? 'now' : ''}" aria-label="${fmt(d, { day: 'numeric', month: 'long' })}: ${list.length} planned, ${list.filter(e => e.done).length} done">
      <b>${parse(d).getDate()}</b>
      <span class="dots">${kinds.map(k => `<i class="k-${k}"></i>`).join('')}</span>
      ${list.length ? `<span class="cell-bar"><em style="width:${Math.round(ratio(list) * 100)}%"></em></span><small>${list.filter(e => e.done).length}/${list.length}</small>` : ''}</a>`;
  }).join('');
  return pagerHead(fmt(first, { month: 'long' }), fmt(first, { year: 'numeric' }), `#/month/${shift(-1)}`, `#/month/${shift(1)}`, `#/month/${t}`)
    + `<div class="legend">${Object.entries(KINDS).map(([k, l]) => `<span><i class="k-${k}"></i>${l}</span>`).join('')}</div>
       <div class="month"><div class="month-head">${WD.map(w => `<span>${w}</span>`).join('')}</div><div class="month-grid">${cells}</div></div>`;
}

// ---------- food ----------
const sumOf = (xs, k) => xs.reduce((a, e) => a + (e[k] || 0), 0);
const relDay = d => { const t = today(); return d === t ? 'Today' : d === addDays(t, 1) ? 'Tomorrow' : d === addDays(t, -1) ? 'Yesterday' : fmt(d, { year: 'numeric' }); };
const macroText = x => [x.kcal != null && `${x.kcal} kcal`, x.protein != null && `P ${x.protein}`, x.carbs != null && `C ${x.carbs}`, x.fat != null && `F ${x.fat}`].filter(Boolean).join(' · ');
const tabs = (base, list) => `<div class="tabs">${list.map(([sub, label]) => `<a href="#/${base}${sub ? '/' + sub : ''}" class="${S.sub === sub ? 'on' : ''}" ${S.sub === sub ? 'aria-current="page"' : ''}>${label}</a>`).join('')}</div>`;
const plainHead = (title, sub) => `<header class="top"><div><p class="eyebrow">${sub}</p><h1>${title}</h1></div></header>`;

function drawFood() {
  const bar = tabs('food', [['', 'Day'], ['meals', 'Meal options'], ['plans', 'Meal plans']]);
  if (S.sub === 'meals') return plainHead('Meal options', 'Food · meals you eat often') + bar + drawLibrary('food');
  if (S.sub === 'plans') return plainHead('Meal plans', 'Food · a week of meals, decided once') + bar + drawPlans('meal');
  const d = S.date, t = today(), T = S.data.targets || {}, week = monday(d);
  const meals = dayEntries(d).filter(e => e.kind === 'meal'), eaten = meals.filter(e => e.done);
  const kcal = sumOf(eaten, 'kcal'), planned = sumOf(meals, 'kcal'), goal = T.kcal || planned;
  const left = T.kcal ? T.kcal - kcal : 0;
  const headline = T.kcal
    ? (left >= 0 ? `<b>${left}</b> kcal left of ${T.kcal}` : `<b>${-left}</b> kcal over your ${T.kcal} target`)
    : `<b>${planned}</b> kcal planned. <button class="link" data-act="targets">Set a daily target</button>`;
  const macros = MACROS.map(([k, label]) => {
    const got = sumOf(eaten, k), plan = sumOf(meals, k), of = T[k] || plan, pct = v => of ? Math.min(100, Math.round(v / of * 100)) : 0;
    return `<div class="macro m-${k}"><span>${label}</span><i><em class="plan" style="width:${pct(plan)}%"></em><em style="width:${pct(got)}%"></em></i><b>${got}<small> / ${of} g</small></b></div>`;
  }).join('');
  const slots = [...SLOTS, ''].map(slot => {
    const xs = meals.filter(e => (e.slot || '') === slot);
    if (!slot && !xs.length) return '';
    return `<div class="slot-head"><h2 class="sec">${slot ? cap(slot) : 'Other'}${xs.length ? ` <small>${sumOf(xs, 'kcal')} kcal</small>` : ''}</h2>
      <button class="btn small ghost" data-act="pick" data-lib="food" data-slot="${slot}" aria-label="Add a meal: ${cap(slot)}">${icon('plus')} Add</button></div>
      ${xs.length ? `<div class="entries">${xs.map(entryCard).join('')}</div>` : ''}`;
  }).join('');
  const days = Array.from({ length: 7 }, (_, i) => addDays(week, i));
  const vals = days.map(x => sumOf(dayEntries(x).filter(e => e.kind === 'meal' && e.done), 'kcal'));
  const top = Math.max(T.kcal || 0, ...vals, 1), fed = vals.filter(v => v > 0);
  const weekCard = `<section class="card"><h2>This week, kcal eaten</h2>
    <div class="wbars">${T.kcal ? `<u style="bottom:${T.kcal / top * 100}%"></u>` : ''}${days.map((x, i) => `<a href="#/food/${x}" class="${x === d ? 'on' : ''}" title="${fmt(x, { weekday: 'long' })}: ${vals[i]} kcal" aria-label="${fmt(x, { weekday: 'long' })}: ${vals[i]} kcal"><i class="${T.kcal && vals[i] > T.kcal * 1.05 ? 'over' : ''}" style="height:${vals[i] / top * 100}%"></i></a>`).join('')}</div>
    <div class="wlabels">${days.map((x, i) => `<span class="${x === t ? 'now' : ''}">${WD[i][0]}</span>`).join('')}</div>
    <p class="hint">${fed.length ? `Average ${Math.round(fed.reduce((a, b) => a + b, 0) / fed.length)} kcal on the ${fed.length} ${fed.length === 1 ? 'day' : 'days'} you logged.` : 'Tick meals as you eat them to fill this in.'}${T.kcal ? ' <span>The line is your target.</span>' : ''}</p></section>`;
  const targetCard = `<section class="card"><h2>Daily target</h2>${T.kcal || T.protein
    ? `<div class="fuel four">${[['kcal', 'kcal'], ['protein', 'g protein'], ['carbs', 'g carbs'], ['fat', 'g fat']].map(([k, l]) => `<div><b>${T[k] ?? '–'}</b><span>${l}</span></div>`).join('')}</div>`
    : `<p class="hint">Set how much you want to eat a day and the app counts down as you tick meals.</p>`}
    <button class="btn ghost" data-act="targets">${T.kcal ? 'Change target' : 'Set target'}</button></section>`;
  const plan = S.plans.find(p => p.kind === 'meal' && p.active);
  const planCard = `<section class="card"><h2>Meal plan</h2><p class="hint">${plan ? `<b>${esc(plan.name)}</b> fills your meals every week.` : 'No plan in use. Decide a week of meals once and it fills every week by itself.'}</p><div class="stack"><a class="btn ghost" href="#/food/plans">${plan ? 'Open plans' : 'Make a meal plan'}</a><button class="btn ghost" data-act="shop">Shopping list</button></div></section>`;
  return pagerHead(`${fmt(d, { weekday: 'long' })} <span>${fmt(d, { day: 'numeric', month: 'long' })}</span>`, `Food · ${relDay(d)}`, `#/food/${addDays(d, -1)}`, `#/food/${addDays(d, 1)}`, `#/food/${t}`) + bar + `
    <div class="cols">
      <div class="col-main">
        <section class="card food-sum">
          <div class="score big">${ring(goal ? Math.min(1, kcal / goal) : 0, 132, `${kcal} of ${goal} kcal eaten`)}<span><b>${kcal}</b>kcal eaten</span></div>
          <div class="food-side"><p class="food-left">${headline}</p>${macros}</div>
        </section>
        ${slots}
      </div>
      <aside class="col-side">${weekCard}${targetCard}${planCard}</aside>
    </div>`;
}

// ---------- meal options and workouts ----------
function libRow(lib, x, act = 'edit-lib') {
  const food = lib === 'food';
  const small = food ? macroText(x) : [x.type && cap(x.type), x.duration != null && `${x.duration} min`, x.intensity && cap(x.intensity)].filter(Boolean).join(' · ');
  const more = food ? x.notes : (x.exercises || '').split('\n').filter(Boolean).join(' · ');
  return `<button type="button" class="rt k-${food ? 'meal' : 'training'}" data-act="${act}" data-lib="${lib}" data-id="${x.id}" data-name="${esc(x.name.toLowerCase())}">
    <span class="rt-main"><b>${esc(x.name)}</b>${small ? `<small>${esc(small)}</small>` : ''}${more ? `<small class="clip">${esc(more)}</small>` : ''}</span></button>`;
}

function drawLibrary(lib) {
  const food = lib === 'food', list = food ? S.foods : S.workouts, key = food ? 'slot' : 'type';
  const groups = [...(food ? SLOTS : TYPES), null].map(g => [g, list.filter(x => (x[key] || null) === g)]).filter(([, xs]) => xs.length);
  const starter = `<button class="btn ghost" data-act="starter" data-lib="${lib}">${food ? 'Add the starter meals' : 'Add the starter workouts'}</button>`;
  return `<div class="col-main lib">
    ${groups.length ? groups.map(([g, xs]) => `<h2 class="sec">${g ? cap(g) : food ? 'Any time' : 'Other'}</h2><div class="rts two">${xs.map(x => libRow(lib, x)).join('')}</div>`).join('')
      : `<div class="empty"><b>${food ? 'No meal options yet.' : 'No workouts yet.'}</b><span>${food ? 'Save the meals you eat often, with their calories, and adding one to a day takes two taps.' : 'Save your sessions with their exercises, and planning a week takes seconds.'}</span></div>`}
    <div class="btn-row"><button class="btn" data-act="new">${icon('plus')} New ${food ? 'meal option' : 'workout'}</button>${list.length < (food ? 84 : 23) ? starter : ''}</div>
    ${food ? `<p class="hint">Starter meals list their amounts in grams and the calories are worked out from them. Change them to match what you really eat.</p>` : ''}
  </div>`;
}

// ---------- meal and training plans ----------
function drawPlans(kind) {
  const meal = kind === 'meal', plans = S.plans.filter(p => p.kind === kind), lib = meal ? 'food' : 'workout', T = (S.data && S.data.targets) || {};
  const card = p => `<section class="card plan ${p.active ? 'active' : ''}">
    <div class="plan-head"><div><h3>${esc(p.name)}</h3><small>${p.active ? 'In use: it fills every week by itself' : 'Not in use'}</small></div>
      <button class="btn small ghost" data-act="edit-plan" data-id="${p.id}">Edit</button>
      <button class="btn small ${p.active ? '' : 'primary'}" data-act="plan-use" data-id="${p.id}" data-on="${p.active ? 0 : 1}">${p.active ? 'Stop using' : 'Use this plan'}</button></div>
    ${WD.map((w, i) => {
      const xs = p.items.filter(x => x.weekday === i + 1), kcal = sumOf(xs, 'kcal'), mins = sumOf(xs, 'duration');
      return `<div class="plan-day"><b>${w}</b><div class="pchips">${xs.map(x => `<span class="pchip k-${kind}">${x.slot || x.start ? `<small>${esc(x.slot ? cap(x.slot) : x.start)}</small>` : ''}${esc(x.name)}${x.servings && Math.abs(x.servings - 1) > 0.01 ? `<small class="por">×${x.servings}</small>` : ''}<button data-act="plan-unitem" data-id="${x.id}" aria-label="Remove: ${esc(x.name)}">${icon('close')}</button></span>`).join('')}
        <button class="padd" data-act="pick" data-lib="${lib}" data-plan="${p.id}" data-weekday="${i + 1}" aria-label="Add: ${w}">${icon('plus')}</button></div>
        <small class="plan-sum">${meal ? (kcal ? `${kcal} kcal` : '') : xs.length ? (mins ? `${mins} min` : '') : 'Rest'}</small></div>`;
    }).join('')}
    ${meal && p.items.length ? (T.kcal ? `<div class="btn-row"><button class="btn small ghost" data-act="plan-fit" data-id="${p.id}">Fit portions to my target (${T.kcal} kcal)</button></div>`
      : `<p class="hint">Set a daily target and the portions of this plan can be fitted to it. <button class="link" data-act="targets">Set target</button></p>`) : ''}
  </section>`;
  const ready = (S.catalog || []).filter(c => c.kind === kind), fits = ready.some(c => c.recommended);
  const preview = c => `<section class="card plan cat ${c.recommended ? 'active' : ''}">
    <div class="plan-head"><div><h3>${esc(c.name)}</h3><small>${meal ? `about ${c.kcal} kcal · ${c.protein} g protein a day` : `${c.sessions} active days a week`}</small></div>${c.recommended ? `<span class="badge">Fits your profile</span>` : ''}</div>
    <p class="about">${esc(c.about)}</p>${meal && c.fit ? `<p class="hint">When you add it, the amounts are fitted to your ${c.fit} kcal target.</p>` : ''}
    <details><summary>See the week</summary>${c.days.map((xs, i) => `<div class="plan-day"><b>${WD[i]}</b><div class="pchips">${xs.map(x => `<span class="pchip ro k-${kind}">${x.slot ? `<small>${cap(x.slot)}</small>` : ''}${esc(x.name)}</span>`).join('') || `<span class="plan-sum">Rest</span>`}</div><small class="plan-sum">${meal ? `${sumOf(xs, 'kcal')} kcal` : xs.length ? `${sumOf(xs, 'duration')} min` : ''}</small></div>`).join('')}</details>
    <div class="btn-row"><button class="btn small primary" data-act="cat-add" data-key="${c.key}" data-use="1">Use this plan</button><button class="btn small ghost" data-act="cat-add" data-key="${c.key}">Add it without using it</button></div>
  </section>`;
  const catalog = ready.length ? `<h2 class="sec ready">Ready-made plans</h2>
    <p class="hint">${fits ? 'The one marked fits what you told the app about you.' : 'Tell the app your goal and your week and it marks the plan that fits you.'} <button class="link" data-act="profile">${fits ? 'Change my profile' : 'Fill in my profile'}</button></p>
    ${[...ready.filter(c => c.recommended), ...ready.filter(c => !c.recommended)].map(preview).join('')}
    <p class="hint">${meal ? 'Calories are worked out from the amounts of each meal. After adding a plan you can swap any meal for another one.' : 'Start with weights you can lift with good form and add a little each week. If something hurts, stop and ask a professional.'}</p>` : '';
  return `<div class="col-main lib">
    ${plans.length ? plans.map(card).join('') : `<div class="empty"><b>No ${kind} plan yet.</b><span>${meal ? 'Lay out a week of meals from your meal options. The plan in use puts them on your calendar every week.' : 'Lay out your training week from your workouts. The plan in use puts the sessions on your calendar every week.'}</span></div>`}
    <div class="btn-row"><button class="btn" data-act="new">${icon('plus')} New ${kind} plan</button></div>
    ${catalog}
  </div>`;
}

// ---------- training ----------
function drawTraining() {
  const bar = tabs('training', [['', 'Week'], ['workouts', 'Workouts'], ['plans', 'Training plans']]);
  if (S.sub === 'workouts') return plainHead('Workouts', 'Training · your sessions') + bar + drawLibrary('workout');
  if (S.sub === 'plans') return plainHead('Training plans', 'Training · your week, decided once') + bar + drawPlans('training');
  const from = monday(S.date), t = today(), to = addDays(from, 6);
  const of = d => dayEntries(d).filter(e => e.kind === 'training');
  const days = Array.from({ length: 7 }, (_, i) => addDays(from, i));
  const all = days.flatMap(of), done = all.filter(e => e.done);
  const weeks = [3, 2, 1, 0].map(k => { const start = addDays(from, -7 * k); const xs = Array.from({ length: 7 }, (_, i) => of(addDays(start, i))).flat().filter(e => e.done); return { start, n: xs.length, min: sumOf(xs, 'duration') }; });
  const top = Math.max(...weeks.map(w => w.min), 1);
  const tile = (label, value, sub) => `<div class="tile"><span>${label}</span><b>${value}</b><small>${sub}</small></div>`;
  const rows = days.map((d, i) => { const xs = of(d); return `<div class="tday ${d === t ? 'now' : ''}">
      <a class="tday-head" href="#/day/${d}"><span>${WD[i]}</span><b>${parse(d).getDate()}</b></a>
      <div class="entries">${xs.length ? xs.map(entryCard).join('') : `<p class="rest">Rest</p>`}</div>
      <button class="wk-add" data-act="pick" data-lib="workout" data-date="${d}" aria-label="Add a training: ${fmt(d, { weekday: 'long' })}">${icon('plus')}</button></div>`; }).join('');
  const plan = S.plans.find(p => p.kind === 'training' && p.active);
  const title = `${fmt(from, { day: 'numeric', month: parse(from).getMonth() === parse(to).getMonth() ? undefined : 'short' })} – ${fmt(to, { day: 'numeric', month: 'long' })}`;
  return pagerHead(title, `Training · Week ${weekNo(from)}`, `#/training/${addDays(from, -7)}`, `#/training/${addDays(from, 7)}`, `#/training/${t}`) + bar + `
    <div class="tiles">
      ${tile('Sessions this week', `${done.length}<small>/${all.length}</small>`, all.length ? `${all.length - done.length} still to do` : 'nothing planned')}
      ${tile('Minutes trained', sumOf(done, 'duration'), `of ${sumOf(all, 'duration')} planned`)}
      ${tile('Hard sessions', done.filter(e => e.intensity === 'hard').length, 'done this week')}
    </div>
    <div class="cols">
      <div class="col-main tdays">${rows}</div>
      <aside class="col-side">
        <section class="card"><h2>Last 4 weeks, minutes</h2>
          <div class="wbars four">${weeks.map(w => `<a href="#/training/${w.start}" class="${w.start === from ? 'on' : ''}" title="${fmt(w.start, { day: 'numeric', month: 'short' })}: ${w.n} sessions, ${w.min} min" aria-label="${fmt(w.start, { day: 'numeric', month: 'short' })}: ${w.n} sessions, ${w.min} min"><i style="height:${w.min / top * 100}%"></i></a>`).join('')}</div>
          <div class="wlabels four">${weeks.map(w => `<span>${fmt(w.start, { day: 'numeric', month: 'short' })}<br><b>${w.n}</b> × · ${w.min}′</span>`).join('')}</div></section>
        <section class="card"><h2>Training plan</h2><p class="hint">${plan ? `<b>${esc(plan.name)}</b> puts your sessions on the calendar every week.` : 'No plan in use. Lay out your training week once and it repeats by itself.'}</p><a class="btn ghost" href="#/training/plans">${plan ? 'Open plans' : 'Make a training plan'}</a></section>
      </aside>
    </div>`;
}

const langSwitch = () => `<div class="lang" role="group" aria-label="Language">${[['en', 'English'], ['es', 'Español']].map(([v, l]) => `<button type="button" data-act="lang" data-v="${v}" class="${LANG === v ? 'on' : ''}" aria-pressed="${LANG === v}">${l}</button>`).join('')}</div>`;
const accountCard = () => `<section class="card"><h2>You</h2><div class="stack">${langSwitch()}<button class="btn ghost" data-act="profile">My profile</button><button class="btn ghost" data-act="password">Change password</button><button class="btn ghost" data-act="logout">Sign out</button></div></section>`;

// ---------- more (phone) ----------
function drawMore() {
  const link = (v, label, sub) => `<a class="rt" href="#/${v}">${icon(v)}<span class="rt-main"><b>${label}</b><small>${sub}</small></span></a>`;
  return `<header class="top"><div><p class="eyebrow">Everything else</p><h1>More</h1></div></header>
    <div class="col-main lib"><div class="rts">
      ${link('month', 'Month', 'The whole month at a glance')}
      ${link('routine', 'Routine and habits', 'What repeats every week, your daily ticks, your account')}
      ${link('insights', 'Insights', 'How the last 30 days went')}
    </div>${accountCard()}</div>`;
}

// ---------- routine, habits, account ----------
function drawRoutine() {
  const groups = Object.keys(KINDS).map(k => [k, S.routines.filter(r => r.kind === k)]).filter(([, rs]) => rs.length);
  const row = r => {
    const on = new Set(r.weekdays.split(',').map(Number));
    return `<button class="rt k-${r.kind} ${r.active ? '' : 'paused'}" data-act="edit-routine" data-id="${r.id}">
      <span class="rt-days" aria-label="${[...on].map(d => WD[d - 1]).join(', ')}">${WD.map((w, i) => `<i class="${on.has(i + 1) ? 'on' : ''}">${w[0]}</i>`).join('')}</span>
      <span class="rt-main"><b>${esc(r.title)}</b><small>${[r.start && (r.start + (r.end ? '–' + r.end : '')), r.kind === 'meal' && cap(r.slot || ''), meta(r), r.active ? '' : 'Paused'].filter(Boolean).map(esc).join(' · ')}</small></span></button>`;
  };
  return `<header class="top"><div><p class="eyebrow">Repeats every week</p><h1>Routine</h1></div></header>
    <div class="cols">
      <div class="col-main">
        ${groups.length ? groups.map(([k, rs]) => `<h2 class="sec">${KINDS[k]}${k === 'training' ? '' : 's'}</h2><div class="rts">${rs.map(row).join('')}</div>`).join('')
      : `<div class="empty"><b>No routine yet.</b><span>Put your fixed week here once: gym days, meals, anything that repeats. It fills your calendar by itself.</span></div>`}
        <button class="btn" data-act="new">${icon('plus')} Add to routine</button>
      </div>
      <aside class="col-side">
        <section class="card"><h2>Habits</h2>
          ${S.habits.length ? `<div class="rts">${S.habits.map(h => `<button class="rt" data-act="edit-habit" data-id="${h.id}"><span class="habit-dot">${esc(h.emoji || '•')}</span><span class="rt-main"><b>${esc(h.name)}</b></span></button>`).join('')}</div>` : `<p class="hint">Daily ticks: water, reading, stretching, sleep before midnight.</p>`}
          <button class="btn ghost" data-act="new-habit">${icon('plus')} Add a habit</button></section>
        ${accountCard()}
      </aside>
    </div>`;
}

// ---------- insights ----------
function drawInsights() {
  const st = S.stats, t = today(), byDate = Object.fromEntries(st.days.map(d => [d.date, d]));
  const dates = Array.from({ length: 30 }, (_, i) => addDays(st.from, i));
  const last7 = dates.slice(-7).map(d => byDate[d]).filter(Boolean);
  const sum = (xs, k) => xs.reduce((a, x) => a + (x[k] || 0), 0);
  const total7 = sum(last7, 'total'), done7 = sum(last7, 'done');
  const logs7 = st.logs.filter(l => l.date >= dates[23]);
  const avg = (xs, k) => { const v = xs.map(x => x[k]).filter(x => x != null); return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null; };
  const sleep = avg(logs7, 'sleep'), best = st.habits.reduce((a, h) => Math.max(a, h.streak), 0);
  const fed = last7.filter(d => d.kcal > 0);
  const tile = (label, value, sub) => `<div class="tile"><span>${label}</span><b>${value}</b><small>${sub}</small></div>`;

  const bars = dates.map(d => {
    const x = byDate[d], pct = x && x.total ? Math.round(x.done / x.total * 100) : 0;
    return `<div class="bar ${d === t ? 'now' : ''}" title="${fmt(d, { weekday: 'short', day: 'numeric', month: 'short' })}: ${x ? `${x.done} of ${x.total} done` : 'nothing planned'}"><i style="height:${x && x.total ? Math.max(pct, 4) : 0}%" class="${x && x.total && !pct ? 'zero' : ''}"></i></div>`;
  }).join('');

  const weights = st.logs.filter(l => l.weight != null);
  let weight = `<p class="hint">Log your weight on at least two days to see the line.</p>`;
  if (weights.length > 1) {
    const vs = weights.map(w => w.weight), lo = Math.min(...vs), hi = Math.max(...vs), span = hi - lo || 1;
    const x = d => (parse(d) - parse(st.from)) / 864e5 / 29 * 300, y = v => 70 - (v - lo) / span * 60;
    weight = `<svg class="spark" viewBox="-6 0 312 80" preserveAspectRatio="none" role="img" aria-label="Weight from ${vs[0]} to ${vs.at(-1)} kg"><polyline points="${weights.map(w => `${x(w.date).toFixed(1)},${y(w.weight).toFixed(1)}`).join(' ')}"/></svg>
      <div class="axis"><span>${vs[0]} kg · ${fmt(weights[0].date, { day: 'numeric', month: 'short' })}</span><span>${vs.at(-1)} kg · ${fmt(weights.at(-1).date, { day: 'numeric', month: 'short' })}</span></div>`;
  }

  const days14 = dates.slice(-14);
  const habits = st.habits.length ? `<div class="hgrid">${st.habits.map(h => {
    const on = new Set(h.dates);
    return `<div class="hrow"><span>${esc(h.emoji)} ${esc(h.name)}</span><div>${days14.map(d => `<i class="${on.has(d) ? 'on' : ''}" title="${fmt(d, { day: 'numeric', month: 'short' })}${on.has(d) ? ': done' : ''}"></i>`).join('')}</div><b>${h.streak}<small> day streak</small></b></div>`;
  }).join('')}</div>` : `<p class="hint">No habits yet. <a href="#/routine">Add one</a>.</p>`;

  return `<header class="top"><div><p class="eyebrow">Last 30 days</p><h1>Insights</h1></div></header>
    <div class="tiles">
      ${tile('Done, last 7 days', total7 ? Math.round(done7 / total7 * 100) + '%' : '–', `${done7} of ${total7} planned`)}
      ${tile('Training, last 7 days', sum(last7, 'train_n'), `${sum(last7, 'train_min')} minutes`)}
      ${tile('Sleep, last 7 days', sleep == null ? '–' : sleep.toFixed(1) + ' h', sleep == null ? 'not logged' : 'average per night')}
      ${tile('Food, last 7 days', fed.length ? Math.round(sum(fed, 'kcal') / fed.length) : '–', fed.length ? `kcal a day · ${Math.round(sum(fed, 'protein') / fed.length)} g protein` : 'no meals ticked')}
      ${tile('Best habit streak', best, best === 1 ? 'day' : 'days')}
    </div>
    <section class="card"><h2>Share of the plan done, per day</h2><div class="bars">${bars}</div><div class="axis"><span>${fmt(dates[0], { day: 'numeric', month: 'short' })}</span><span>Today</span></div></section>
    <div class="cols even"><section class="card"><h2>Habits, last 14 days</h2>${habits}</section><section class="card"><h2>Weight</h2>${weight}</section></div>`;
}

// ---------- sheet (add and edit) ----------
const chips = (name, options, value, type = 'radio') => `<div class="chips">${options.map(([v, label]) =>
  `<label><input type="${type}" name="${name}" value="${v}" ${(Array.isArray(value) ? value.includes(v) : value === v) ? 'checked' : ''}><span>${label}</span></label>`).join('')}</div>`;

function drawSheet() {
  const f = S.form;
  if (!f) { $('#sheet').innerHTML = ''; document.body.classList.remove('sheet-open'); return; }
  let title, fields;
  if (f.mode === 'habit') {
    title = f.id ? 'Edit habit' : 'New habit';
    fields = `<div class="row2 narrow"><label>Icon<input name="emoji" maxlength="4" value="${esc(f.emoji || '')}" placeholder="💧"></label><label>Name<input name="name" required maxlength="60" value="${esc(f.name || '')}" placeholder="Drink 2 litres of water"></label></div>`;
  } else if (f.mode === 'pick') {
    const food = f.lib === 'food', all = food ? S.foods : S.workouts;
    const list = food && f.slot ? [...all.filter(x => x.slot === f.slot), ...all.filter(x => x.slot !== f.slot)] : all;
    title = f.plan ? `Add to the plan · ${WD[f.weekday - 1]}` : food ? `Add a meal · ${relDay(f.date)}` : `Add a training · ${fmt(f.date, { weekday: 'short', day: 'numeric', month: 'short' })}`;
    fields = `
      ${food ? `<fieldset><legend>Meal</legend>${chips('slot', SLOTS.map(s => [s, cap(s)]), f.slot)}</fieldset>` : `<label>Starts (optional)<input name="start" type="time" value="${esc(f.start || '')}"></label>`}
      ${food && !f.plan ? `<fieldset><legend>Portions</legend>${chips('servings', [['0.5', '½'], ['1', '1'], ['1.5', '1½'], ['2', '2']], f.servings)}</fieldset>
        <label class="check"><input type="checkbox" name="eaten" ${f.eaten ? 'checked' : ''}><span>Already eaten (counts towards today)</span></label>` : ''}
      ${list.length ? `<label class="sr" for="filter">Search</label><input id="filter" data-filter type="search" autocomplete="off" placeholder="Search your ${food ? 'meal options' : 'workouts'}…">
        <div class="picks">${list.map(x => libRow(f.lib, x, 'pick-one')).join('')}</div>`
        : `<div class="empty"><b>Your ${food ? 'meal options are' : 'workout list is'} empty.</b><span>Start from a ready-made set and change it later.</span><button type="button" class="btn" data-act="starter" data-lib="${f.lib}">${food ? 'Add the starter meals' : 'Add the starter workouts'}</button></div>`}`;
  } else if (f.mode === 'swap') {
    title = 'Swap this meal';
    fields = `<p class="hint">${f.kcal ? `Each option comes with the amount that keeps the calories of this meal (${f.kcal} kcal).` : 'Pick the meal to eat instead.'}</p>
      ${f.plan_id ? `<label class="check"><input type="checkbox" name="always" ${f.always ? 'checked' : ''}><span>Change it in my plan too, every week</span></label>` : ''}
      ${f.alts.length ? `<label class="sr" for="filter">Search</label><input id="filter" data-filter type="search" autocomplete="off" placeholder="Search your meal options…">
        <div class="picks">${f.alts.map(x => `<button type="button" class="rt k-meal" data-act="swap-one" data-id="${x.id}" data-servings="${x.servings}" data-name="${esc(x.name.toLowerCase())}">
          <span class="rt-main"><b>${esc(x.name)}</b><small>${esc([x.servings !== 1 && `×${x.servings}`, macroText(x)].filter(Boolean).join(' · '))}</small>${x.notes ? `<small class="clip wrap">${esc(x.notes)}</small>` : ''}</span></button>`).join('')}</div>`
        : `<div class="empty"><b>No other meal options for this time of day.</b><span>Add the starter meals and come back.</span><button type="button" class="btn" data-act="starter" data-lib="food">Add the starter meals</button></div>`}`;
  } else if (f.mode === 'shop') {
    title = 'Shopping list';
    fields = `<p class="hint">What the meals planned and not eaten yet need, added up.</p><p class="eyebrow">${fmt(f.from, { weekday: 'short', day: 'numeric', month: 'short' })} – ${fmt(f.to, { weekday: 'short', day: 'numeric', month: 'short' })}</p>
      ${f.items.length ? `<ul class="shop">${f.items.map(i => `<li class="clip wrap">${esc(i.text)}</li>`).join('')}</ul><button type="button" class="btn" data-act="shop-copy">Copy the list</button>`
        : `<div class="empty"><b>Nothing to buy.</b><span>Put a meal plan in use, or plan meals for the week, and the list fills in.</span></div>`}`;
  } else if (f.mode === 'lib') {
    const food = f.lib === 'food', num = (name, label, max) => `<label>${label}<input name="${name}" type="number" inputmode="numeric" min="0" max="${max}" value="${f[name] ?? ''}"></label>`;
    title = (f.id ? 'Edit ' : 'New ') + (food ? 'meal option' : 'workout');
    fields = food ? `
      <label>Name<input name="name" required maxlength="120" value="${esc(f.name || '')}" placeholder="Chicken, rice and salad"></label>
      <fieldset><legend>Usually eaten at</legend>${chips('slot', SLOTS.map(s => [s, cap(s)]), f.slot)}</fieldset>
      <div class="row2">${num('kcal', 'Calories (kcal)', 20000)}${num('protein', 'Protein (g)', 2000)}</div>
      <div class="row2">${num('carbs', 'Carbs (g)', 2000)}${num('fat', 'Fat (g)', 2000)}</div>
      <label>Ingredients and amounts<textarea name="notes" rows="3" maxlength="4000" placeholder="150 g chicken, 80 g rice…">${esc(f.notes || '')}</textarea></label>` : `
      <label>Name<input name="name" required maxlength="120" value="${esc(f.name || '')}" placeholder="Full body A"></label>
      <fieldset><legend>Type</legend>${chips('type', TYPES.map(s => [s, cap(s)]), f.type)}</fieldset>
      <div class="row2">${num('duration', 'Minutes', 1440)}<fieldset><legend>Effort</legend>${chips('intensity', INTENSITY.map(s => [s, cap(s)]), f.intensity)}</fieldset></div>
      <label>Exercises, one per line<textarea name="exercises" rows="6" maxlength="4000" placeholder="Squat 3x8&#10;Bench press 3x8">${esc(f.exercises || '')}</textarea></label>`;
  } else if (f.mode === 'plan') {
    title = f.id ? 'Edit plan' : `New ${f.kind} plan`;
    fields = `<label>Name<input name="name" required maxlength="120" value="${esc(f.name || '')}" placeholder="${f.kind === 'meal' ? 'Normal week' : '3 days full body'}"></label>
      ${f.id ? '' : `<p class="hint">After saving, add ${f.kind === 'meal' ? 'meals' : 'workouts'} to each day with the + buttons.</p>`}`;
  } else if (f.mode === 'targets') {
    const num = (name, label, max, step = 1) => `<label>${label}<input name="${name}" type="number" inputmode="decimal" min="0" max="${max}" step="${step}" value="${f[name] ?? ''}"></label>`;
    title = 'Daily food target';
    fields = `<div class="row2">${num('kcal', 'Calories (kcal)', 20000)}${num('protein', 'Protein (g)', 2000)}</div>
      <div class="row2">${num('carbs', 'Carbs (g)', 2000)}${num('fat', 'Fat (g)', 2000)}</div>
      <details class="calc" ${f.open ? 'open' : ''}><summary>Work it out for me</summary><div class="calc-body">
        <fieldset><legend>Sex</legend>${chips('sex', [['m', 'Male'], ['f', 'Female']], f.sex)}</fieldset>
        <div class="row3">${num('age', 'Age', 120)}${num('height', 'Height (cm)', 250)}${num('weight', 'Weight (kg)', 400, 0.1)}</div>
        <fieldset><legend>How active you are now</legend>${chips('activity', ACTIVITY, String(f.activity ?? ''))}</fieldset>
        <fieldset><legend>Goal</legend>${chips('goal', GOALS, f.goal)}</fieldset>
        <button type="button" class="btn" data-act="estimate">Fill in an estimate</button>
        <p class="hint">A rough estimate (Mifflin-St Jeor formula), not medical advice. Check it after two weeks against how your weight moves.</p></div></details>`;
  } else if (f.mode === 'profile') {
    const num = (name, label, max, step = 1) => `<label>${label}<input name="${name}" type="number" inputmode="decimal" min="0" max="${max}" step="${step}" value="${f[name] ?? ''}"></label>`;
    title = 'My profile';
    fields = `<p class="hint">The app and your agent use this to pick meals, plans and training that fit you. Fill in what you want.</p>
      <fieldset><legend>Goal</legend>${chips('goal', GOALS, f.goal)}</fieldset>
      <fieldset><legend>Sex</legend>${chips('sex', [['m', 'Male'], ['f', 'Female']], f.sex)}</fieldset>
      <div class="row3">${num('age', 'Age', 120)}${num('height', 'Height (cm)', 250)}${num('weight', 'Weight (kg)', 400, 0.1)}</div>
      <fieldset><legend>How active you are now</legend>${chips('activity', ACTIVITY, String(f.activity ?? ''))}</fieldset>
      <fieldset><legend>Days a week you can train</legend>${chips('train_days', ['2', '3', '4', '5', '6'].map(n => [n, n]), String(f.train_days ?? ''))}</fieldset>
      <fieldset><legend>Where you train</legend>${chips('place', [['gym', 'Gym'], ['home', 'At home']], f.place)}</fieldset>
      <label>Equipment you have at home<input name="equipment" maxlength="1000" value="${esc(f.equipment || '')}" placeholder="Roman chair, pull-up bar, dumbbells…"></label>
      <fieldset><legend>Diet</legend>${chips('diet', [['any', 'I eat everything'], ['pescatarian', 'Fish, no meat'], ['vegetarian', 'Vegetarian']], f.diet)}</fieldset>
      <label>Foods you do not eat<input name="avoid" maxlength="1000" value="${esc(f.avoid || '')}" placeholder="Mushrooms, shellfish…"></label>
      <label>Anything a plan should respect<textarea name="notes" rows="3" maxlength="1000" placeholder="Injuries, work hours, days you cannot train…">${esc(f.notes || '')}</textarea></label>`;
  } else if (f.mode === 'password') {
    title = 'Change password';
    fields = `<label>Current password<input name="current" type="password" required autocomplete="current-password"></label><label>New password (10 characters or more)<input name="new" type="password" required minlength="10" autocomplete="new-password"></label>`;
  } else {
    const r = f.mode === 'routine';
    title = (f.id ? 'Edit ' : 'New ') + (r ? 'routine item' : KINDS[f.kind].toLowerCase());
    fields = `
      <fieldset><legend class="sr">Type</legend>${chips('kind', Object.entries(KINDS), f.kind)}</fieldset>
      <label>${f.kind === 'meal' ? 'What will you eat?' : f.kind === 'training' ? 'Session' : 'Title'}<input name="title" required maxlength="200" value="${esc(f.title || '')}" placeholder="${{ task: 'Call the dentist', event: 'Dinner with Ana', meal: 'Chicken, rice and salad', training: 'Gym: legs' }[f.kind]}"></label>
      ${r ? `<fieldset><legend>Days</legend>${chips('weekdays', WD.map((w, i) => [i + 1, w]), f.weekdays || [], 'checkbox')}</fieldset>`
        : `<label>Day<input name="date" type="date" required value="${esc(f.date)}"></label>`}
      <div class="row2"><label>Starts<input name="start" type="time" value="${esc(f.start || '')}"></label><label>Ends<input name="end" type="time" value="${esc(f.end || '')}"></label></div>
      ${f.kind === 'meal' ? `<fieldset><legend>Meal</legend>${chips('slot', SLOTS.map(s => [s, cap(s)]), f.slot)}</fieldset>
        <div class="row2"><label>Calories (kcal)<input name="kcal" type="number" inputmode="numeric" min="0" max="20000" value="${f.kcal ?? ''}"></label><label>Protein (g)<input name="protein" type="number" inputmode="numeric" min="0" max="2000" value="${f.protein ?? ''}"></label></div>
        <div class="row2"><label>Carbs (g)<input name="carbs" type="number" inputmode="numeric" min="0" max="2000" value="${f.carbs ?? ''}"></label><label>Fat (g)<input name="fat" type="number" inputmode="numeric" min="0" max="2000" value="${f.fat ?? ''}"></label></div>` : ''}
      ${f.kind === 'training' ? `<div class="row2"><label>Minutes<input name="duration" type="number" inputmode="numeric" min="0" max="1440" value="${f.duration ?? ''}"></label><fieldset><legend>Effort</legend>${chips('intensity', INTENSITY.map(s => [s, cap(s)]), f.intensity)}</fieldset></div>` : ''}
      ${f.kind === 'task' && !r ? `<label class="check"><input type="checkbox" name="priority" ${f.priority ? 'checked' : ''}><span>Priority: this one has to happen</span></label>` : ''}
      ${r && f.id ? `<label class="check"><input type="checkbox" name="active" ${f.active ? 'checked' : ''}><span>Active (untick to pause it)</span></label>` : ''}
      <label>Notes<textarea name="notes" rows="3" maxlength="4000" placeholder="${f.kind === 'training' ? 'Exercises, sets, how it felt…' : f.kind === 'meal' ? 'Ingredients, recipe…' : ''}">${esc(f.notes || '')}</textarea></label>
      ${f.last ? `<div class="last"><b>Last time · ${fmt(f.last.date, { weekday: 'short', day: 'numeric', month: 'short' })}</b><span>${esc(f.last.notes || 'No notes')}</span></div>` : ''}
      ${f.id && !r && f.kind === 'meal' && !f.done ? `<button type="button" class="btn ghost" data-act="swap">Swap for another meal</button>` : ''}
      ${!f.id && !r && (f.kind === 'meal' || f.kind === 'training') ? `<label class="check"><input type="checkbox" name="keep" ${f.keep ? 'checked' : ''}><span>Also save it to my ${f.kind === 'meal' ? 'meal options' : 'workouts'}</span></label>` : ''}
      ${f.routine_id && !r ? `<p class="hint">This comes from your weekly routine. Changes here affect only this day.</p>` : ''}
      ${f.plan_id && !r ? `<p class="hint">This comes from your ${f.kind} plan. Changes here affect only this day.</p>` : ''}`;
  }
  $('#sheet').innerHTML = `<div class="scrim" data-act="close"></div>
    <form class="sheet" data-form="sheet" role="dialog" aria-modal="true" aria-label="${title}">
      <header><h2>${title}</h2><button type="button" class="x" data-act="close" aria-label="Close">${icon('close')}</button></header>
      <div class="sheet-body">${fields}</div>
      <footer>${f.id && f.mode !== 'password' ? `<button type="button" class="btn danger" data-act="delete">Delete</button>` : ''}<span></span><button type="button" class="btn ghost" data-act="close">Cancel</button>${['swap', 'shop'].includes(f.mode) ? '' : f.mode !== 'pick' ? `<button class="btn primary">Save</button>` : f.plan ? '' : `<button type="button" class="btn" data-act="pick-custom">Something else</button>`}</footer>
    </form>`;
  document.body.classList.add('sheet-open');
  localize($('#sheet'));
}

function readForm() {
  const f = S.form, fd = new FormData($('#sheet form'));
  for (const k of ['title', 'date', 'start', 'end', 'notes', 'kcal', 'protein', 'carbs', 'fat', 'duration', 'name', 'emoji', 'exercises', 'age', 'height', 'weight', 'avoid', 'equipment']) if (fd.has(k)) f[k] = fd.get(k);
  for (const k of ['type', 'servings', 'sex', 'activity', 'goal', 'train_days', 'place', 'diet']) if ($(`#sheet [name=${k}]`)) f[k] = fd.get(k) || '';
  if ($('#sheet [name=eaten]')) f.eaten = fd.has('eaten');
  if ($('#sheet [name=keep]')) f.keep = fd.has('keep');
  if ($('#sheet [name=always]')) f.always = fd.has('always');
  if ($('#sheet details.calc')) f.open = $('#sheet details.calc').open;
  if (fd.has('kind')) f.kind = fd.get('kind');
  if ($('#sheet [name=slot]')) f.slot = fd.get('slot') || '';
  if ($('#sheet [name=intensity]')) f.intensity = fd.get('intensity') || '';
  if ($('#sheet [name=weekdays]')) f.weekdays = fd.getAll('weekdays').map(Number);
  if ($('#sheet [name=priority]')) f.priority = fd.has('priority') ? 1 : 0;
  if ($('#sheet [name=active]')) f.active = fd.has('active') ? 1 : 0;
  return fd;
}

function openSheet(form) {
  S.form = form; drawSheet();
  const first = $('#sheet input:not([type=radio]):not([type=checkbox])');
  if (first && !form.id && !['pick', 'swap', 'shop', 'targets', 'profile'].includes(form.mode)) first.focus();
}

async function saveSheet() {
  const fd = readForm(), f = S.form;
  if (f.mode === 'password') {
    await api('POST', '/password', { current: fd.get('current'), new: fd.get('new') });
    toast('Password changed');
  } else if (f.mode === 'habit') {
    await api(f.id ? 'PATCH' : 'POST', '/habits' + (f.id ? '/' + f.id : ''), { name: f.name, emoji: f.emoji });
  } else if (f.mode === 'pick') {
    return;
  } else if (f.mode === 'lib') {
    const food = f.lib === 'food';
    const body = food ? { name: f.name, slot: f.slot || '', kcal: f.kcal ?? '', protein: f.protein ?? '', carbs: f.carbs ?? '', fat: f.fat ?? '', notes: f.notes || '' }
      : { name: f.name, type: f.type || '', duration: f.duration ?? '', intensity: f.intensity || '', exercises: f.exercises || '' };
    await api(f.id ? 'PATCH' : 'POST', (food ? '/foods' : '/workouts') + (f.id ? '/' + f.id : ''), body);
  } else if (f.mode === 'plan') {
    await api(f.id ? 'PATCH' : 'POST', '/plans' + (f.id ? '/' + f.id : ''), f.id ? { name: f.name } : { kind: f.kind, name: f.name });
  } else if (f.mode === 'profile') {
    await api('PUT', '/profile', Object.fromEntries(['goal', 'sex', 'age', 'height', 'weight', 'activity', 'train_days', 'place', 'equipment', 'diet', 'avoid', 'notes'].map(k => [k, f[k] ?? ''])));
    toast('Profile saved');
  } else if (f.mode === 'targets') {
    await api('PUT', '/targets', { kcal: f.kcal ?? '', protein: f.protein ?? '', carbs: f.carbs ?? '', fat: f.fat ?? '' });
    toast('Target saved');
  } else {
    const meal = f.kind === 'meal', tr = f.kind === 'training';
    const body = {
      kind: f.kind, title: f.title, start: f.start || '', end: f.end || '', notes: f.notes || '',
      slot: meal ? f.slot || '' : '', kcal: meal ? f.kcal ?? '' : '', protein: meal ? f.protein ?? '' : '',
      carbs: meal ? f.carbs ?? '' : '', fat: meal ? f.fat ?? '' : '',
      duration: tr ? f.duration ?? '' : '', intensity: tr ? f.intensity || '' : '',
    };
    if (f.mode === 'routine') {
      if (!f.weekdays || !f.weekdays.length) throw new Error('Pick at least one day');
      body.weekdays = f.weekdays;
      if (f.id) body.active = !!f.active;
      await api(f.id ? 'PATCH' : 'POST', '/routines' + (f.id ? '/' + f.id : ''), body);
    } else {
      body.date = f.date; body.priority = f.kind === 'task' ? f.priority || 0 : 0;
      if (!f.id && f.done) body.done = true;
      if (!f.id && f.keep && meal) await api('POST', '/foods', { name: f.title, slot: body.slot, kcal: body.kcal, protein: body.protein, carbs: body.carbs, fat: body.fat, notes: body.notes });
      if (!f.id && f.keep && tr) {
        const w = await api('POST', '/workouts', { name: f.title, duration: body.duration, intensity: body.intensity, exercises: body.notes });
        Object.assign(body, { workout_id: w.id });
      }
      await api(f.id ? 'PATCH' : 'POST', '/entries' + (f.id ? '/' + f.id : ''), body);
    }
  }
  S.form = null; drawSheet(); await refresh();
}

// ---------- actions ----------
async function saveLog(patch) {
  const d = S.date;
  const row = await api('PUT', `/days/${d}`, patch);
  S.data.days = S.data.days.filter(x => x.date !== d).concat(row);
}

const actions = {
  prev: () => go('day', addDays(S.date, -1)),
  next: () => go('day', addDays(S.date, 1)),
  close: () => { S.form = null; drawSheet(); },
  new: el => {
    if (S.view === 'routine') return openSheet({ mode: 'routine', kind: 'training', weekdays: [] });
    if (S.view === 'food' || S.view === 'training') {
      const food = S.view === 'food', lib = food ? 'food' : 'workout';
      if (S.sub === 'plans') return openSheet({ mode: 'plan', kind: food ? 'meal' : 'training' });
      if (S.sub) return openSheet({ mode: 'lib', lib });
      const t = today(), inWeek = t >= monday(S.date) && t <= addDays(monday(S.date), 6);
      return actions.pick({ dataset: { lib, date: food || !inWeek ? S.date : t } });
    }
    openSheet({ mode: 'entry', kind: 'task', date: el.dataset.date || (S.view === 'day' ? S.date : today()) });
  },
  edit: async el => {
    const e = S.data.entries.find(x => x.id === +el.dataset.id);
    if (!e) return;
    openSheet({ mode: 'entry', ...e });
    if (e.kind !== 'training' || !e.workout_id) return;
    const last = await api('GET', `/workouts/${e.workout_id}/last?before=${e.date}`);
    if (last && S.form && S.form.id === e.id) { readForm(); S.form.last = last; drawSheet(); }
  },
  pick: el => {
    const ds = el.dataset, date = ds.date || S.date;
    openSheet({ mode: 'pick', lib: ds.lib, date, slot: ds.slot || '', plan: +ds.plan || 0, weekday: +ds.weekday || 0, servings: '1', eaten: ds.lib === 'food' && date <= today() });
  },
  'pick-one': async el => {
    readForm();
    const f = S.form, id = +el.dataset.id, food = f.lib === 'food', key = food ? 'food_id' : 'workout_id';
    if (f.plan) {
      const body = { weekday: f.weekday, [key]: id };
      if (food) {
        body.slot = f.slot || (S.foods.find(x => x.id === id) || {}).slot;
        if (!body.slot) throw new Error('Pick breakfast, lunch, snack or dinner first');
      } else if (f.start) body.start = f.start;
      await api('POST', `/plans/${f.plan}/items`, body);
    } else {
      const body = { date: f.date, [key]: id };
      if (food) { if (f.slot) body.slot = f.slot; body.servings = f.servings || 1; body.done = !!f.eaten; } else if (f.start) body.start = f.start;
      await api('POST', '/entries', body);
    }
    S.form = null; drawSheet(); await refresh();
  },
  swap: async () => {
    const e = S.form, alts = await api('GET', `/entries/${e.id}/alternatives`);
    openSheet({ mode: 'swap', entry: e.id, kcal: e.kcal, plan_id: e.plan_id, alts });
  },
  'swap-one': async el => {
    readForm();
    const f = S.form;
    await api('POST', `/entries/${f.entry}/swap`, { food_id: +el.dataset.id, servings: +el.dataset.servings, always: !!f.always });
    S.form = null; drawSheet(); toast(f.always ? 'Meal swapped, in your plan too' : 'Meal swapped'); await refresh();
  },
  shop: async () => openSheet({ mode: 'shop', ...(await api('GET', '/shopping?days=7')) }),
  'shop-copy': async () => { await navigator.clipboard.writeText(S.form.items.map(i => i.text).join('\n')); toast('List copied'); },
  'plan-fit': async el => { const r = await api('POST', `/plans/${el.dataset.id}/fit`, {}); toast(`Amounts fitted: about ${r.average_kcal} kcal a day`); await refresh(); },
  'pick-custom': () => { readForm(); const f = S.form, food = f.lib === 'food'; openSheet({ mode: 'entry', kind: food ? 'meal' : 'training', date: f.date, slot: f.slot, start: f.start, done: food && f.eaten ? 1 : 0 }); },
  starter: async el => {
    const lib = el.dataset.lib, path = lib === 'food' ? 'foods' : 'workouts';
    const r = await api('POST', `/${path}/starter`);
    S[path] = await api('GET', '/' + path);
    toast(`Added ${r.added} ${lib === 'food' ? 'meals' : 'workouts'}`);
    if (S.form) { readForm(); drawSheet(); } else draw();
  },
  'edit-lib': el => { const lib = el.dataset.lib, x = (lib === 'food' ? S.foods : S.workouts).find(x => x.id === +el.dataset.id); if (x) openSheet({ mode: 'lib', lib, ...x }); },
  'edit-plan': el => { const p = S.plans.find(x => x.id === +el.dataset.id); if (p) openSheet({ mode: 'plan', id: p.id, kind: p.kind, name: p.name }); },
  'plan-use': async el => { await api('PATCH', `/plans/${el.dataset.id}`, { active: el.dataset.on === '1' }); toast(el.dataset.on === '1' ? 'Plan in use: your calendar is filled from today' : 'Plan stopped'); await refresh(); },
  'plan-unitem': async el => { await api('DELETE', `/plan-items/${el.dataset.id}`); await refresh(); },
  targets: async () => {
    const p = await api('GET', '/profile');
    openSheet({ mode: 'targets', sex: p.sex, age: p.age, height: p.height, weight: p.weight, activity: p.activity, goal: p.goal, ...(S.data && S.data.targets || {}) });
  },
  profile: async () => openSheet({ mode: 'profile', ...(await api('GET', '/profile')) }),
  lang: async el => {
    setLang(el.dataset.v);
    if (S.signedIn) { await api('PUT', '/prefs', { lang: LANG }); await refresh(); if (S.form) drawSheet(); } else drawLogin();
  },
  'cat-add': async el => {
    const use = el.dataset.use === '1';
    await api('POST', `/catalog/${el.dataset.key}`, { use });
    toast(use ? 'Plan in use: your calendar is filled from today' : 'Added to your plans');
    await refresh(); window.scrollTo({ top: 0, behavior: 'smooth' });
  },
  estimate: () => {
    readForm();
    const f = S.form, age = +f.age, h = +f.height, kg = +f.weight, shift = { lose: -0.15, maintain: 0, gain: 0.1 }[f.goal];
    if (!f.sex || !age || !h || !kg || !f.activity || shift == null) throw new Error('Fill in sex, age, height, weight, how active you are and your goal');
    const base = 10 * kg + 6.25 * h - 5 * age + (f.sex === 'm' ? 5 : -161);
    const kcal = Math.round(base * +f.activity * (1 + shift) / 10) * 10;
    const protein = Math.round(kg * (shift < 0 ? 2 : 1.8)), fat = Math.round(kcal * 0.27 / 9);
    Object.assign(f, { kcal, protein, fat, carbs: Math.max(0, Math.round((kcal - protein * 4 - fat * 9) / 4)), open: true });
    api('PUT', '/profile', { sex: f.sex, age: f.age, height: f.height, weight: f.weight, activity: f.activity, goal: f.goal }).catch(() => {});
    drawSheet();
  },
  'edit-routine': el => { const r = S.routines.find(x => x.id === +el.dataset.id); openSheet({ mode: 'routine', ...r, weekdays: r.weekdays.split(',').map(Number) }); },
  'new-habit': () => openSheet({ mode: 'habit' }),
  'edit-habit': el => openSheet({ mode: 'habit', ...S.habits.find(x => x.id === +el.dataset.id) }),
  password: () => openSheet({ mode: 'password' }),
  logout: async () => { await api('POST', '/logout'); S.signedIn = false; drawLogin(); },
  toggle: async el => {
    const e = S.data.entries.find(x => x.id === +el.dataset.id);
    e.done = e.done ? 0 : 1; draw();
    try { await api('PATCH', `/entries/${e.id}`, { done: !!e.done }); } catch (err) { toast(err.message, true); refresh(); }
  },
  habit: async el => {
    const id = +el.dataset.id, d = S.date, was = S.data.habit_log.some(l => l.habit_id === id && l.date === d);
    S.data.habit_log = was ? S.data.habit_log.filter(l => !(l.habit_id === id && l.date === d)) : S.data.habit_log.concat({ habit_id: id, date: d });
    draw();
    try { await api('POST', `/habits/${id}/toggle`, { date: d, on: !was }); } catch (err) { toast(err.message, true); refresh(); }
  },
  mood: async el => { const cur = (S.data.days.find(x => x.date === S.date) || {}).mood; await saveLog({ mood: cur === +el.dataset.v ? null : +el.dataset.v }); draw(); },
  water: async el => { const cur = (S.data.days.find(x => x.date === S.date) || {}).water || 0; await saveLog({ water: Math.max(0, Math.min(40, cur + +el.dataset.v)) }); draw(); },
  carry: async () => { const r = await api('POST', '/carry', {}); toast(`Moved ${r.moved} ${r.moved === 1 ? 'task' : 'tasks'} to today`); refresh(); },
  delete: async () => {
    const f = S.form, what = { routine: 'routines', habit: 'habits', plan: 'plans', lib: f.lib === 'food' ? 'foods' : 'workouts' }[f.mode] || 'entries';
    const ask = { habit: 'Delete this habit and its history?', routine: 'Delete this routine item? Days already done stay as they are.', plan: 'Delete this plan? Days already done stay as they are.', lib: 'Delete it from your list? It also leaves any plan that uses it.' }[f.mode];
    if (ask && !confirm(tr(ask))) return;
    await api('DELETE', `/${what}/${f.id}`); S.form = null; drawSheet(); refresh();
  },
};

document.addEventListener('click', e => {
  const el = e.target.closest('[data-act]');
  if (!el || !actions[el.dataset.act]) return;
  e.preventDefault();
  Promise.resolve(actions[el.dataset.act](el)).catch(err => err.message !== 'Signed out' && toast(err.message, true));
});

document.addEventListener('submit', e => {
  e.preventDefault();
  const kind = e.target.dataset.form;
  const run = async () => {
    if (kind === 'login') {
      await api('POST', '/login', { password: new FormData(e.target).get('password') });
      await refresh(); syncLang();
    } else if (kind === 'quick') {
      const title = new FormData(e.target).get('title').trim();
      if (!title) return;
      await api('POST', '/entries', { kind: 'task', title, date: S.date });
      await refresh(); $('#quick')?.focus();
    } else if (kind === 'sheet') await saveSheet();
  };
  run().catch(err => { if (kind === 'login') { const m = $('#login-error'); if (m) m.textContent = tr(err.message); } else if (err.message !== 'Signed out') toast(err.message, true); });
});

document.addEventListener('change', e => {
  const el = e.target;
  if (el.closest('#sheet') && el.name === 'kind') { readForm(); drawSheet(); return; }
  if (el.dataset.log) saveLog({ [el.dataset.log]: el.value === '' && el.dataset.log !== 'note' ? null : el.value }).catch(err => toast(err.message, true));
});

document.addEventListener('input', e => {
  if (!e.target.matches('[data-filter]')) return;
  const q = e.target.value.trim().toLowerCase();
  for (const b of document.querySelectorAll('#sheet .picks > *')) b.hidden = !!q && !b.dataset.name.includes(q);
});

document.addEventListener('keydown', e => {
  if (e.key === 'Escape' && S.form) return actions.close();
  if (S.form || !S.signedIn || e.metaKey || e.ctrlKey || e.altKey || /INPUT|TEXTAREA|SELECT/.test(e.target.tagName)) return;
  if (e.key === 'n') { e.preventDefault(); actions.new({ dataset: {} }); }
  if (S.view === 'day' && e.key === 'ArrowLeft') actions.prev();
  if (S.view === 'day' && e.key === 'ArrowRight') actions.next();
  if (e.key === 't') go('day', today());
});

function drawLogin() {
  S.form = null; drawSheet();
  $('#app').innerHTML = `<form class="login" data-form="login">
    <img src="/icon.svg" alt="" width="72" height="72"><h1>Rumbo</h1><p>Your days, food and training in one place.</p>
    <label class="sr" for="pw">Password</label><input id="pw" name="password" type="password" placeholder="Password" autocomplete="current-password" required autofocus>
    <button class="btn primary">Sign in</button><p id="login-error" class="error" role="alert"></p>${langSwitch()}</form>`;
  localize($('#app'));
}

window.addEventListener('hashchange', () => { readRoute(); refresh(); });
document.addEventListener('visibilitychange', () => { if (!document.hidden && S.signedIn && !S.form && !/INPUT|TEXTAREA/.test(document.activeElement?.tagName || '')) refresh(); });
if ('serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js').catch(() => {});
readRoute();
load().then(() => { S.signedIn = true; draw(); syncLang(); }).catch(e => { if (e.message !== 'Signed out') { drawLogin(); $('#login-error').textContent = tr(e.message); } });
