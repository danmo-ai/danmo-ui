(() => {
  if (window.__danmoAnnotate) return;
  const state = { active: false };
  const overlay = document.createElement('div');
  overlay.setAttribute('data-danmo-annotate', 'true');
  Object.assign(overlay.style, {
    position: 'fixed',
    pointerEvents: 'none',
    zIndex: '2147483647',
    border: '2px solid #3b82f6',
    background: 'rgba(59,130,246,0.08)',
    borderRadius: '4px',
    display: 'none',
    transition: 'all 60ms linear'
  });
  document.documentElement.appendChild(overlay);

  const escape = (value) => (window.CSS && CSS.escape ? CSS.escape(value) : value.replace(/[^a-zA-Z0-9_-]/g, '\\$&'));
  function selector(el) {
    if (!(el instanceof Element)) return '';
    if (el.id) return '#' + escape(el.id);
    const parts = [];
    let node = el;
    while (node && node.nodeType === 1 && node !== document.body) {
      let part = node.tagName.toLowerCase();
      const parent = node.parentElement;
      if (parent) {
        const same = Array.from(parent.children).filter((child) => child.tagName === node.tagName);
        if (same.length > 1) part += ':nth-of-type(' + (same.indexOf(node) + 1) + ')';
      }
      parts.unshift(part);
      node = node.parentElement;
    }
    return 'body > ' + parts.join(' > ');
  }
  function label(el) {
    if (!(el instanceof Element)) return '';
    let text = el.tagName.toLowerCase();
    if (el.id) text += '#' + el.id;
    else if (el.classList && el.classList.length) text += '.' + Array.from(el.classList).slice(0, 2).join('.');
    return text.slice(0, 120);
  }
  function send(payload) {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }
  function place(el) {
    const rect = el.getBoundingClientRect();
    Object.assign(overlay.style, {
      left: rect.left + 'px',
      top: rect.top + 'px',
      width: rect.width + 'px',
      height: rect.height + 'px',
      display: 'block'
    });
    return rect;
  }
  document.addEventListener('mousemove', (event) => {
    if (!state.active) return;
    const el = event.target;
    if (el instanceof Element && el !== overlay) place(el);
  }, true);
  document.addEventListener('click', (event) => {
    if (!state.active) return;
    const el = event.target;
    if (!(el instanceof Element) || el === overlay) return;
    event.preventDefault();
    event.stopPropagation();
    const rect = place(el);
    const text = (el.innerText || el.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 240);
    send({
      type: 'pick',
      selector: selector(el),
      label: label(el),
      text,
      rect: [rect.left + window.scrollX, rect.top + window.scrollY, rect.width, rect.height]
    });
  }, true);
  document.addEventListener('keydown', (event) => {
    if (state.active && event.key === 'Escape') send({ type: 'cancel' });
  }, true);
  window.__danmoAnnotate = (on) => {
    state.active = !!on;
    if (!on) overlay.style.display = 'none';
    document.documentElement.style.cursor = on ? 'crosshair' : '';
  };
})();