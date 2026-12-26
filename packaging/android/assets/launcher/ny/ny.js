/* New Year pixel decor: garland lights, falling snow, snowmen on buttons, snow caps, sidebar tree. */
(function () {
  'use strict';
  if (document.getElementById('nyDecor')) return;
  var reduce = window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches;
  var root = document.createElement('div');
  root.id = 'nyDecor';
  root.setAttribute('aria-hidden', 'true');
  root.innerHTML = '<div class="ny-garland"></div><div class="ny-lights"></div><canvas class="ny-snow"></canvas><div class="ny-drift"></div><div class="ny-men"></div>';
  document.body.appendChild(root);

  // Twinkling pixel lights along the garland
  var lights = root.querySelector('.ny-lights');
  var COLORS = [['#ff4d4d', 'rgba(255,60,60,.35)'], ['#ffd34d', 'rgba(255,200,60,.35)'], ['#5dff7a', 'rgba(60,255,110,.32)'], ['#5dc8ff', 'rgba(60,180,255,.32)'], ['#ff7ad9', 'rgba(255,110,210,.32)'], ['#ff9a3d', 'rgba(255,150,50,.35)']];
  var lastW = 0;
  function buildLights() {
    var w = window.innerWidth;
    if (w === lastW) return;
    lastW = w;
    var portrait = w <= 700;
    var step = portrait ? 44 : 64;
    var html = '';
    for (var x = step / 2, k = 0; x < w; x += step, k++) {
      // garland band sits in the upper part; hang a light just under the band, alternating heights
      var y = k % 2 ? 17 : 12;
      var c = COLORS[(k * 7 + 3) % COLORS.length];
      html += '<i style="left:' + Math.round(x) + 'px;top:' + y + 'px;--c:' + c[0] + ';--g:' + c[1] + ';--d:-' + ((k * 0.37) % 1.8).toFixed(2) + 's"></i>';
    }
    lights.innerHTML = html;
  }

  // Falling pixel snow (small canvas, ~30fps, paused when hidden)
  var cv = root.querySelector('.ny-snow'), ctx = cv.getContext('2d');
  var flakes = [], raf = 0, last = 0, W = 0, H = 0;
  function sizeCanvas() {
    W = window.innerWidth; H = window.innerHeight;
    if (cv.width !== W || cv.height !== H) { cv.width = W; cv.height = H; }
    var n = Math.max(16, Math.min(34, Math.round(W * H / 24000)));
    while (flakes.length < n) flakes.push({ x: Math.random() * W, y: Math.random() * H, s: Math.random() < 0.7 ? 2 : 3, v: 14 + Math.random() * 22, p: Math.random() * 6.28, w: 6 + Math.random() * 10, a: 0.45 + Math.random() * 0.45 });
    flakes.length = n;
  }
  function draw(ts) {
    raf = 0;
    if (document.hidden) return;
    var dt = last ? Math.min(0.1, (ts - last) / 1000) : 0.033;
    if (ts - last < 30) { raf = requestAnimationFrame(draw); return; }
    last = ts;
    ctx.clearRect(0, 0, W, H);
    for (var i = 0; i < flakes.length; i++) {
      var f = flakes[i];
      f.y += f.v * dt; f.p += dt * 1.3;
      if (f.y > H + 4) { f.y = -4; f.x = Math.random() * W; }
      var x = Math.round(f.x + Math.sin(f.p) * f.w), y = Math.round(f.y);
      ctx.globalAlpha = f.a;
      ctx.fillStyle = '#f4f8ff';
      ctx.fillRect(x, y, f.s, f.s);
    }
    ctx.globalAlpha = 1;
    raf = requestAnimationFrame(draw);
  }
  function startSnow() { if (!reduce && !raf && !document.hidden) { last = 0; raf = requestAnimationFrame(draw); } }
  document.addEventListener('visibilitychange', function () { if (document.hidden) { if (raf) cancelAnimationFrame(raf); raf = 0; } else startSnow(); });

  // Sidebar tree + presents (wide layout only, only if there is free space)
  var aside = document.querySelector('aside');
  var scene = null;
  if (aside) {
    scene = document.createElement('div');
    scene.className = 'ny-scene';
    scene.setAttribute('aria-hidden', 'true');
    scene.innerHTML = '<img class="t" src="ny/tree.png" alt=""><img class="g1" src="ny/gift_red.png" alt=""><img class="g2" src="ny/gift_green.png" alt=""><img class="g3" src="ny/gift_white.png" alt=""><img class="s" src="ny/snowman_alt.png" alt="">';
    aside.appendChild(scene);
  }
  function placeScene() {
    if (!scene) return;
    var foot = aside.querySelector('.sidefoot'), side = aside.querySelector('button.side');
    if (!foot || !side || getComputedStyle(aside).display === 'none') { scene.classList.remove('on'); return; }
    var fb = foot.getBoundingClientRect(), sb = side.getBoundingClientRect();
    // measure the real free space: the footer's first visible item (the footer box can start higher than its buttons)
    var footTop = fb.top;
    for (var i = 0; i < foot.children.length; i++) {
      var cr = foot.children[i].getBoundingClientRect();
      if (cr.height > 0 && cr.top < footTop) footTop = cr.top;
    }
    var gap = footTop - sb.bottom;
    scene.style.setProperty('--ny-foot', Math.round(aside.getBoundingClientRect().bottom - footTop) + 'px');
    var k = Math.max(0.5, Math.min(1, (gap - 6) / 118));
    scene.style.setProperty('--ny-k', k.toFixed(3));
    scene.classList.toggle('on', gap >= 64);
  }

  // Snowmen + snow caps on primary buttons
  var MEN = [
    { sel: '#play', fx: 0.80, alt: false },
    { sel: '.launch .version', fx: 0.86, alt: true, fxPortrait: 0.955 },
    { sel: '#choose', fx: 0.5, alt: false },
    { sel: '#modBtn', fx: 0.78, alt: true },
    { sel: '#skinBtn', fx: 0.78, alt: false },
    { sel: '#worldImport', fx: 0.5, alt: true },
    { sel: '#saveNick', fx: 0.85, alt: false },
    { sel: '#skinApply', fx: 0.85, alt: true }
  ];
  var men = root.querySelector('.ny-men');
  MEN.forEach(function (m, i) { var el = document.createElement('i'); if (m.alt) el.className = 'alt'; men.appendChild(el); m.el = el; });
  var CAPS = ['#choose', '#modBtn', '#skinBtn', '#worldImport', '#saveNick', '#download', '#packBtn', '#skinApply', '.launch .version'];
  CAPS.forEach(function (sel) {
    var b = document.querySelector(sel);
    if (!b || b.querySelector(':scope > .ny-cap')) return;
    if (getComputedStyle(b).position === 'static') b.style.position = 'relative';
    var c = document.createElement('span');
    c.className = 'ny-cap'; c.setAttribute('aria-hidden', 'true');
    var w = Math.max(28, Math.min(84, b.offsetWidth - 8));
    c.style.width = w + 'px'; c.style.height = '7px';
    c.style.left = Math.round((b.offsetWidth - w) / 2) + 'px'; c.style.top = '-3px';
    b.appendChild(c);
  });
  function visible(b) {
    if (!b || !b.isConnected) return false;
    var r = b.getBoundingClientRect();
    if (r.width < 4 || r.height < 4) return false;
    var cs = getComputedStyle(b);
    if (cs.visibility === 'hidden' || cs.display === 'none') return false;
    return true;
  }
  function placeMen() {
    var portrait = window.innerWidth <= 700;
    var drift = root.querySelector('.ny-drift').getBoundingClientRect();
    for (var i = 0; i < MEN.length; i++) {
      var m = MEN[i], b = document.querySelector(m.sel), el = m.el;
      if (!visible(b)) { el.style.display = 'none'; continue; }
      var r = b.getBoundingClientRect();
      var h = m.alt ? (portrait ? 26 : 30) : (portrait ? 26 : 32);
      var w = m.alt ? Math.round(h * 47 / 49) : Math.round(h * 15 / 16);
      var cx = r.left + r.width * (portrait && m.fxPortrait ? m.fxPortrait : m.fx);
      var top = r.top - h + 4;
      // hide if scrolled out of view, under the header, or buried under the bottom drift
      var hdr = document.querySelector('main header');
      var hb = hdr ? hdr.getBoundingClientRect().bottom : 0;
      var sticky = hdr && getComputedStyle(hdr).position === 'sticky';
      if (r.bottom < 0 || top > window.innerHeight || r.top > drift.top || (sticky && r.top < hb - 2 && r.bottom < hb + 2)) { el.style.display = 'none'; continue; }
      el.style.display = 'block';
      el.style.width = w + 'px'; el.style.height = h + 'px';
      el.style.left = Math.round(cx - w / 2) + 'px';
      el.style.top = Math.round(top) + 'px';
    }
  }
  var pending = false;
  function schedule() { if (pending) return; pending = true; requestAnimationFrame(function () { pending = false; placeMen(); placeScene(); }); }
  function relayout() { buildLights(); sizeCanvas(); schedule(); if (reduce) { ctx.clearRect(0, 0, W, H); } }
  window.addEventListener('resize', relayout);
  window.addEventListener('scroll', schedule, true);
  document.addEventListener('click', function () { setTimeout(schedule, 0); setTimeout(schedule, 350); }, true);
  if (window.MutationObserver) {
    new MutationObserver(schedule).observe(document.body, { attributes: true, attributeFilter: ['class', 'hidden', 'style'], childList: true, subtree: true });
  }
  setInterval(schedule, 1000);
  relayout();
  startSnow();
})();
