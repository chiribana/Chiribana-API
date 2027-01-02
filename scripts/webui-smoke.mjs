// Exercise the shipped inline script through its visible controls, without browser dependencies.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import {setImmediate as tick} from 'node:timers/promises';

const html = fs.readFileSync(new URL('../webroot/index.html', import.meta.url), 'utf8');
const code = new vm.Script(html.split('<script>')[1].split('</script>')[0]);
const nav = Array.from(html.matchAll(/data-tab="([^"]+)"/g), m => m[1]);
assert.deepEqual(nav, ['modules', 'settings', 'modules', 'settings']); // Sidebar and tab bar.
assert.deepEqual(Array.from(html.matchAll(/id="panel-([^"]+)"/g), m => m[1]),
  ['modules', 'module-detail', 'settings']);
assert.doesNotMatch(html, /commands\.list|dashboard\.|menu\.get|(?:errors|models|returns)ByName/);
assert.deepEqual(Array.from(html.matchAll(/callApi\('([\w.]+)/g), m => m[1]).sort(),
  ['modules.list', 'status.get', 'system.info', 'update.check']);

class Element {
  children = [];
  handlers = {};
  attributes = new Map();
  classList = {add() {}, remove() {}};
  dataset = {};
  textContent = '';
  hidden = false;
  constructor(id) { this.id = id; }
  addEventListener(event, handler) { this.handlers[event] = handler; }
  setAttribute(name, value) { this.attributes.set(name, value); }
  removeAttribute(name) { this.attributes.delete(name); }
  appendChild(child) { child.parent = this; this.children.push(child); return child; }
  replaceChildren() { this.children.forEach(child => child.parent = null); this.children = []; }
  get isConnected() { return Boolean(this.parent); }
  replaceWith(node) {
    node.parent = this.parent;
    this.parent.children[this.parent.children.indexOf(this)] = node;
    this.parent = null;
  }
  focus() { this.focused = true; }
  find(cls) { return this.all().find(el => el.className === cls); }
  all() { return [this, ...this.children.flatMap(child => child.all())]; }
  text() { return this.all().map(el => el.textContent).join(' '); }
}

const ok = data => JSON.stringify({apiVersion: 1, ok: true, data});
const fail = JSON.stringify({apiVersion: 1, ok: false, error: {code: 'unavailable', message: '暂不可用'}});
const demo = {
  id: 'demo', apiVersion: 1, name: 'Demo', valid: true, enabled: true, version: 'v1', author: 'A',
  errors: [], warnings: [], groups: ['sample'], effectiveCapabilities: ['status'],
  provides: {status: {methods: ['get']}, update: {methods: ['check']}},
};

for (const mode of ['callback', 'promise', 'string']) {
  const elements = new Map(Array.from(html.matchAll(/<[^>]+ id="([^"]+)"[^>]*>/g), ([tag, id]) => {
    const el = new Element(id);
    el.hidden = /\shidden(?:\s|>)/.test(tag);
    return [id, el];
  }));
  function get(id) {
    assert.ok(elements.has(id), 'Missing element: ' + id);
    return elements.get(id);
  }
  const tabs = nav.map(tab => Object.assign(new Element(), {dataset: {tab}}));
  const document = {
    getElementById: get, body: new Element(),
    querySelectorAll: selector => { assert.equal(selector, '[data-tab]'); return tabs; },
    createElement: tag => new Element(tag),
    createElementNS: (_, tag) => new Element(tag),
    createTextNode: text => Object.assign(new Element(), {textContent: text}),
  };
  async function click(el) {
    if (typeof el === 'string') el = get(el);
    assert.ok(el && !el.hidden && !el.disabled);
    document.activeElement = el;
    el.handlers.click({target: el, stopPropagation() {}});
    await tick();
  }
  const commands = [];
  const replies = {
    'modules.list': ok({installedCount: 5, modules: [demo,
      {...demo, id: 'broken', apiVersion: 0, valid: false, errors: ['bad manifest']},
      {...demo, id: 'other', provides: {}}]}),
    'system.info': fail,
    "status.get 'demo'": ok({data: {service: {is_ready: true}}}),
    "update.check 'demo'": ok({data: {updateAvailable: true, latestVersion: 'v2',
      source: 'mirror', changelog: ['first', 'second']}}),
  };
  let deferred;
  const window = {
    requestAnimationFrame: fn => fn(), scrollTo() {},
    ksu: {exec(command, options, callback) {
      const key = command.replace(/^\/data\/adb\/modules\/chiribana_api\/bin\/chiribana-api /, '');
      commands.push(key);
      const stdout = key.startsWith('am start ') ? 'Starting: Intent' : replies[key];
      if (mode === 'promise') return Promise.resolve({errno: 0, stdout});
      if (mode === 'string') return stdout;
      if (deferred) deferred.push(() => window[callback](0, stdout, ''));
      else queueMicrotask(() => window[callback](0, stdout, ''));
    }},
  };
  code.runInNewContext({window, document, HTMLElement: Element, setTimeout, clearTimeout});
  await tick();
  assert.deepEqual(commands, ['modules.list']);
  const list = get('module-groups');
  const detail = get('detail-content');
  assert.match(list.text(), /API 版本无效/);
  assert.equal(get('about-installed').textContent, '5');
  assert.equal(get('about-supported').textContent, '3');
  await click(tabs[1]);
  assert.equal(get('about-version').textContent, '读取失败');
  replies['system.info'] = ok({apiVersion: 1, root: true, version: 'v1.2'});
  await click(tabs[0]);
  await click(tabs[3]);
  assert.equal(get('panel-settings').hidden, false);
  assert.equal(get('about-version').textContent, 'v1.2');
  await click(tabs[2]);
  await click(tabs[1]);
  await click(tabs[0]);
  assert.deepEqual(commands, ['modules.list', 'system.info', 'system.info']);
  await click(list.find('module-row'));
  assert.equal(get('panel-module-detail').hidden, false);
  assert.equal(get('panel-modules').hidden, true);
  assert.match(detail.text(), /service.is ready true/);
  await click('detail-back');
  assert.equal(get('panel-modules').hidden, false);
  assert.equal(detail.text(), '');
  await click(list.all().filter(el => el.className === 'module-row')[1]);
  assert.match(detail.text(), /bad manifest/);
  await click('detail-back');
  assert.deepEqual(commands.slice(3), ["status.get 'demo'"]);

  await click('check-updates-button');
  assert.deepEqual(commands.slice(4), ["update.check 'demo'"]);
  assert.match(get('update-status').textContent, /有更新 1 个/);
  const update = list.find('module-update-button');
  await click(update);
  assert.equal(get('update-backdrop').hidden, false);
  assert.equal(get('update-current-version').textContent, 'v1');
  assert.equal(get('update-latest-version').textContent, 'v2');
  assert.match(get('update-sheet-source').textContent, /镜像源/);
  assert.equal(get('update-sheet-changelog').textContent, 'first\nsecond');
  await click('update-cancel-button');
  assert.equal(get('update-backdrop').hidden, true);
  assert.ok(update.focused);
  replies["update.check 'demo'"] = ok({data: {feed: 'metadata only'}});
  await click('check-updates-button');
  assert.match(get('update-status').textContent, /结果未知 1 个/);
  assert.equal(list.find('module-update-button'), undefined);

  if (mode === 'callback') {
    deferred = [];
    await click(list.find('module-row'));
    await click('detail-back');
    await click(list.find('module-row'));
    deferred.shift()();
    await tick();
    assert.doesNotMatch(detail.text(), /is ready/);
    deferred.shift()();
    await tick();
    assert.match(detail.text(), /is ready/);
    await click('detail-back');
    await click('check-updates-button');
    assert.ok(get('check-updates-button').disabled);
    await click('refresh-button');
    deferred.pop()();
    deferred.pop()();
    await tick();
    assert.equal(get('update-status').hidden, true);
    deferred = null;
  }
  for (const bad of [fail, 'bad json', ok({modules: [null]}), '{"apiVersion":2,"ok":true,"data":{}}']) {
    replies['modules.list'] = bad;
    await click('refresh-button');
    assert.equal(get('modules-error').hidden, false);
    assert.equal(list.text(), '');
    assert.ok(get('check-updates-button').disabled);
  }
  replies['modules.list'] = ok({installedCount: 4, modules: []});
  await click('retry-button');
  assert.equal(get('modules-empty').hidden, false);
  assert.equal(get('about-installed').textContent, '4');
  assert.equal(get('about-supported').textContent, '0');
  await click(tabs[1]);
  await click('update-link-button');
  assert.match(commands.at(-1), /^am start -a android\.intent\.action\.VIEW -d 'https:\/\//);
  assert.ok(!Object.keys(window).some(key => key.startsWith('__chiribana_cb_')));
  console.log('WebUI smoke passed:', mode);
}
