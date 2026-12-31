(() => {
  if (window.__danmoAnnotate) return;

  const prefersReducedMotion =
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  const state = {
    active: false,
    locked: false,
    accent: '#3b82f6',
    dark: true,
    target: null,
    ringTarget: null
  };

  const px = (value) => Math.round(value * 100) / 100 + 'px';
  const clamp = (value, min, max) => Math.min(Math.max(value, min), max);
  const own = (node) => !!(node && node.closest && node.closest('[data-danmo-annotate]'));

  const escapeIdent = (value) =>
    window.CSS && CSS.escape ? CSS.escape(value) : String(value).replace(/[^a-zA-Z0-9_-]/g, '\\$&');
  const escapeAttr = (value) => String(value).replace(/["\\]/g, '\\$&');

  // --- layers -------------------------------------------------------------
  // One scrim: the spotlight's huge box-shadow dims everything outside the
  // hovered element, so no extra full-page layer has to be kept in sync.
  const spotlight = document.createElement('div');
  spotlight.setAttribute('data-danmo-annotate', 'spotlight');
  Object.assign(spotlight.style, {
    position: 'fixed',
    left: '0px',
    top: '0px',
    width: '0px',
    height: '0px',
    border: '1.5px solid',
    borderRadius: '3px',
    boxShadow: '0 0 0 9999px rgba(8, 10, 16, 0.42)',
    transition: prefersReducedMotion
      ? 'none'
      : 'left 70ms ease, top 70ms ease, width 70ms ease, height 70ms ease',
    pointerEvents: 'none',
    display: 'none'
  });

  const meta = document.createElement('div');
  meta.setAttribute('data-danmo-annotate', 'meta');
  Object.assign(meta.style, {
    position: 'fixed',
    display: 'none',
    maxWidth: '320px',
    overflow: 'hidden',
    textOverflow: 'ellipsis',
    whiteSpace: 'nowrap',
    padding: '1px 6px',
    borderRadius: '4px',
    font: '11px/16px ui-monospace, SFMono-Regular, Menlo, monospace',
    color: '#fff',
    pointerEvents: 'none'
  });

  const hint = document.createElement('div');
  hint.setAttribute('data-danmo-annotate', 'hint');
  Object.assign(hint.style, {
    position: 'fixed',
    left: '50%',
    top: '10px',
    transform: 'translateX(-50%)',
    display: 'none',
    alignItems: 'center',
    gap: '8px',
    padding: '5px 10px',
    borderRadius: '6px',
    background: 'rgba(17, 19, 24, 0.92)',
    border: '1px solid rgba(255, 255, 255, 0.14)',
    boxShadow: '0 8px 16px rgba(0, 0, 0, 0.28)',
    font: '12px/18px -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif',
    color: '#f4f5f8',
    pointerEvents: 'none'
  });
  const hintText = document.createElement('span');
  const hintKey = document.createElement('span');
  Object.assign(hintKey.style, {
    padding: '0 4px',
    borderRadius: '3px',
    background: 'rgba(255, 255, 255, 0.14)',
    font: '11px/16px ui-monospace, SFMono-Regular, Menlo, monospace'
  });
  hint.append(hintText, hintKey);

  // Persistent ring for a saved annotation the person points at in the panel.
  const ring = document.createElement('div');
  ring.setAttribute('data-danmo-annotate', 'ring');
  Object.assign(ring.style, {
    position: 'fixed',
    display: 'none',
    borderRadius: '3px',
    pointerEvents: 'none',
    transition: prefersReducedMotion
      ? 'none'
      : 'left 90ms ease, top 90ms ease, width 90ms ease, height 90ms ease'
  });

  const host = document.createElement('div');
  host.setAttribute('data-danmo-annotate', 'host');
  Object.assign(host.style, {
    position: 'fixed',
    inset: '0px',
    zIndex: '2147483647',
    pointerEvents: 'none'
  });
  host.append(spotlight, meta, ring, hint);

  const mount = () => {
    const parent = document.body || document.documentElement;
    if (parent && host.parentElement !== parent) parent.appendChild(host);
  };
  mount();

  // --- theme --------------------------------------------------------------
  function paint() {
    spotlight.style.borderColor = state.accent;
    meta.style.background = state.accent;
    ring.style.border = '2px solid ' + state.accent;
    ring.style.boxShadow = '0 0 0 3px ' + fade(state.accent);
    if (state.dark) {
      hint.style.background = 'rgba(17, 19, 24, 0.92)';
      hint.style.color = '#f4f5f8';
      hint.style.borderColor = 'rgba(255, 255, 255, 0.14)';
      hintKey.style.background = 'rgba(255, 255, 255, 0.14)';
      meta.style.color = '#fff';
    } else {
      hint.style.background = 'rgba(255, 255, 255, 0.96)';
      hint.style.color = '#1c1d21';
      hint.style.borderColor = 'rgba(15, 17, 21, 0.12)';
      hintKey.style.background = 'rgba(15, 17, 21, 0.08)';
      meta.style.color = '#fff';
    }
  }

  function fade(color) {
    const hex = String(color).replace('#', '');
    if (hex.length !== 6) return 'rgba(59, 130, 246, 0.28)';
    const value = parseInt(hex, 16);
    return 'rgba(' + ((value >> 16) & 255) + ',' + ((value >> 8) & 255) + ',' + (value & 255) + ',0.28)';
  }

  // --- geometry -----------------------------------------------------------
  function boxFor(el) {
    const rect = el.getBoundingClientRect();
    return { left: rect.left, top: rect.top, width: rect.width, height: rect.height };
  }

  function place(layer, box) {
    layer.style.left = px(box.left);
    layer.style.top = px(box.top);
    layer.style.width = px(box.width);
    layer.style.height = px(box.height);
  }

  function describe(el) {
    if (!(el instanceof Element)) return '';
    let text = el.tagName.toLowerCase();
    if (el.id) text += '#' + el.id;
    else if (el.classList && el.classList.length) {
      text += '.' + Array.from(el.classList).slice(0, 2).join('.');
    }
    const role = el.getAttribute('role');
    if (role && !text.includes(':')) text += ' [' + role + ']';
    return text.slice(0, 120);
  }

  function selector(el) {
    if (!(el instanceof Element)) return '';
    if (el.id) return '#' + escapeIdent(el.id);
    const testId = el.getAttribute('data-testid') || el.getAttribute('data-test-id') || el.getAttribute('data-test');
    if (testId) return '[data-testid="' + escapeAttr(testId) + '"]';
    const parts = [];
    let node = el;
    while (node && node.nodeType === 1 && node !== document.documentElement && parts.length < 6) {
      let part = node.tagName.toLowerCase();
      if (node.id) {
        parts.unshift('#' + escapeIdent(node.id));
        break;
      }
      const parent = node.parentElement;
      if (parent) {
        const same = Array.from(parent.children).filter((child) => child.tagName === node.tagName);
        if (same.length > 1) part += ':nth-of-type(' + (same.indexOf(node) + 1) + ')';
      }
      parts.unshift(part);
      node = parent;
    }
    return parts.join(' > ');
  }

  function showSpotlight(el, locked) {
    if (!(el instanceof Element) || own(el) || el === document.documentElement) return;
    const box = boxFor(el);
    place(spotlight, box);
    spotlight.style.display = 'block';

    const label = describe(el);
    if (label) {
      meta.textContent = label + '  ' + Math.round(box.width) + '×' + Math.round(box.height);
      meta.style.display = 'block';
      const top = box.top >= 22 ? box.top - 21 : Math.min(box.top + 4, window.innerHeight - 22);
      meta.style.top = px(Math.max(2, top));
      meta.style.left = px(clamp(box.left, 2, Math.max(2, window.innerWidth - 160)));
    } else {
      meta.style.display = 'none';
    }
    state.target = locked ? el : null;
  }

  function clearSpotlight() {
    spotlight.style.display = 'none';
    meta.style.display = 'none';
    state.target = null;
  }

  function showHint(text, key) {
    hintText.textContent = text;
    hintKey.textContent = key;
    hintKey.style.display = key ? '' : 'none';
    hint.style.display = 'flex';
  }

  function lockTo(el) {
    state.locked = true;
    state.target = el;
    showSpotlight(el, true);
    showHint('已选中元素 · 在面板中写批注', 'Esc 取消');
  }

  function release() {
    state.active = false;
    state.locked = false;
    state.target = null;
    clearSpotlight();
    clearRing();
    hint.style.display = 'none';
    document.documentElement.style.cursor = '';
  }

  // --- messaging ----------------------------------------------------------
  function send(payload) {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }

  function pick(el) {
    const rect = el.getBoundingClientRect();
    // The picker's own hint sits inside <body>; hide it while reading text so
    // picking an ancestor never yields the "click an element" hint as content.
    const wasVisible = host.style.display;
    host.style.display = 'none';
    const text = (el.innerText || el.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 240);
    host.style.display = wasVisible;
    send({
      type: 'pick',
      selector: selector(el),
      label: describe(el),
      text,
      rect: [rect.left + window.scrollX, rect.top + window.scrollY, rect.width, rect.height]
    });
    lockTo(el);
  }

  // --- input --------------------------------------------------------------
  function elementAt(x, y) {
    const el = document.elementFromPoint(x, y);
    if (!(el instanceof Element) || own(el)) return null;
    if (el === document.documentElement || el === document.body) return null;
    return el;
  }

  document.addEventListener(
    'pointermove',
    (event) => {
      if (!state.active || state.locked) return;
      const el = elementAt(event.clientX, event.clientY);
      if (el) showSpotlight(el, false);
      else clearSpotlight();
    },
    true
  );

  document.addEventListener(
    'pointerdown',
    (event) => {
      if (!state.active) return;
      event.preventDefault();
      event.stopPropagation();
    },
    true
  );

  document.addEventListener(
    'click',
    (event) => {
      if (!state.active) return;
      const el = elementAt(event.clientX, event.clientY);
      if (!el || own(el)) return;
      event.preventDefault();
      event.stopPropagation();
      if (state.locked) return;
      pick(el);
    },
    true
  );

  document.addEventListener(
    'keydown',
    (event) => {
      if (state.active && event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        send({ type: 'cancel' });
        release();
      }
    },
    true
  );

  const reposition = () => {
    if (state.target && state.target.isConnected) showSpotlight(state.target, true);
    if (state.ringTarget && state.ringTarget.isConnected) place(ring, boxFor(state.ringTarget));
  };
  document.addEventListener('scroll', reposition, true);
  window.addEventListener('resize', reposition);
  window.addEventListener('load', mount);

  // --- ring for saved annotations ----------------------------------------
  function clearRing() {
    ring.style.display = 'none';
    state.ringTarget = null;
  }

  window.__danmoHighlight = (selectorText, scroll) => {
    let el = null;
    try {
      el = document.querySelector(selectorText);
    } catch (error) {
      el = null;
    }
    if (!el) {
      clearRing();
      return;
    }
    if (scroll) el.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'smooth' });
    place(ring, boxFor(el));
    ring.style.display = 'block';
    state.ringTarget = el;
  };

  window.__danmoClearHighlight = clearRing;

  window.__danmoAnnotate = (on, options) => {
    if (options && typeof options === 'object') {
      if (typeof options.accent === 'string' && options.accent) state.accent = options.accent;
      if (typeof options.dark === 'boolean') state.dark = options.dark;
    }
    paint();
    if (!on) {
      release();
      return;
    }
    state.active = true;
    state.locked = false;
    clearRing();
    showHint('点击页面元素添加批注', 'Esc 取消');
    document.documentElement.style.cursor = 'crosshair';
    const el = elementAt(window.innerWidth / 2, window.innerHeight / 2);
    if (el) showSpotlight(el, false);
  };
  // Pure helpers exposed for the Node test harness (inactive in the webview).
  if (typeof globalThis !== 'undefined' && globalThis.__DANMO_ANNOTATE_TEST__) {
    globalThis.__danmoAnnotateTest = { selector, describe, fade };
  }
})();
