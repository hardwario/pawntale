// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later
const $ = (selector) => document.querySelector(selector);
const root = document.documentElement;
const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;

// Safari looks at the attribute only when it loads a film, and does not start one that could make a sound.
document.querySelectorAll('video:not(#premiere)').forEach((v) => { v.muted = true; });

// The film at the top. It begins at the moment that the still picture shows, so nobody sees the change.
const film = $('#hero');
const pause = $('#pause');
const upright = matchMedia('(max-aspect-ratio: 1/1)');
let wanted = !calm;
function load() {
  const address = upright.matches ? film.dataset.tall : film.dataset.wide;
  if (film.getAttribute('src') === address) return;
  film.src = address;
  film.currentTime = 77 / 30;
}
function show() {
  pause.classList.toggle('still', !wanted);
  pause.setAttribute('aria-label', wanted ? pause.dataset.pause : pause.dataset.play);
  if (!wanted) return film.pause();
  load();
  // Safari refuses while the device saves power.
  film.play().catch((e) => { if (e.name === 'NotAllowedError') { wanted = false; show(); } });
}
film.addEventListener('playing', () => film.classList.add('on'));
upright.addEventListener('change', () => { film.classList.remove('on'); show(); });
pause.hidden = false;
pause.addEventListener('click', () => { wanted = !wanted; show(); });
show();

// Films rest while nobody can see them.
const watch = (element, start, stop, threshold = 0.25) =>
  new IntersectionObserver((seen) => seen.forEach((s) => (s.isIntersecting ? start() : stop && stop())), { threshold }).observe(element);
watch(film, () => wanted && film.play().catch(() => {}), () => film.pause(), 0.05);
document.querySelectorAll('.loop').forEach((v) => {
  const ask = () => { v.controls = true; };
  if (calm) ask(); else watch(v, () => v.play().catch((e) => e.name === 'NotAllowedError' && ask()), () => v.pause());
});
document.querySelectorAll('.nearby, .chat').forEach((e) => watch(e, () => e.classList.add('seen'), null, 0.6));

// The trailer, the only film with sound. Nothing is loaded before somebody asks for it, and small screens get a smaller file.
const premiere = $('#premiere');
const begin = $('#begin');
premiere.controls = false;
begin.hidden = false;
begin.addEventListener('click', () => {
  if (innerWidth * devicePixelRatio > 1400) premiere.src = premiere.dataset.large;
  premiere.controls = true;
  begin.hidden = true;
  premiere.focus();
  premiere.play().catch(() => {});
});
premiere.addEventListener('play', () => { if (sound) sound.pause(); });
premiere.addEventListener('ended', () => { premiere.controls = false; begin.hidden = false; begin.focus({ preventScroll: true }); if (!document.fullscreenElement) premiere.load(); });

// The theatre: who captures whom.
const theatre = $('#theatre');
const { films, captions } = JSON.parse(theatre.dataset.films);
const scene = $('#scene');
const chosen = (name) => $(`.cast input[name="${name}"]:checked`).value;
let shown = '';
function act() {
  const pair = `${chosen('hero')}-takes-${chosen('victim')}`;
  if (pair !== shown) {
    shown = pair;
    [scene.poster, scene.src] = films[pair];
    $('#caption').textContent = captions[pair];
  }
  scene.currentTime = 0;
  scene.play().catch(() => {});
}
$('.cast').addEventListener('change', act);
$('#again').addEventListener('click', act);
if (!calm) watch(scene, () => shown || act(), () => scene.pause(), 0.6);

// The cinema: three films, one after another, so that never more than one of them flashes. A title starts its film or stops
// them all.
const acts = [...document.querySelectorAll('.act')].map((place) => ({ place, film: place.querySelector('video'), title: place.querySelector('button') }));
const visible = new Set();
let playing = null;
let closed = calm;
function rest() {
  if (!playing) return;
  playing.film.pause();
  playing.place.classList.remove('on');
  playing.title.setAttribute('aria-pressed', 'false');
  playing = null;
}
function present(act) {
  rest();
  playing = act;
  act.film.currentTime = 0;
  act.title.setAttribute('aria-pressed', 'true');
  act.film.play().catch((e) => { if (e.name === 'NotAllowedError') { closed = true; rest(); } });
}
function continueAfter(act) {
  const from = acts.indexOf(act);
  const next = acts.map((_, i) => acts[(from + 1 + i) % acts.length]).find((a) => visible.has(a));
  if (!closed && next) present(next);
}
acts.forEach((act) => {
  act.film.addEventListener('playing', () => playing === act && act.place.classList.add('on'));
  act.film.addEventListener('ended', () => { rest(); continueAfter(act); });
  act.title.addEventListener('click', () => {
    closed = playing === act || calm;
    if (playing === act) rest(); else present(act);
  });
});
// One observer for all three, so that the first one begins when they come into view together.
const doorman = new IntersectionObserver((seen) => {
  seen.forEach((s) => {
    const act = acts.find((a) => a.film === s.target);
    if (s.isIntersecting) visible.add(act); else visible.delete(act);
  });
  if (playing && !visible.has(playing)) rest();
  if (!playing) continueAfter(acts.at(-1));
}, { threshold: 0.6 });
acts.forEach((act) => doorman.observe(act.film));

// Peer to peer: a move on one computer travels to the other. The first moves of a real opening.
const link = $('#link');
const traveller = $('#traveller');
const boards = [...link.querySelectorAll('.peer svg')];
const way = [...link.querySelectorAll('.way path')];
const opening = ['e2e4', 'e7e5', 'g1f3', 'b8c6', 'f1b5', 'a7a6', 'b5a4', 'g8f6'];
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
let watched = false;
const place = (square, board) => {
  const [x, y] = [square.charCodeAt(0) - 97, 8 - Number(square[1])];
  return board ? [7 - x, 7 - y] : [x, y];
};
function put(board, from, to) {
  const piece = boards[board].querySelector(`[data-on="${from}"]`);
  const [x, y] = place(to, board);
  piece.style.transform = `translate(${x - piece.getAttribute('x')}px, ${y - piece.getAttribute('y')}px)`;
  piece.dataset.on = to;
  for (const [mark, square] of [['.from', from], ['.to', to]]) {
    const [mx, my] = place(square, board);
    const m = boards[board].querySelector(mark);
    m.setAttribute('x', mx);
    m.setAttribute('y', my);
    m.style.opacity = 1;
  }
  return piece;
}
function carry(part) {
  const path = way.find((p) => getComputedStyle(p).display !== 'none');
  const p = path.getPointAtLength(part * path.getTotalLength()).matrixTransform(path.getScreenCTM());
  const around = link.getBoundingClientRect();
  traveller.style.transform = `translate(${p.x - around.left}px, ${p.y - around.top}px) scale(${0.55 + 0.45 * Math.sin(Math.PI * part)})`;
}
const travel = (back) => new Promise((done) => {
  const start = performance.now();
  traveller.style.opacity = 1;
  const step = (now) => {
    const t = Math.min(Math.max((now - start) / 1000, 0), 1);
    const eased = t * t * (3 - 2 * t);
    carry(back ? 1 - eased : eased);
    if (t < 1) return requestAnimationFrame(step);
    traveller.style.opacity = 0;
    return done();
  };
  requestAnimationFrame(step);
});
async function play() {
  for (;;) {
    for (const [i, move] of opening.entries()) {
      while (!watched) await wait(300);
      const [from, to, side] = [move.slice(0, 2), move.slice(2), i % 2];
      const piece = put(side, from, to);
      traveller.className = `traveller ${side ? 'black' : 'white'}`;
      traveller.querySelector('use').setAttribute('href', piece.getAttribute('href'));
      await wait(300);
      await travel(side);
      put(1 - side, from, to);
      await wait(900);
    }
    await wait(1500);
    // Back to the beginning, in the opposite order, because two moves belong to the same piece.
    for (const move of [...opening].reverse()) [0, 1].forEach((b) => put(b, move.slice(2), move.slice(0, 2)));
    link.querySelectorAll('.from, .to').forEach((m) => { m.style.opacity = 0; });
    await wait(900);
  }
}
if (calm) {
  put(0, 'e2', 'e4');
  traveller.classList.add('white');
  traveller.style.opacity = 1;
  carry(0.5);
} else {
  watch(link, () => { watched = true; }, () => { watched = false; }, 0.3);
  play();
}

// The keyboard, to try: a knight, a queen, and the keys of the game.
const board = $('#try-board');
const texts = JSON.parse($('#try').dataset.texts);
const [knight, queen, frame, goals] = ['knight', 'queen', 'frame', 'goals'].map((n) => $(`#try-${n}`));
const [columns, rows] = [6, 5];
const at = { knight: [1, 3], queen: [2, 1], frame: [1, 3] };
let lifted = false;
const same = (a, b) => a[0] === b[0] && a[1] === b[1];
const leaps = () => [[1, 2], [2, 1], [2, -1], [1, -2], [-1, -2], [-2, -1], [-2, 1], [-1, 2]]
  .map(([x, y]) => [at.knight[0] + x, at.knight[1] + y])
  .filter(([x, y]) => x >= 0 && y >= 0 && x < columns && y < rows);
const move = (element, [x, y], more = '') => {
  element.style.transform = `translate(${x - (element.getAttribute('x') || 0)}px, ${y - (element.getAttribute('y') || 0)}px) ${more}`;
};
const say = (what) => { $('#try-text').textContent = texts[what]; };
function redraw() {
  frame.style.transform = `translate(${at.frame[0]}px, ${at.frame[1]}px)`;
  move(knight, lifted ? [at.knight[0], at.knight[1] - 0.18] : at.knight);
  move(queen, at.queen);
  goals.innerHTML = lifted ? leaps().map(([x, y]) => `<circle cx="${x + 0.5}" cy="${y + 0.5}" r="${same([x, y], at.queen) ? 0.46 : 0.16}"/>`).join('') : '';
}
function press(key) {
  const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[key];
  if (step) {
    at.frame = [Math.min(Math.max(at.frame[0] + step[0], 0), columns - 1), Math.min(Math.max(at.frame[1] + step[1], 0), rows - 1)];
    if (!lifted) say('pick');
  } else if (key === 'Escape') {
    lifted = false;
    say('pick');
  } else if (same(at.frame, at.knight)) {
    lifted = !lifted;
    say(lifted ? 'go' : 'pick');
  } else if (!lifted) say('pick');
  else if (!leaps().some((l) => same(l, at.frame))) say('no');
  else {
    at.knight = at.frame;
    lifted = false;
    if (same(at.knight, at.queen)) {
      say('yes');
      // The next queen stands one or two leaps away.
      const near = leaps();
      const far = near.flatMap(([x, y]) => [[x + 1, y + 2], [x + 2, y - 1], [x - 1, y - 2], [x - 2, y + 1]])
        .filter(([x, y]) => x >= 0 && y >= 0 && x < columns && y < rows && !same([x, y], at.knight));
      const choice = Math.random() < 0.5 || !far.length ? near : far;
      at.queen = choice[Math.floor(Math.random() * choice.length)];
    } else say('moved');
  }
  redraw();
}
const pad = document.querySelectorAll('.pad button');
board.addEventListener('keydown', (e) => {
  const key = e.key === ' ' ? 'Enter' : e.key;
  if (e.ctrlKey || e.metaKey || e.altKey || !/^(Arrow(Left|Right|Up|Down)|Enter|Escape)$/.test(key)) return;
  e.preventDefault();
  press(key);
  pad.forEach((b) => b.classList.toggle('down', b.dataset.key === key));
});
board.addEventListener('keyup', () => pad.forEach((b) => b.classList.remove('down')));
board.addEventListener('focus', () => { if (!lifted) say('pick'); });
pad.forEach((b) => b.addEventListener('click', () => press(b.dataset.key)));
redraw();

// The game in layers. They come apart when somebody gets there.
const stack = $('#stack');
const apart = $('#apart');
const layers = [...stack.children];
const parts = [...$('#parts').children];
function open(yes) {
  stack.classList.toggle('closed', !yes);
  apart.textContent = yes ? apart.dataset.close : apart.dataset.open;
}
function choose(i) {
  stack.classList.toggle('chosen', i >= 0);
  if (i >= 0) open(true);
  [layers, parts].forEach((all) => all.forEach((e, k) => e.classList.toggle('on', k === i)));
}
[layers, parts].forEach((all) => all.forEach((e, i) => {
  e.addEventListener('pointerenter', (p) => p.pointerType === 'mouse' && choose(i));
  e.addEventListener('pointerleave', (p) => p.pointerType === 'mouse' && choose(-1));
  e.addEventListener('focusin', () => choose(i));
  e.addEventListener('click', () => choose(i));
}));
apart.hidden = false;
apart.addEventListener('click', () => { choose(-1); open(stack.classList.contains('closed')); });
if (!calm) {
  open(false);
  let first = true;
  watch(stack, () => { if (first) open(true); first = false; }, null, 0.6);
}

// The slider with the ten opponents.
const level = $('#level');
const names = JSON.parse(level.dataset.names);
const opponent = $('#opponent');
const ranks = ['pawn', 'pawn', 'knight', 'knight', 'bishop', 'bishop', 'rook', 'rook', 'queen', 'king'];
level.addEventListener('input', () => {
  const n = Number(level.value);
  $('#level-number').textContent = n;
  $('#level-name').textContent = names[n - 1];
  level.setAttribute('aria-valuetext', `${n}, ${names[n - 1]}`);
  const use = opponent.querySelector('use');
  if (use.getAttribute('href') === `#${ranks[n - 1]}`) return;
  use.setAttribute('href', `#${ranks[n - 1]}`);
  opponent.classList.remove('new');
  void opponent.offsetWidth;
  opponent.classList.add('new');
});

// The music. Nothing is loaded before somebody asks for it.
const music = $('#music');
const wave = $('#wave');
const bars = [...wave.querySelectorAll('rect')];
let sound;
function draw() {
  const part = sound ? sound.currentTime / (sound.duration || 60) : 0;
  bars.forEach((b, i) => b.classList.toggle('past', i < part * bars.length));
  wave.setAttribute('aria-valuenow', Math.round(part * 60));
}
function follow() {
  draw();
  if (!sound.paused) requestAnimationFrame(follow);
}
function listen() {
  if (sound) return sound;
  sound = new Audio(music.dataset.src);
  sound.addEventListener('play', () => { premiere.pause(); music.textContent = music.dataset.stop; follow(); });
  sound.addEventListener('pause', () => { music.textContent = music.dataset.play; });
  sound.addEventListener('ended', () => { sound.currentTime = 0; draw(); });
  return sound;
}
music.addEventListener('click', () => { const s = listen(); if (s.paused) s.play(); else s.pause(); });
function seek(part) {
  const s = listen();
  const go = () => { s.currentTime = Math.min(Math.max(part, 0), 0.999) * s.duration; draw(); };
  if (s.readyState) go(); else s.addEventListener('loadedmetadata', go, { once: true });
}
wave.addEventListener('click', (e) => { const r = wave.getBoundingClientRect(); seek((e.clientX - r.left) / r.width); listen().play(); });
wave.addEventListener('keydown', (e) => {
  const step = { ArrowRight: 5, ArrowUp: 5, ArrowLeft: -5, ArrowDown: -5 }[e.key];
  if (!step) return;
  e.preventDefault();
  seek((Number(wave.getAttribute('aria-valuenow')) + step) / 60);
});

// After a click on a download: what to do with the file.
document.querySelectorAll('[data-next]').forEach((a) => a.addEventListener('click', () => {
  document.querySelectorAll('[data-step]').forEach((p) => { p.hidden = p.dataset.step !== a.dataset.next; });
  $('#next').classList.add('open');
}));

// A phone cannot run the game, but it can pass on the address.
const send = $('#send');
send.addEventListener('click', async () => {
  const page = { title: document.title, url: location.origin + location.pathname };
  try {
    if (navigator.share) await navigator.share(page);
    else {
      await navigator.clipboard.writeText(page.url);
      send.textContent = send.dataset.sent;
    }
  } catch { /* They changed their mind. */ }
});
