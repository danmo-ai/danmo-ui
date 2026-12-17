import { test } from 'node:test';
import assert from 'node:assert/strict';

class FakeNode {
  constructor(nodeType, value = '') {
    this.nodeType = nodeType;
    this.nodeValue = nodeType === 3 ? value : null;
    this.tagName = '';
    this.childNodes = [];
    this.parentNode = null;
    this.style = {};
    this.attributes = {};
  }
  get textContent() {
    if (this.nodeType === 3) return this.nodeValue || '';
    return this.childNodes.map((child) => child.textContent).join('');
  }
  set textContent(value) {
    if (this.nodeType === 3) {
      this.nodeValue = String(value);
      return;
    }
    this.childNodes = [];
    if (value) this.appendChild(new FakeNode(3, String(value)));
  }
  setAttribute(key, value) {
    this.attributes[key] = String(value);
  }
  getAttribute(key) {
    return Object.prototype.hasOwnProperty.call(this.attributes, key)
      ? this.attributes[key]
      : null;
  }
  appendChild(node) {
    if (node.nodeType === 11) {
      for (const child of node.childNodes.splice(0)) this.appendChild(child);
      return node;
    }
    node.parentNode = this;
    this.childNodes.push(node);
    return node;
  }
  replaceChild(next, old) {
    const index = this.childNodes.indexOf(old);
    assert.ok(index >= 0, 'child exists');
    if (next.nodeType === 11) {
      const children = next.childNodes.splice(0);
      this.childNodes.splice(index, 1, ...children);
      for (const child of children) child.parentNode = this;
    } else {
      next.parentNode = this;
      this.childNodes.splice(index, 1, next);
    }
    old.parentNode = null;
    return old;
  }
  normalize() {
    const merged = [];
    for (const child of this.childNodes) {
      const last = merged[merged.length - 1];
      if (last && last.nodeType === 3 && child.nodeType === 3) {
        last.nodeValue += child.nodeValue || '';
      } else {
        merged.push(child);
      }
    }
    for (const child of merged) child.parentNode = this;
    this.childNodes = merged;
  }
  scrollIntoView() {
    this.scrolled = true;
  }
}

const body = new FakeNode(1);
body.tagName = 'BODY';
globalThis.window = globalThis;
globalThis.document = {
  body,
  createElement: (tag) => {
    const node = new FakeNode(1);
    node.tagName = tag.toUpperCase();
    return node;
  },
  createTextNode: (text) => new FakeNode(3, text),
  createDocumentFragment: () => new FakeNode(11),
};

const paragraph = document.createElement('p');
paragraph.textContent = 'Hello hello HELLO';
const span = document.createElement('span');
span.textContent = 'world hello';
const script = document.createElement('script');
script.textContent = 'hello ignored';
body.appendChild(paragraph);
body.appendChild(span);
body.appendChild(script);

await import(new URL('../src/find.js', import.meta.url).href);

const marks = () => {
  const found = [];
  const visit = (node) => {
    if (node.nodeType === 1 && node.tagName === 'MARK') found.push(node);
    for (const child of node.childNodes) visit(child);
  };
  visit(body);
  return found;
};

test('queries wrap case-insensitive matches and skip scripts', () => {
  const first = window.__danmoFind.query('hello', false);
  assert.deepEqual(first, { index: 0, total: 4 });
  assert.equal(body.textContent, 'Hello hello HELLOworld hellohello ignored');
  assert.equal(marks().length, 4);
  assert.equal(marks()[0].scrolled, true);
  assert.equal(marks()[0].getAttribute('data-danmo-find'), '');
});

test('stepping cycles through matches and scrolls the active one', () => {
  const next = window.__danmoFind.step(1);
  assert.deepEqual(next, { index: 1, total: 4 });
  assert.equal(marks()[1].scrolled, true);
  const previous = window.__danmoFind.step(-1);
  assert.deepEqual(previous, { index: 0, total: 4 });
  const wrapped = window.__danmoFind.step(-1);
  assert.deepEqual(wrapped, { index: 3, total: 4 });
});

test('clearing restores text nodes and empty queries clear highlights', () => {
  const empty = window.__danmoFind.query('', false);
  assert.deepEqual(empty, { index: -1, total: 0 });
  assert.equal(marks().length, 0);
  assert.equal(body.textContent, 'Hello hello HELLOworld hellohello ignored');
  const second = window.__danmoFind.query('world', true);
  assert.deepEqual(second, { index: 0, total: 1 });
  assert.equal(marks().length, 1);
  window.__danmoFind.clear();
  assert.equal(marks().length, 0);
  assert.equal(body.textContent, 'Hello hello HELLOworld hellohello ignored');
});

test('case-sensitive search matches exact casing only', () => {
  const sensitive = window.__danmoFind.query('HELLO', false, true);
  assert.deepEqual(sensitive, { index: 0, total: 1 });
  const empty = window.__danmoFind.query('HeLLo', false, true);
  assert.deepEqual(empty, { index: -1, total: 0 });
  window.__danmoFind.clear();
});
