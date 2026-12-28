// ---- Language: English lives in the markup, Russian in data-ru attributes ----
const texts = [...document.querySelectorAll('[data-ru]')].map(el => [el, el.textContent, el.dataset.ru]);
const attrs = [['data-ru-label', 'aria-label'], ['data-ru-alt', 'alt']].flatMap(([from, to]) =>
  [...document.querySelectorAll(`[${from}]`)].map(el => [el, to, el.getAttribute(to), el.getAttribute(from)]));
let lang;
const shotFile = name => `shots/${name}.${lang}.${name === 'tour' ? 'gif' : 'png'}`;
// A GIF cannot be paused, so people who asked for less motion start with a still.
if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
  document.getElementById('scene-shot').dataset.shot = 'osu';
  for (const b of document.querySelectorAll('[data-scene]')) b.setAttribute('aria-pressed', b.dataset.scene === 'osu');
}
function setLang(next) {
  lang = next;
  const ru = lang === 'ru';
  document.documentElement.lang = lang;
  document.title = ru ? 'OST: создайте свой скин для osu!' : 'OST: make your own osu! skin';
  for (const [el, en, r] of texts) el.textContent = ru ? r : en;
  for (const [el, name, en, r] of attrs) el.setAttribute(name, ru ? r : en);
  for (const img of document.querySelectorAll('[data-shot]')) img.src = shotFile(img.dataset.shot);
  for (const b of document.querySelectorAll('[data-lang]')) b.setAttribute('aria-pressed', b.dataset.lang === lang);
}
// Storage can be blocked; the page then simply forgets the choice.
const stored = (() => { try { return localStorage.getItem('ost-lang'); } catch { return null; } })();
setLang(stored === 'ru' || stored === 'en' ? stored : navigator.language.startsWith('ru') ? 'ru' : 'en');
for (const b of document.querySelectorAll('[data-lang]')) b.onclick = () => {
  setLang(b.dataset.lang);
  try { localStorage.setItem('ost-lang', lang); } catch {}
};

const copy = document.getElementById('copy');
copy.onclick = async () => {
  await navigator.clipboard.writeText(document.getElementById('cmd').textContent);
  copy.textContent = lang === 'ru' ? 'Скопировано' : 'Copied';
  setTimeout(() => { copy.textContent = lang === 'ru' ? 'Копировать' : 'Copy'; }, 1500);
};

// ---- The scene: four modes drawn with three skins ----
const canvas = document.getElementById('scene');
const c = canvas.getContext('2d');
const W = 640, H = 440, TAU = Math.PI * 2;
const SKINS = {
  tide: { bg: '#0a1521', lane: '#10202f', line: '#1d3245', fg: '#f8fafc', combo: ['#2dd4bf', '#fb7185', '#facc15'], font: '700 {}px Onest' },
  candy: { bg: '#3a1a35', lane: '#4a2344', line: '#6b3a62', fg: '#ffffff', combo: ['#ff8fc0', '#ffd166', '#8ecbff'], font: '700 {}px Onest' },
  ink: { bg: '#f2ede3', lane: '#e7e0d2', line: '#cfc6b4', fg: '#1f1d1a', combo: ['#1f1d1a', '#d1495b', '#2a6f97'], font: '600 {}px Georgia' },
};
let mode = 'osu', skinName = 'tide', S = SKINS.tide;

const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const smooth = v => { v = clamp(v); return v * v * (3 - 2 * v); };
const mix = (a, b, k) => a + (b - a) * k;
function ring(x, y, r, w, color) { c.beginPath(); c.arc(x, y, r, 0, TAU); c.lineWidth = w; c.strokeStyle = color; c.stroke(); }
function dot(x, y, r, color) { c.beginPath(); c.arc(x, y, r, 0, TAU); c.fillStyle = color; c.fill(); }
function faded(alpha, draw) { if (alpha <= 0) return; c.save(); c.globalAlpha *= Math.min(alpha, 1); draw(); c.restore(); }
function label(text, x, y, size, color) {
  c.font = S.font.replace('{}', size);
  c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillStyle = color; c.fillText(text, x, y + size * .05);
}

/** The body every skin draws in its own way. */
function disc(x, y, r, color, text) {
  if (skinName === 'tide') {
    dot(x, y, r, '#0b1a28');
    faded(.45, () => dot(x, y, r * .92, color));
    dot(x, y, r * .72, color);
    faded(.7, () => { c.beginPath(); c.arc(x, y, r * .6, Math.PI * 1.12, Math.PI * 1.55); c.lineWidth = r * .07; c.lineCap = 'round'; c.strokeStyle = '#fff'; c.stroke(); });
    ring(x, y, r * .95, r * .1, S.fg);
  } else if (skinName === 'candy') {
    dot(x, y, r, S.fg);
    dot(x, y, r * .8, color);
    c.save(); c.beginPath(); c.arc(x, y, r * .8, 0, TAU); c.clip();
    faded(.35, () => { for (let i = -3; i < 4; i++) { c.beginPath(); c.moveTo(x + i * r * .5 - r, y + r); c.lineTo(x + i * r * .5 + r, y - r); c.lineWidth = r * .16; c.strokeStyle = '#fff'; c.stroke(); } });
    c.restore();
  } else {
    dot(x, y, r, S.bg);
    c.save(); c.beginPath(); c.arc(x, y, r * .9, 0, TAU); c.clip();
    for (let i = 0; i < 7; i++) { c.beginPath(); c.moveTo(x - r + i * r * .2, y + r); c.lineTo(x + r, y - r + i * r * .2); c.lineWidth = 1.5; c.strokeStyle = color; c.stroke(); }
    c.restore();
    if (text) dot(x, y, r * .5, S.bg);
    ring(x, y, r * .92, r * .12, color);
  }
  if (text) label(text, x, y, r * .85, skinName === 'ink' ? color : '#fff');
}
/** Hit result: grows a little, then fades. */
function burst(x, y, age, color, r) {
  if (age < 0 || age > .55) return;
  const k = age / .55;
  faded(1 - k, () => { ring(x, y, r * (1 + k * .9), 5 * (1 - k) + 1, color); label('300', x, y, 26 + 6 * smooth(k * 4), color); });
}

const SCENES = {
  osu(t) {
    t %= 5;
    const R = 40, LEAD = 1;
    const notes = [[132, 128, 1], [262, 262, 1.55], [404, 120, 2.1]];
    const from = [512, 236], to = [300, 356], bend = [470, 392], slide = [2.75, 3.75];
    const along = k => [0, 1].map(i => (1 - k) ** 2 * from[i] + 2 * (1 - k) * k * bend[i] + k * k * to[i]);
    const appear = (at, over = .35) => clamp((t - at + LEAD) / over);
    // The slider lies under everything.
    const [a, b] = slide;
    faded(appear(a, .15) * (1 - clamp((t - b) / .15)), () => {
      for (const [w, col] of [[R * 1.94, S.fg], [R * 1.66, S.lane]]) { c.beginPath(); c.moveTo(...from); c.quadraticCurveTo(...bend, ...to); c.lineWidth = w; c.lineCap = 'round'; c.strokeStyle = col; c.stroke(); }
      disc(...to, R * .82, S.combo[1]);
      if (t < a) { disc(...from, R, S.combo[1], '4'); ring(...from, R * (1 + 2.2 * (a - t) / LEAD), 4, S.combo[1]); }
      else { const p = along(clamp((t - a) / (b - a))); ring(...p, R * 1.7, 4, S.fg); disc(...p, R * .9, S.combo[2]); }
    });
    notes.map((n, i) => [n, i]).reverse().forEach(([[x, y, at], i]) => {
      if (t < at) faded(appear(at), () => { disc(x, y, R, S.combo[0], String(i + 1)); ring(x, y, R * (1 + 2.2 * (at - t) / LEAD), 4, S.combo[0]); });
      burst(x, y, t - at, S.combo[0], R);
    });
    burst(...to, t - b, S.combo[1], R);
    // The cursor eases from one hit to the next.
    const stops = [[60, 330, 0], ...notes, [...from, a], [...to, b], [60, 330, 5]];
    const place = q => {
      if (q >= a && q <= b) return along((q - a) / (b - a));
      const i = stops.findIndex((s, j) => j && q <= s[2]);
      const [p, n] = [stops[i - 1], stops[i]], k = smooth((q - p[2]) / (n[2] - p[2]));
      return [mix(p[0], n[0], k), mix(p[1], n[1], k)];
    };
    for (let i = 14; i > 0; i--) if (t - i * .012 > 0) faded(.5 * (1 - i / 15), () => dot(...place(t - i * .012), 11 * (1 - i / 22), S.combo[2]));
    const p = place(clamp(t, .001, 4.999));
    dot(...p, 13, S.fg); dot(...p, 8, S.combo[2]);
  },
  taiko(t) {
    const top = 130, tall = 180, y = top + tall / 2, target = 214, speed = 270, gap = .42;
    c.fillStyle = S.lane; c.fillRect(0, top, W, tall);
    c.fillStyle = S.line; c.fillRect(0, top, W, 3); c.fillRect(0, top + tall - 3, W, 3);
    ring(target, y, 46, 4, S.line);
    const kind = k => [0, 0, 1, 0, 1, 1, 0, 1][((k % 8) + 8) % 8], big = k => k % 8 === 6;
    const now = Math.floor(t / gap), last = t - now * gap;
    for (let k = now + 6; k > now; k--) disc(target + (k * gap - t) * speed, y, big(k) ? 58 : 38, S.combo[kind(k)]);
    burst(target, y, last, S.combo[kind(now)], 46);
    // The drum answers the last hit: centre for one colour, rim for the other.
    c.fillStyle = S.bg; c.fillRect(0, top + 3, 140, tall - 6);
    const lit = 1 - clamp(last / .18), side = now % 2 ? 1 : -1;
    dot(70, y, 56, S.fg); dot(70, y, 50, S.lane);
    faded(lit, () => { c.beginPath(); c.arc(70, y, kind(now) ? 50 : 34, side > 0 ? -Math.PI / 2 : Math.PI / 2, side > 0 ? Math.PI / 2 : Math.PI * 1.5); c.fillStyle = S.combo[kind(now)]; c.fill(); });
    ring(70, y, 34, 4, S.fg);
    c.fillStyle = S.fg; c.fillRect(68, y - 52, 4, 104);
  },
  catch(t) {
    const gap = .62, fall = 1.7, plate = 348;
    const spot = k => W / 2 + 210 * Math.sin(k * 1.9);
    const now = Math.floor(t / gap), k = t / gap - now;
    c.fillStyle = S.lane; c.fillRect(0, 414, W, 26);
    for (let n = now + 4; n > now; n--) {
      const y = plate - 20 - (n * gap - t) / fall * (plate + 60), x = spot(n), col = S.combo[((n % 3) + 3) % 3];
      c.save(); c.translate(x, y - 27); c.rotate(-.5); c.beginPath(); c.ellipse(13, -4, 13, 6, 0, 0, TAU); c.fillStyle = S.fg; c.fill(); c.restore();
      disc(x, y, 27, col);
    }
    const x = mix(spot(now), spot(now + 1), smooth(k * 1.25));
    burst(x, plate - 34, k * gap, S.combo[((now % 3) + 3) % 3], 30);
    c.lineCap = 'round'; c.lineWidth = 9; c.strokeStyle = S.fg;
    c.beginPath(); c.moveTo(x - 30, plate + 10); c.lineTo(x, 392); c.lineTo(x + 30, plate + 10); c.moveTo(x, 392); c.lineTo(x, 412); c.stroke();
    c.beginPath(); c.moveTo(x - 70, plate); c.lineTo(x + 70, plate); c.quadraticCurveTo(x + 58, plate + 20, x + 30, plate + 20); c.lineTo(x - 30, plate + 20); c.quadraticCurveTo(x - 58, plate + 20, x - 70, plate); c.fillStyle = S.combo[0]; c.fill(); c.lineWidth = 4; c.lineJoin = 'round'; c.stroke();
  },
  mania(t) {
    const w = 76, left = (W - w * 4) / 2, line = 344, speed = 310, gap = .27;
    const col = k => [0, 2, 1, 3, 1, 0, 3, 2, 0, 1, 2, 3][((k % 12) + 12) % 12];
    const shade = i => S.combo[i === 0 || i === 3 ? 0 : 1];
    c.fillStyle = S.lane; c.fillRect(left, 0, w * 4, H);
    const now = Math.floor(t / gap);
    const box = (x, y, bw, bh, color, r) => { c.beginPath(); c.roundRect(x, y, bw, bh, r); if (skinName === 'ink') { c.fillStyle = S.bg; c.fill(); c.lineWidth = 4; c.strokeStyle = color; c.stroke(); } else { c.fillStyle = color; c.fill(); if (skinName === 'candy') { c.lineWidth = 4; c.strokeStyle = '#fff'; c.stroke(); } } };
    for (let i = 0; i < 4; i++) {
      let hit = 9; for (let k = now; k > now - 4; k--) if (col(k) === i) { hit = t - k * gap; break; }
      const lit = 1 - clamp(hit / .22);
      faded(lit * .35, () => { c.fillStyle = shade(i); c.fillRect(left + i * w, 60, w, line - 60); });
      c.fillStyle = S.line; c.fillRect(left + i * w - 1, 0, 2, H);
      box(left + i * w + 8, line + 18, w - 16, 62, S.line, 10);
      faded(lit, () => box(left + i * w + 8, line + 18, w - 16, 62, shade(i), 10));
    }
    c.fillStyle = S.line; c.fillRect(left + 4 * w - 1, 0, 2, H);
    for (let k = now + 6; k > now; k--) box(left + col(k) * w + 7, line - (k * gap - t) * speed - 11, w - 14, 22, shade(col(k)), skinName === 'tide' ? 6 : 11);
    c.fillStyle = S.fg; c.fillRect(left, line - 2, w * 4, 4);
    label(String(120 + ((now % 800) + 800) % 800), W / 2, 90, 44, S.fg);
  },
};

function draw(t) {
  const scale = canvas.width / W;
  c.setTransform(scale, 0, 0, scale, 0, 0);
  c.fillStyle = S.bg; c.fillRect(0, 0, W, H);
  SCENES[mode](t);
}
const still = matchMedia('(prefers-reduced-motion: reduce)');
let clock = .9, before = 0, visible = false, running = false;
function frame(now) {
  // A long pause must not become a jump.
  clock += Math.min((now - before) / 1000, .05);
  before = now;
  draw(clock);
  running = visible && !still.matches;
  if (running) requestAnimationFrame(frame);
}
function wake() { if (!running) { running = true; before = performance.now(); requestAnimationFrame(frame); } }
new ResizeObserver(() => {
  canvas.width = Math.round(canvas.clientWidth * Math.min(devicePixelRatio, 2));
  canvas.height = Math.round(canvas.width * H / W);
  draw(clock);
}).observe(canvas);
new IntersectionObserver(([e]) => { visible = e.isIntersecting; if (visible) wake(); }).observe(canvas);
still.addEventListener('change', wake);
document.fonts.ready.then(() => draw(clock));

function choose(name, apply) {
  const all = document.querySelectorAll(`button[data-${name}]`);
  for (const b of all) b.onclick = () => {
    apply(b.dataset[name]);
    for (const o of all) o.setAttribute('aria-pressed', o === b);
    draw(clock);
  };
}
choose('scene', name => {
  const shot = document.getElementById('scene-shot');
  shot.dataset.shot = name;
  shot.src = shotFile(name);
});
choose('mode', m => { mode = m; });
choose('skin', s => { skinName = s; S = SKINS[s]; });
