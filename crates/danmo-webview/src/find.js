(() => {
  if (window.__danmoFind) return;

  const MAX_MATCHES = 500;
  let marks = [];
  let current = -1;

  const styleMark = (mark, active) => {
    mark.style.background = active ? '#f59e0b' : '#fde68a';
    mark.style.color = '#111827';
    mark.style.borderRadius = '2px';
    mark.style.padding = '0';
    mark.style.outline = active ? '2px solid #ea580c' : 'none';
  };

  const result = () => ({ index: current, total: marks.length });

  const clear = () => {
    for (const mark of marks) {
      const parent = mark.parentNode;
      if (!parent) continue;
      const text = document.createTextNode(mark.textContent || '');
      parent.replaceChild(text, mark);
      if (parent.normalize) parent.normalize();
    }
    marks = [];
    current = -1;
  };

  const highlight = (scroll) => {
    for (let i = 0; i < marks.length; i += 1) {
      const mark = marks[i];
      const active = i === current;
      styleMark(mark, active);
      if (active && scroll && mark.scrollIntoView) {
        mark.scrollIntoView({ block: 'center', inline: 'nearest' });
      }
    }
  };

  const collectTextNodes = (root, out) => {
    if (!root) return out;
    const children = root.childNodes || [];
    for (const node of children) {
      if (node.nodeType === 3) {
        if (node.nodeValue && node.nodeValue.trim()) out.push(node);
      } else if (node.nodeType === 1) {
        const tag = (node.tagName || '').toLowerCase();
        if (!['script', 'style', 'noscript', 'textarea', 'input', 'select', 'option'].includes(tag)) {
          collectTextNodes(node, out);
        }
      }
    }
    return out;
  };

  const intervals = (text, needle, caseSensitive) => {
    if (!text || !needle) return [];
    const lower = caseSensitive ? text : text.toLocaleLowerCase();
    const target = caseSensitive ? needle : needle.toLocaleLowerCase();
    if (!target) return [];
    const found = [];
    let from = 0;
    while (from <= lower.length - target.length) {
      const at = lower.indexOf(target, from);
      if (at < 0) break;
      found.push([at, at + target.length]);
      from = at + Math.max(target.length, 1);
      if (found.length >= MAX_MATCHES) break;
    }
    return found;
  };

  const query = (text, backwards, caseSensitive) => {
    clear();
    const needle = String(text || '');
    if (!needle || !document.body) return result();
    const pending = [];
    for (const node of collectTextNodes(document.body, [])) {
      if (pending.length >= MAX_MATCHES) break;
      const raw = node.nodeValue || '';
      const ranges = intervals(raw, needle, !!caseSensitive);
      if (ranges.length) pending.push([node, raw, ranges]);
    }
    for (const [node, raw, ranges] of pending) {
      const parent = node.parentNode;
      if (!parent) continue;
      const fragment = document.createDocumentFragment();
      let cursor = 0;
      for (const [start, end] of ranges) {
        if (marks.length >= MAX_MATCHES) break;
        if (start > cursor) fragment.appendChild(document.createTextNode(raw.slice(cursor, start)));
        const mark = document.createElement('mark');
        mark.setAttribute('data-danmo-find', '');
        mark.textContent = raw.slice(start, end);
        styleMark(mark, false);
        fragment.appendChild(mark);
        marks.push(mark);
        cursor = end;
      }
      if (cursor < raw.length) fragment.appendChild(document.createTextNode(raw.slice(cursor)));
      parent.replaceChild(fragment, node);
    }
    if (!marks.length) {
      current = -1;
      return result();
    }
    current = backwards ? marks.length - 1 : 0;
    highlight(true);
    return result();
  };

  const step = (delta) => {
    if (!marks.length) return result();
    const direction = delta < 0 ? -1 : 1;
    current = (current + direction + marks.length) % marks.length;
    highlight(true);
    return result();
  };

  window.__danmoFind = {
    query,
    step,
    clear,
    result: () => {
      highlight(false);
      return result();
    }
  };
})();