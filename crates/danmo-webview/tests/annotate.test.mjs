import { test } from 'node:test';
import assert from 'node:assert/strict';

class FakeElement {
  constructor(tag) {
    this.tagName = tag.toUpperCase();
    this.nodeType = 1;
    this.style = {};
    this.attributes = {};
    this.children = [];
    this.parentElement = null;
    this.classList = [];
    this.id = '';
    this.textContent = '';
    this.innerText = '';
  }
  setAttribute(key, value) {
    this.attributes[key] = String(value);
  }
  getAttribute(key) {
    return Object.prototype.hasOwnProperty.call(this.attributes, key)
      ? this.attributes[key]
      : null;
  }
  append(...nodes) {
    for (const node of nodes) {
      node.parentElement = this;
      this.children.push(node);
    }
  }
  appendChild(node) {
    this.append(node);
    return node;
  }
  closest(selector) {
    if (selector !== '[data-danmo-annotate]') return null;
    for (let node = this; node; node = node.parentElement) {
      if (node.getAttribute && node.getAttribute('data-danmo-annotate')) return node;
    }
    return null;
  }
  getBoundingClientRect() {
    return { left: 10, top: 20, width: 80, height: 30 };
  }
  scrollIntoView() {}
}

const html = new FakeElement('html');
const body = new FakeElement('body');
html.appendChild(body);
const listeners = new Map();
const queried = new Map();
const messages = [];

globalThis.window = globalThis;
globalThis.Element = FakeElement;
globalThis.innerWidth = 1280;
globalThis.innerHeight = 800;
globalThis.scrollX = 0;
globalThis.scrollY = 5;
globalThis.CSS = { escape: (value) => String(value).replace(/ /g, '\\ ') };
globalThis.document = {
  documentElement: html,
  body,
  createElement: (tag) => new FakeElement(tag),
  addEventListener: (type, fn) => listeners.set(type, fn),
  querySelector: (selector) => queried.get(selector) || null,
  elementFromPoint: () => globalThis.__pickTarget || null,
};
globalThis.addEventListener = () => {};
globalThis.ipc = { postMessage: (raw) => messages.push(JSON.parse(raw)) };
globalThis.__DANMO_ANNOTATE_TEST__ = true;

await import(new URL('../src/annotate.js', import.meta.url).href);
const helpers = globalThis.__danmoAnnotateTest;

test('selector prefers ids and test ids, then nested paths', () => {
  const save = new FakeElement('button');
  save.setAttribute('data-testid', 'save');
  assert.equal(helpers.selector(save), '[data-testid="save"]');

  const idNode = new FakeElement('div');
  idNode.id = 'main';
  assert.equal(helpers.selector(idNode), '#main');

  const parent = new FakeElement('div');
  const first = new FakeElement('button');
  const second = new FakeElement('button');
  parent.append(first, second);
  assert.equal(helpers.selector(second), 'div > button:nth-of-type(2)');
});

test('describe summarizes tag, id, classes and role', () => {
  const el = new FakeElement('button');
  el.classList = ['primary', 'wide', 'extra'];
  el.setAttribute('role', 'switch');
  assert.equal(helpers.describe(el), 'button.primary.wide [switch]');
  const withId = new FakeElement('section');
  withId.id = 'hero';
  assert.equal(helpers.describe(withId), 'section#hero');
});

test('fade converts accent colours to translucent rgba', () => {
  assert.equal(helpers.fade('#ff0000'), 'rgba(255,0,0,0.28)');
  assert.equal(helpers.fade('not-a-color'), 'rgba(59, 130, 246, 0.28)');
});

test('picking an element posts a pick payload and locks the overlay', () => {
  const target = new FakeElement('button');
  target.setAttribute('data-testid', 'checkout');
  target.innerText = '  Pay   now  ';
  globalThis.__pickTarget = target;
  window.__danmoAnnotate(true, { accent: '#123456', dark: false });
  const click = listeners.get('click');
  assert.ok(click, 'annotate registers capture listeners');
  click({
    clientX: 20,
    clientY: 30,
    preventDefault() {},
    stopPropagation() {},
  });
  assert.equal(messages.length, 1);
  const payload = messages[0];
  assert.equal(payload.type, 'pick');
  assert.equal(payload.selector, '[data-testid="checkout"]');
  assert.equal(payload.label, 'button');
  assert.equal(payload.text, 'Pay now');
  assert.deepEqual(payload.rect, [10, 25, 80, 30]);
});

test('escape cancels picking and highlight helpers stay tolerant', () => {
  const keydown = listeners.get('keydown');
  keydown({
    key: 'Escape',
    preventDefault() {},
    stopPropagation() {},
  });
  assert.ok(messages.some((item) => item.type === 'cancel'));
  const highlighted = new FakeElement('div');
  highlighted.id = 'target';
  queried.set('#target', highlighted);
  window.__danmoHighlight('#target', false);
  window.__danmoHighlight('[broken', false);
  window.__danmoClearHighlight();
});
