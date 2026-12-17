// Walk the test app the way a person does, over WebView2's debugging port.
//
//   node person.mjs walks/first-comic.walk [--out notes.txt] [--shots dir]
//
// A walk is a text file, one step a line (# starts a comment, a leading ?
// makes a step optional). The driver only uses what a person has:
//   - it finds things by the words on them (text, else the label a screen
//     reader or tooltip gives an icon), never by id or class;
//   - the thing must be on screen: it turns the mouse wheel over the list it
//     is in until it is, and says how far it had to go;
//   - the thing must be reachable: a click on something covered or greyed
//     out fails, with what covers it or the tooltip that says why;
//   - it clicks with a real pointer press at that spot and types real text.
// After every step it writes down what a person would notice: an error
// message, a click that changed nothing, a label cut off, text too faint to
// read, a button under another one, a wait with nothing moving on screen.
//
// Steps:
//   click <words> [#n]            n: the nth thing with those words
//   type <field> = <text>         clicks the field, replaces what is in it
//   pick <field> = <option>       a drop-down list
//   tick <words> / untick <words> a checkbox by its label
//   dragat x,y by dx,dy           press at a spot picked by eye, drag, let go
//   press <Key>                   Enter, Escape, Tab, ctrl+z ...
//   wait <words> [| seconds]      until the words are on screen (default 60)
//   gone <words> [| seconds]      until they are not
//   see <words> / nosee <words>   they are on screen now, or are not
//   sweep                         pass the pointer over every button; are its words still readable?
//   look                          list what can be clicked now
//   shot <name>                   a picture, when --shots is given
//   pause <ms>
import fs from 'node:fs';

const args = process.argv.slice(2);
const flag = name => { const i = args.indexOf(name); return i < 0 ? null : args.splice(i, 2)[1]; };
const out = flag('--out'), shots = flag('--shots');
const walk = args[0];
if (!walk) { console.error('node person.mjs <file.walk> [--out notes.txt] [--shots dir]'); process.exit(2); }

const port = process.env.CDP_PORT || 9333;
const pages = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).filter(p => p.type === 'page');
const ws = new WebSocket((pages.find(p => p.url.includes('dioxus')) ?? pages[0]).webSocketDebuggerUrl);
await new Promise(r => ws.onopen = r);
let id = 0; const waiting = new Map(); const errors = [];
ws.onmessage = m => {
  const d = JSON.parse(m.data);
  if (d.id) return waiting.get(d.id)?.(d);
  if (d.method === 'Runtime.exceptionThrown') errors.push(d.params.exceptionDetails.exception?.description?.split('\n')[0] ?? d.params.exceptionDetails.text);
  if (d.method === 'Runtime.consoleAPICalled' && d.params.type === 'error') errors.push(d.params.args.map(a => a.value ?? a.description).join(' ').slice(0, 200));
};
const send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
const sleep = ms => new Promise(r => setTimeout(r, ms));
await send('Runtime.enable');

// What runs in the page: eyes only. It reads the screen; it never clicks.
const EYES = String.raw`(() => {
const norm = s => (s || '').replace(/…/g, '...').replace(/\s+/g, ' ').trim().toLowerCase();
const shown = el => { if (!el.isConnected || !el.checkVisibility({ contentVisibilityAuto: true, opacityProperty: true, visibilityProperty: true })) return false; const r = el.getBoundingClientRect(); return r.width > 1 && r.height > 1; };
// The part of a thing that is on screen: its box cut by every list it scrolls in, and by the window.
const part = el => { const r = el.getBoundingClientRect(); let b = { l: r.left, t: r.top, r: r.right, b: r.bottom };
  for (let p = el.parentElement; p; p = p.parentElement) { const s = getComputedStyle(p); if (/auto|scroll|hidden|clip/.test(s.overflowX + s.overflowY)) { const q = p.getBoundingClientRect(); b = { l: Math.max(b.l, q.left), t: Math.max(b.t, q.top), r: Math.min(b.r, q.right), b: Math.min(b.b, q.bottom) }; } }
  return { l: Math.max(b.l, 0), t: Math.max(b.t, 0), r: Math.min(b.r, innerWidth), b: Math.min(b.b, innerHeight) }; };
const onScreen = el => { const b = part(el); return b.r - b.l > 2 && b.b - b.t > 2; };
const words = el => norm(el.innerText || el.value && el.tagName === 'INPUT' && /button|submit/.test(el.type) && el.value || '');
const spoken = el => norm(el.getAttribute('aria-label') || (el.getAttribute('title') || '').split(/[:.(]/)[0] || el.getAttribute('alt'));
const CLICK = 'button, a[href], [role=button], [role=tab], [role=menuitem], [role=option], [role=checkbox], summary, label, select, input[type=checkbox], input[type=radio]';
const say = el => { const t = (el.innerText || '').replace(/\s+/g, ' ').trim() || el.getAttribute('aria-label') || el.getAttribute('title') || el.getAttribute('placeholder') || ''; return '<' + el.tagName.toLowerCase() + '> "' + t.slice(0, 50) + '"'; };
const fieldNames = el => { const n = [el.getAttribute('aria-label'), el.getAttribute('placeholder')];
  if (el.id) document.querySelectorAll('label[for="' + CSS.escape(el.id) + '"]').forEach(l => n.push(l.innerText));
  const wrap = el.closest('label'); if (wrap) n.push(wrap.innerText);
  let prev = el.previousElementSibling; if (!prev && el.parentElement) prev = el.parentElement.previousElementSibling;
  if (prev && /LABEL|SPAN|P|B|H\d|DIV/.test(prev.tagName) && prev.innerText.length < 80) n.push(prev.innerText);
  n.push((el.getAttribute('title') || '').split(/[:.(]/)[0]);
  return n.map(norm).filter(Boolean); };
// Whole words only: "go" is not in "good".
const rank = (names, want) => { const at = n => { const i = (' ' + n.replace(/[^a-z0-9@]+/g, ' ') + ' ').indexOf(' ' + want.replace(/[^a-z0-9@]+/g, ' ').trim() + ' '); return i; };
  return Math.max(0, ...names.map((n, i) => n === want ? 4 - i * 0.1 : at(n) === 0 ? 2 - i * 0.1 : at(n) > 0 ? 1 - i * 0.1 : 0)); };
const best = list => { const top = Math.max(0, ...list.map(x => x[1])); const found = list.filter(x => x[1] === top && top > 0).map(x => x[0]);
  // The one a person sees first: on screen before off screen, then top to bottom.
  return found.filter(shown).sort((a, b) => (onScreen(b) - onScreen(a)) || a.getBoundingClientRect().top - b.getBoundingClientRect().top || a.getBoundingClientRect().left - b.getBoundingClientRect().left); };
// "rgb(1, 2, 3)", "rgba(1, 2, 3, 0.5)" or "color(srgb 0.1 0.2 0.3 / 0.5)" as [r, g, b, a] in 0..255.
const rgb = c => { const m = c.match(/[\d.]+/g); if (!m) return null; const v = m.map(Number); return c.startsWith('color(') ? [v[0] * 255, v[1] * 255, v[2] * 255, v[3] ?? 1] : v; };
const lum = ([r, g, b]) => { const f = v => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); };
const P = {
  held: [],
  find(want, field) { want = norm(want); let list;
    if (field) list = [...document.querySelectorAll('input:not([type=checkbox]):not([type=radio]):not([type=hidden]):not([type=range]), textarea, select, [contenteditable=true], input[type=range]')].map(el => [el, rank(fieldNames(el), want)]);
    else { list = [...document.querySelectorAll(CLICK)].map(el => [el, rank(words(el) ? [words(el)] : [spoken(el)], want)]);
      // Words that are not on a button: a person clicks the words.
      if (!best(list).length) list = [...document.querySelectorAll('body *')].filter(el => [...el.childNodes].some(n => n.nodeType === 3 && norm(n.textContent).includes(want))).map(el => [el, rank([norm(el.innerText)], want)]).filter(x => x[1] >= 2 || x[0].innerText.length < 80); }
    P.held = best(list); return P.held.map(say); },
  // Where to press thing n, or why a person cannot.
  spot(n) { const el = P.held[n]; if (!el || !el.isConnected) return { why: 'it is gone' };
    const off = el.disabled || el.getAttribute('aria-disabled') === 'true' || el.closest('fieldset[disabled]');
    const r = el.getBoundingClientRect(), b = part(el);
    if (b.r - b.l < 3 || b.b - b.t < 3) { // not on screen: which list to turn the wheel over
      let p = el.parentElement; for (; p; p = p.parentElement) { const s = getComputedStyle(p); if (/auto|scroll/.test(s.overflowY) && p.scrollHeight > p.clientHeight + 2) { const q = p.getBoundingClientRect(); if (r.bottom > q.bottom - 2 || r.top < q.top + 2) break; } }
      const q = p ? part(p) : { l: 0, t: 0, r: innerWidth, b: innerHeight };
      if (q.r - q.l < 3 || q.b - q.t < 3) return { why: 'it is off screen, in a list that is itself off screen' };
      return { wheel: { x: (q.l + q.r) / 2, y: (q.t + q.b) / 2, dy: (r.top + r.bottom) / 2 - (q.t + q.b) / 2 } }; }
    const x = (b.l + b.r) / 2, y = (b.t + b.b) / 2, hit = document.elementFromPoint(x, y);
    // Words inside a box that takes the click (a panel's shot) count as reachable.
    const mine = hit && (el.contains(hit) || hit.contains(el) && (hit.closest('label, button, summary, a') || !el.matches(CLICK)) || el.tagName === 'INPUT' && hit.closest('label')?.contains(el));
    return { x, y, off: !!off, tip: el.getAttribute('title') || '', covered: mine ? '' : hit ? say(hit) : 'nothing', small: Math.min(r.width, r.height), checked: el.matches('input') ? el.checked : el.querySelector?.('input[type=checkbox], input[type=radio]')?.checked ?? null,
      tag: el.tagName, options: el.tagName === 'SELECT' ? [...el.options].map(o => o.text.trim()) : null, value: el.value ?? null }; },
  choose(n, option) { const el = P.held[n], want = norm(option); const o = [...el.options].find(o => norm(o.text) === want) || [...el.options].find(o => norm(o.text).startsWith(want)); if (!o) return false;
    el.focus(); Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(el, o.value); el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true })); return true; },
  // Words on screen now: what is displayed and not scrolled out of sight.
  text() { const out = []; const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) { const t = n.textContent.trim(); if (t && n.parentElement && shown(n.parentElement) && onScreen(n.parentElement)) out.push(t); }
    document.querySelectorAll('input, textarea').forEach(el => { if (el.value && shown(el) && onScreen(el)) out.push(el.value); });
    return norm(out.join(' ')); },
  // Everything a person could tell apart, as one number: did the screen change?
  snap() { let s = P.text(); document.querySelectorAll('[aria-pressed], [aria-expanded], [aria-selected], details, input, select').forEach(e => { s += (e.getAttribute('aria-pressed') || '') + (e.open ? 'o' : '') + (e.checked ? 'c' : '') + (e.tagName === 'SELECT' ? e.value : ''); });
    s += document.activeElement?.tagName + document.querySelectorAll('*').length + [...document.images].map(i => i.currentSrc.slice(-20)).join() + [...document.querySelectorAll('[class]')].filter(e => /chosen|selected|active|running/.test(e.className)).length;
    let h = 5381; for (let i = 0; i < s.length; i++) h = (h * 33 ^ s.charCodeAt(i)) | 0; return h; },
  said() { return [...document.querySelectorAll('[role=alert], [role=status], .toast')].filter(e => shown(e) && e.innerText.trim()).map(e => ((e.getAttribute('role') === 'alert' || /fail|error|danger/.test(e.className)) ? 'ERROR ' : '') + e.innerText.replace(/\s+/g, ' ').trim().slice(0, 220)); },
  list() { return [...document.querySelectorAll(CLICK)].filter(e => shown(e) && onScreen(e) && !e.closest('label label')).map(e => (words(e) || '[' + spoken(e) + ']').slice(0, 40) + (e.disabled ? ' (grey)' : '')).filter((v, i, a) => v !== '[]' && a.indexOf(v) === i); },
  // How strongly an element's words stand out from what is behind them (1 none, 21 most); null when that cannot be told (a picture behind, greyed out).
  ratio(el) { const s = getComputedStyle(el), fg = rgb(s.color); if (!fg || (fg[3] ?? 1) < 0.1 || el.closest('[disabled]') || el.disabled) return null;
    let bg = null; for (let p = el; p; p = p.parentElement) { const q = getComputedStyle(p); if (q.backgroundImage !== 'none' || p.tagName === 'IMG') return null; const c = rgb(q.backgroundColor); if (c && (c[3] ?? 1) > 0.9) { bg = c; break; } }
    if (!bg) return null; const a = fg[3] ?? 1, mix = fg.slice(0, 3).map((v, i) => v * a + bg[i] * (1 - a)), o = +s.opacity;
    const l1 = lum(mix), l2 = lum(bg); return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05) * (o < 1 ? o : 1); },
  // Every button on screen, for the pointer to pass over.
  spots() { return [...document.querySelectorAll('button, [role=button], [role=tab], summary, a[href]')].filter(e => shown(e) && onScreen(e) && !e.disabled).map(e => { const b = part(e); return { x: (b.l + b.r) / 2, y: (b.t + b.b) / 2 }; }); },
  // With the pointer resting at x, y: are the words under it still readable?
  under(x, y) { const hit = document.elementFromPoint(x, y), el = hit?.closest('button, [role=button], [role=tab], summary, a[href]'); if (!el) return '';
    const worst = [el, ...el.querySelectorAll('*')].filter(e => [...e.childNodes].some(n => n.nodeType === 3 && n.textContent.trim().length > 1)).map(e => P.ratio(e)).filter(r => r !== null).sort((a, b) => a - b)[0];
    return worst !== undefined && worst < 3 ? 'faint words under the pointer (contrast ' + worst.toFixed(1) + ' to 1): ' + say(el) : ''; },
  // What looks wrong to the eye, whatever the step was.
  lint() { const found = [];
    if (document.documentElement.scrollWidth > innerWidth + 2) found.push('the window scrolls sideways (' + (document.documentElement.scrollWidth - innerWidth) + ' px too wide)');
    const things = [...document.querySelectorAll('button, [role=button], [role=tab], select, summary, a[href], input:not([type=hidden]), textarea')].filter(e => shown(e) && onScreen(e));
    for (const el of things) { const r = el.getBoundingClientRect(), b = part(el), s = getComputedStyle(el), name = say(el);
      if (!words(el) && !spoken(el) && !fieldNames(el).length) found.push('a control with no name: ' + name + ' at ' + Math.round(r.left) + ',' + Math.round(r.top));
      if (/BUTTON|A|SUMMARY/.test(el.tagName) || el.getAttribute('role')) {
        const cut = [el, ...el.querySelectorAll('*')].find(e => e.scrollWidth > e.clientWidth + 2 && /hidden|clip/.test(getComputedStyle(e).overflowX) && (e.innerText || '').trim());
        if (cut) found.push('words cut off on ' + name + ': ' + cut.clientWidth + ' px shown of ' + cut.scrollWidth);
        if (Math.min(r.width, r.height) < 16 && !el.closest('label')) found.push('a small target, ' + Math.round(r.width) + ' x ' + Math.round(r.height) + ' px: ' + name);
        if (r.right > innerWidth + 2 || r.left < -2) found.push('partly outside the window: ' + name);
        const whole = b.r - b.l >= r.width - 2 && b.b - b.t >= r.height - 2;
        const hit = whole && document.elementFromPoint((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        const other = hit && !el.contains(hit) && !hit.contains(el) && hit.closest('button, [role=button], select, a[href], input, textarea');
        if (other && !other.contains(el) && !el.contains(other) && !other.closest('dialog, [role=dialog], [aria-modal=true], .modal, .modal-content')) found.push(name + ' is under ' + say(other)); } }
    // Words too faint to read against what is behind them.
    const seen = new Set();
    for (const el of document.querySelectorAll('button, label, p, span, b, strong, summary, h1, h2, h3, h4, a, option, small, li, td, th, figcaption, div')) {
      if (![...el.childNodes].some(n => n.nodeType === 3 && n.textContent.trim().length > 1) || !shown(el) || !onScreen(el)) continue;
      const r = P.ratio(el), s = getComputedStyle(el), key = s.color + s.backgroundColor + r?.toFixed(1);
      if (r !== null && r < 3 && !seen.has(key)) { seen.add(key); found.push('faint words (contrast ' + r.toFixed(1) + ' to 1): ' + say(el)); } }
    return found; },
};
window.__person = P; return true; })()`;

const page = async js => { const r = await send('Runtime.evaluate', { expression: js, returnByValue: true, awaitPromise: true }); if (r.result?.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails.text); return r.result?.result?.value; };
await page(EYES);
const eyes = async call => { await page(`window.__person || ${EYES}`); return page(`window.__person.${call}`); };
const q = s => JSON.stringify(s);

// One pointer unit of ours is how many of the page's? (The app's text size setting zooms the page.)
await page(`window.__at = null; window.addEventListener('mousemove', e => window.__at = e.clientX, { once: true, capture: true }); true`);
await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 200, y: 200 }); await sleep(150);
const zoom = 200 / ((await page('window.__at')) || 200);
const mouse = (type, x, y, more = {}) => send('Input.dispatchMouseEvent', { type, x: x * zoom, y: y * zoom, button: 'left', clickCount: 1, ...more });

const notes = []; const noticed = new Map(); let failed = 0, passed = 0, lastSaid = [];
const write = line => { console.log(line); notes.push(line); };
const notice = (kind, what) => { const key = kind + what; if (noticed.has(key)) return; noticed.set(key, [kind, what]); write(`      ! ${kind}: ${what}`); };

// Bring thing n on screen with the wheel, then say where to press it.
async function reach(n, label) {
  let turned = 0;
  for (let i = 0; i < 25; i++) {
    const s = await eyes(`spot(${n})`);
    if (s.why) throw new Error(s.why);
    if (!s.wheel) { if (turned > 600) notice('far to scroll', `${q(label)} was ${Math.round(turned)} px out of sight`); return s; }
    const dy = Math.sign(s.wheel.dy) * Math.min(Math.abs(s.wheel.dy), 400);
    await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: s.wheel.x * zoom, y: s.wheel.y * zoom, deltaX: 0, deltaY: dy * zoom });
    turned += Math.abs(dy); await sleep(120);
  }
  throw new Error('it could not be scrolled into sight');
}
async function target(words, field) {
  const m = words.match(/^(.*?)\s+#(\d+)$/); const label = m ? m[1] : words, nth = m ? +m[2] - 1 : 0;
  const found = await eyes(`find(${q(label)}, ${!!field})`);
  if (!found.length) throw new Error(`nothing on screen says ${q(label)}`);
  if (found.length > 1 && !m) notice('same words twice', `${found.length} things say ${q(label)}; took the first`);
  if (!found[nth]) throw new Error(`there are only ${found.length} of ${q(label)}`);
  const s = await reach(nth, label);
  if (s.off) throw new Error(`it is greyed out${s.tip ? `. Its tooltip: ${q(s.tip)}` : ', and no tooltip says why'}`);
  if (s.covered) throw new Error(`it is covered by ${s.covered}`);
  return { ...s, nth };
}
async function press(s) { await mouse('mouseMoved', s.x, s.y); await sleep(60); await mouse('mousePressed', s.x, s.y, { buttons: 1 }); await sleep(40); await mouse('mouseReleased', s.x, s.y, { buttons: 0 }); }
const KEYS = { Enter: [13, '\r'], Escape: [27], Tab: [9, '\t'], Backspace: [8], Delete: [46], ArrowDown: [40], ArrowUp: [38], ArrowLeft: [37], ArrowRight: [39] };
async function key(combo) {
  const parts = combo.split('+'), k = parts.pop(); const modifiers = (parts.includes('alt') ? 1 : 0) | (parts.includes('ctrl') ? 2 : 0) | (parts.includes('shift') ? 8 : 0);
  const [code, text] = KEYS[k] ?? [k.toUpperCase().charCodeAt(0)];
  await send('Input.dispatchKeyEvent', { type: text && !modifiers ? 'keyDown' : 'rawKeyDown', modifiers, key: k, code: k.length === 1 ? 'Key' + k.toUpperCase() : k, windowsVirtualKeyCode: code, nativeVirtualKeyCode: code, text: modifiers ? undefined : text });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', modifiers, key: k, code: k.length === 1 ? 'Key' + k.toUpperCase() : k, windowsVirtualKeyCode: code, nativeVirtualKeyCode: code });
}
// Did the screen answer? A person gives a click a second or two.
async function answered(before, ms = 2000) { for (let t = 0; t < ms; t += 100) { await sleep(100); if (await eyes('snap()') !== before) return true; } return false; }
async function until(words, seconds, want) {
  const start = Date.now(); let last = await eyes('snap()'), moved = Date.now(), still = 0;
  while (Date.now() - start < seconds * 1000) {
    if ((await eyes('text()')).includes(words.toLowerCase().replace(/…/g, '...').replace(/\s+/g, ' ')) === want) { if (still > 15) notice('nothing moved', `the screen showed no change for ${Math.round(still)} s while waiting for ${q(words)}`); return (Date.now() - start) / 1000; }
    await sleep(500); const now = await eyes('snap()'); if (now !== last) { last = now; moved = Date.now(); } else still = Math.max(still, (Date.now() - moved) / 1000);
  }
  throw new Error(`${want ? 'still not on screen' : 'still on screen'} after ${seconds} s. Messages showing: ${JSON.stringify(await eyes('said()'))}`);
}

const steps = fs.readFileSync(walk, 'utf8').split(/\r?\n/).map(l => l.trim()).filter(l => l && !l.startsWith('#'));
write(`Walk: ${walk} (${steps.length} steps), pointer scale ${zoom.toFixed(2)}`);
let n = 0;
for (let line of steps) {
  n++; const optional = line.startsWith('?'); if (optional) line = line.slice(1).trim();
  const [verb, ...restWords] = line.split(' '); const rest = restWords.join(' ').trim();
  const [left, right] = rest.includes(' = ') ? [rest.slice(0, rest.indexOf(' = ')).trim(), rest.slice(rest.indexOf(' = ') + 3)] : [rest, ''];
  const began = Date.now(); let extra = '';
  try {
    const before = await eyes('snap()');
    if (verb === 'click') { const s = await target(rest); await press(s); if (!await answered(before)) notice('nothing happened', `clicking ${q(rest)} changed nothing on screen`); }
    else if (verb === 'tick' || verb === 'untick') { const s = await target(rest); const want = verb === 'tick'; if (s.checked === want) extra = ' (already)'; else { await press(s); await sleep(300); const now = await eyes(`spot(${s.nth})`); if (now.checked !== want) throw new Error(`the box did not ${want ? 'tick' : 'clear'}`); } }
    else if (verb === 'type') { const s = await target(left, true); await press(s); await sleep(120); await key('ctrl+a'); await send('Input.insertText', { text: right }); await sleep(250);
      const now = await eyes(`spot(${s.nth})`); if ((now.value ?? '') !== right) throw new Error(`the field reads ${q(now.value)} after typing`); }
    else if (verb === 'pick') { const s = await target(left, true); if (!s.options) throw new Error('it is not a drop-down list'); if (!await eyes(`choose(${s.nth}, ${q(right)})`)) throw new Error(`the list has no ${q(right)}. It has: ${s.options.join(' / ')}`); if (!await answered(before)) extra = ' (was already chosen, or nothing changed)'; }
    else if (verb === 'dragat') { // a spot picked by eye, dragged with the button held
      const m = rest.match(/^(\d+),(\d+) by (-?\d+),(-?\d+)$/); if (!m) throw new Error('write: dragat x,y by dx,dy');
      const [x, y, dx, dy] = m.slice(1).map(Number); extra = ' (pressed on ' + await page(`(e => e ? '<' + e.tagName.toLowerCase() + '.' + String(e.className).split(' ')[0] + '>' : 'nothing')(document.elementFromPoint(${x}, ${y}))`) + ')';
      await mouse('mouseMoved', x, y); await sleep(80); await mouse('mousePressed', x, y, { buttons: 1 });
      for (let i = 1; i <= 12; i++) { await mouse('mouseMoved', x + dx * i / 12, y + dy * i / 12, { buttons: 1 }); await sleep(30); }
      await mouse('mouseReleased', x + dx, y + dy, { buttons: 0 }); if (!await answered(before)) notice('nothing happened', `dragging from ${x},${y} changed nothing on screen`); }
    else if (verb === 'sweep') { // the pointer passes over every button on screen
      const spots = await eyes('spots()'); let bad = 0;
      for (const at of spots) { await mouse('mouseMoved', at.x, at.y); await sleep(70); const found = await eyes(`under(${at.x}, ${at.y})`); if (found) { bad++; notice('hard to read', found); } }
      await mouse('mouseMoved', 2, 2); extra = ` (${spots.length} buttons, ${bad} hard to read under the pointer)`; }
    else if (verb === 'press') { await key(rest); await answered(before, 1200); }
    else if (verb === 'wait' || verb === 'gone') { const [w, secs] = rest.split('|').map(s => s.trim()); extra = ` (${(await until(w, +secs || 60, verb === 'wait')).toFixed(0)} s)`; }
    else if (verb === 'see') { if (!(await eyes('text()')).includes(rest.toLowerCase().replace(/…/g, '...'))) throw new Error('those words are not on screen'); }
    else if (verb === 'nosee') { if ((await eyes('text()')).includes(rest.toLowerCase().replace(/…/g, '...'))) throw new Error('those words are on screen'); }
    else if (verb === 'look') { write('      can click: ' + (await eyes('list()')).join(' | ')); }
    else if (verb === 'pause') await sleep(+rest);
    else if (verb === 'shot') { if (shots) { const r = await Promise.race([send('Page.captureScreenshot', { format: 'png' }), sleep(6000)]); if (r?.result?.data) { fs.mkdirSync(shots, { recursive: true }); fs.writeFileSync(`${shots}/${String(n).padStart(2, '0')}-${rest}.png`, Buffer.from(r.result.data, 'base64')); } else extra = ' (no picture: the window is not showing)'; } }
    else throw new Error(`unknown step ${q(verb)}`);
    passed++; write(`${String(n).padStart(3)} ok   ${line}${extra}${Date.now() - began > 4000 && !/wait|gone|pause/.test(verb) ? ` (${((Date.now() - began) / 1000).toFixed(1)} s)` : ''}`);
  } catch (e) {
    if (optional) { write(`${String(n).padStart(3)} skip ${line}: ${e.message}`); continue; }
    failed++; write(`${String(n).padStart(3)} STUCK ${line}\n      ${e.message}`);
    write('      on screen, can click: ' + (await eyes('list()')).slice(0, 60).join(' | '));
    break;
  }
  await sleep(250);
  const said = await eyes('said()'); for (const s of said) if (!lastSaid.includes(s)) { if (s.startsWith('ERROR ')) notice('error shown', s.slice(6)); else write(`      says: ${s}`); } lastSaid = said;
  for (const found of await eyes('lint()')) { const kind = found.split(/[:(,]/)[0].replace(/ \d.*/, ''); notice(/faint/.test(kind) ? 'hard to read' : /cut off/.test(kind) ? 'cut off' : /small/.test(kind) ? 'small target' : /under/.test(found) ? 'overlap' : 'layout', found); }
  while (errors.length) notice('script error', errors.shift());
}
const kinds = {}; for (const [kind] of noticed.values()) kinds[kind] = (kinds[kind] || 0) + 1;
write(`\n${passed} steps done${failed ? ', STUCK at step ' + n : ''} of ${steps.length}. Noticed: ${Object.entries(kinds).map(([k, v]) => `${v} ${k}`).join(', ') || 'nothing'}.`);
if (out) fs.writeFileSync(out, notes.join('\n') + '\n');
ws.close();
process.exit(failed ? 1 : 0);
