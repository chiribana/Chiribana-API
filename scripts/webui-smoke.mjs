// No browser dependencies. Exercise the actual inline script against both WebUI bridge shapes.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import {setImmediate as tick} from 'node:timers/promises';

const html = fs.readFileSync(new URL('../webroot/index.html', import.meta.url), 'utf8');
const code = html.split('<script>')[1].split('</script>')[0];

class Element {
  children = [];
  handlers = {};
  classList = {add() {}, remove() {}, toggle() {}};
  dataset = {};
  constructor(id) { this.id = id; }
  addEventListener(event, handler) { this.handlers[event] = handler; }
  attributes = new Map();
  setAttribute(name,value) { this.attributes.set(name,value); }
  getAttribute(name) { return this.attributes.get(name); }
  removeAttribute() {}
  append(...children) { this.children.push(...children); }
  appendChild(child) { this.append(child); return child; }
  replaceChildren(...children) { this.children = children; }
}

for (const callback of [false, true]) {
  const elements = new Map(Array.from(html.matchAll(/ id="([^"]+)"/g), ([, id]) => [id, new Element(id)]));
  const document = Object.assign(new Element(), {
    getElementById: id => elements.get(id),
    querySelectorAll: () => [],
    createElement: tag => new Element(tag),
    createElementNS: (_, tag) => new Element(tag),
    body: new Element(),
  });
  const commands = [];
  let confirmed = false;
  let legacy = false;
  let noDiff = false;
  let catalogWire;
  function all(root) { return [root, ...root.children.flatMap(all)]; }
  async function click(label, root = 'centers') {
    const button = all(elements.get(root)).find(e => e.id === 'button' && e.textContent === label);
    assert.ok(button, 'missing ' + label);
    await button.handlers.click();
    await tick();
  }
  const inventory = JSON.parse(fs.readFileSync(new URL('../spec/commands.json', import.meta.url), 'utf8'))
    .map(({handler,registry,governance,sdkGuard,legacyArityError,...row})=>row);
  const replies = {
    'commands.list': {scope:'management',requiresRoot:true,count:inventory.length,commands:inventory},
    'system.info': {apiVersion: 1, root: true},
    'modules.list': {modules: [{id:'demo', apiVersion:1, valid:true, enabled:true, warnings:[],
      provides:{update:{methods:['check']}}}]},
    'groups.list': {groups:[{id:'vendor:group.demo', title:'Demo', members:['demo'], description:''}]},
    'zygisk.status': {preServerSpecialize:'unknown'},
    'zygisk.plan': {conflictCount:0, targets:[]},
    "menu.get 'vendor:group.demo'": {sections:[{kind:'page-header', title:'Example'},
      {id:'settings', items:[
        {id:'flag', key:'flag', module:'demo', widget:'switch', reversible:true, value:false},
        {id:'size',key:'size',module:'demo',widget:'number',reversible:true,value:4},
        {id:'history', module:'demo', widget:'history'},
        ...['logs','storage','backup','update'].map(tool=>({id:tool,widget:'module-tools',module:'demo',tool,
          keys:['flag'],methods:['read','export','check']})),
      ]}]},
    "config.transaction 'demo' '{\"flag\":true}'": {revision:2, changed:true},
    "config.history 'demo'": {revision:2,history:[{keys:['flag'],stage:'committed',revision:2}]},
    "config.rollback 'demo' '2'": {revision:3,reverted:2},
    "config.snapshot 'demo'": {module:'demo',revision:3,schemaVersion:1,values:{flag:false,size:4}},
    "config.commit 'demo' '{\"module\":\"demo\",\"revision\":3,\"schemaVersion\":1,\"values\":{\"flag\":false,\"size\":4}}' '{\"flag\":true,\"size\":7}'": {revision:4},
    'diagnostics.summary': {modules:1,providers:1,servicePlan:{order:['demo'],issues:[]},issues:[]},
    "storage.info 'demo'":{revision:1,usedBytes:4,quotaBytes:262144,maxKeys:128,keys:['pref']},
    "logs.query 'demo' 'debug' '0' '256'":{entries:[{timeMs:1,level:'warn',message:'sample',fields:{}}]},
    "logs.export 'demo' 'debug' '0' '256'":{jsonl:'{}\n'},
    "logs.tail 'demo' '80'":{lines:['sample']},
    "backup.export 'demo'":{data:{format:1}},
    "backup.create 'demo' 'flag'":{body:'demo'},
    "backup.verify 'demo' '{\"body\":\"demo\"}'":{keys:['flag'],schemaVersion:1},
    "backup.preview 'demo' '{\"body\":\"demo\"}' 'flag'":{snapshot:{revision:1},changes:[{key:'flag',before:false,after:true}]},
    "backup.apply 'demo' '{\"body\":\"demo\"}' '{\"revision\":1}' 'flag'":{revision:2},
    'services.list': {services:[{module:'demo',valid:true,probe:{capability:'status',method:'get'},actions:['reload']}]},
    "services.health 'demo'": {healthy:false,reachable:true,elapsedMs:5},
    "services.reload 'demo'": {},
    "tasks.start 'demo' 'status' 'get'": {id:8},
    'tasks.list': {tasks:[{id:7,job:{kind:'dispatch'},progress:42,state:'running'},
      {id:6,job:{kind:'provider',module:'demo',capability:'status',method:'get'},progress:100,state:'succeeded'}]},
    "tasks.get '6'": {result:{data:{healthy:false}}},
    "tasks.cancel '7'": {},
    'events.summary': {counts:{pending:1,dead:1,delivered:1,confirmed:0},
      dead:[{seq:4,event:'demo:change',attempts:3}],delivered:[{seq:3,event:'demo:ready'}]},
    "events.retryDead '4'": {},
    "events.ack '3'": {},
    'events.dispatchAsync': {id:9},
    "update.check 'demo'": {data:{feed:'metadata only'}},
  };
  const plan = {id:1,spec:{module:'demo',capability:'status',method:'get',everySec:60},nextMs:1234,last:'created'};
  const metrics = {enabled:false,samples:1,capacity:256,groups:[{operation:'cli:modules.list',calls:1,successRate:1,timeouts:0,p95Us:25}]};
  const move = keys => Object.fromEntries(keys.map(k => {
    const value = replies[k];
    delete replies[k];
    return [k,value];
  }));
  replies['dashboard.snapshot'] = move(['modules.list','groups.list','system.info','zygisk.status','zygisk.plan']);
  const sections = move(['diagnostics.summary','services.list','tasks.list','events.summary']);
  sections['metrics.summary'] = metrics;
  sections['scheduler.list'] = {plans:[plan]};
  replies['dashboard.runtime'] = Object.fromEntries(Object.entries(sections).map(([k,data])=>[k,{data}]));
  Object.assign(replies, {
    'governance.report': {
      permissions:{modules:[{strict:true,module:'demo',valid:true,providers:{
        example:{methods:['get','other'],version:'1'},logs:{methods:['read'],version:'1'}}}],warnings:[{module:'demo',code:'unversioned',capability:'example'}]},
      dependencies:{order:['demo'],cycles:[['a','b','a']],edges:[],blocked:[]},
      contracts:{declaredMethods:3,covered:1,modules:[{module:"demo",declaredMethods:3,covered:1,unversionedProviders:1}],contracts:[{module:'demo',capability:'example',method:'get',
        contract:{args:[],result:'object',deprecated:true}}]},
    },
    'metrics.enable':{},'metrics.disable':{},'metrics.clear':{},'scheduler.tick':{},
    "scheduler.pause '1'":{}, "scheduler.resume '1'":{}, "scheduler.remove '1'":{},
    ["scheduler.create '" + JSON.stringify(plan.spec) + "'"]:{id:1},
  });
  const storage = new Map();
  const window = {localStorage:{
    getItem:key=>storage.get(key) || null, setItem:(key,value)=>storage.set(key,value),
    removeItem:key=>storage.delete(key)
  },confirm: () => confirmed, scrollTo() {}, ksu: {
    exec(line, options, name) {
      const command = line.slice(line.indexOf(' ') + 1);
      commands.push(command);
      assert.ok(Object.hasOwn(replies, command), command);
      const reply = command === 'commands.list' && catalogWire ? catalogWire : (legacy && (command.startsWith('dashboard.') || command === 'governance.report' || command === 'commands.list')) || (noDiff && command.startsWith('contracts.diff '))
        ? JSON.stringify({apiVersion:1, ok:false, error:{code:'method_not_found',message:'old CLI'}})
        : JSON.stringify({apiVersion:1, ok:true, data:replies[command]});
      if (callback) { window[name](0, reply, ''); return; }
      return reply;
    },
  }};
  vm.runInNewContext(code, {window, document, setTimeout, clearTimeout, TextEncoder});
  await tick();
  assert.equal(elements.get('modules-error').hidden, true, elements.get('modules-error-detail')?.textContent);
  assert.equal(elements.get('zygisk-summary').children.length, 2);
  assert.deepEqual(commands,['dashboard.snapshot']);
  elements.get('menu-hosts').children[0].children[0].handlers.click();
  await tick();
  assert.equal(elements.get('menu-detail-title').textContent, 'Example');
  elements.get('check-updates-button').handlers.click();
  await tick();
  assert.match(elements.get('update-status').textContent, /结果未知 1/);
  const detail = 'menu-detail-content';
  const toggle = all(elements.get(detail)).find(e => e.className === 'switch');
  assert.ok(toggle);
  const old = commands.length;
  toggle.handlers.click();
  await tick();
  assert.equal(commands.length, old);
  confirmed = true;
  toggle.handlers.click();
  await tick();
  await click('查看配置历史', detail);
  await click('撤销 #2', detail);
  for (const label of ['查看用量','查询日志','导出 JSONL','读取模块日志','查询版本','导出模块原始备份','生成设置备份','校验备份','预览恢复']) {
    await click(label,detail);
  }
  confirmed=false;
  await click('确认恢复',detail);
  assert.equal(commands.filter(c=>c.startsWith('backup.apply ')).length,0);
  confirmed=true;
  await click('确认恢复',detail);
  await click('确认恢复',detail);
  assert.equal(commands.filter(c=>c.startsWith('backup.apply ')).length,1);
  await click('批量编辑', detail);
  const staged = all(elements.get(detail));
  const baseline = commands.length;
  staged.find(e => e.className === 'switch').handlers.click();
  const number = staged.find(e => e.type === 'number');
  number.value = '7';
  number.handlers.change();
  confirmed = false;
  await click('提交更改', detail);
  await click('退出编辑', detail);
  assert.equal(commands.length,baseline);
  confirmed = true;
  await click('提交更改', detail);
  assert.equal(commands.filter(c => c.startsWith('config.commit ')).length,1);
  await elements.get('centers-refresh').handlers.click();
  assert.ok(all(elements.get('centers')).some(e => e.textContent?.includes('42%')));
  assert.ok(!commands.includes('governance.report'));
  await click('检查接口与权限');
  for (const phrase of ['a → b → a', '已废弃', '1 / 3 个方法', '版本未声明', 'demo · 契约覆盖', '未声明规范版本的提供方 1 个']) {
    assert.ok(all(elements.get('centers')).some(e=>e.textContent?.includes(phrase)),phrase);
  }
  const centerNodes = () => all(elements.get('centers'));
  const contains = phrase => centerNodes().some(e=>e.textContent?.includes(phrase));
  const tools = () => centerNodes().find(e=>e.className === 'audit-tools').children;
  assert.ok(!commands.includes('commands.list'));
  for (const raw of ['{', '{"apiVersion":1,"ok":true,"data":{},"error":null}',
      '{"apiVersion":1,"ok":false,"error":{"code":3,"message":"m"}}',
      '{"apiVersion":1,"ok":false,"data":{},"error":{"code":"method_not_found","message":"old"}}']) {
    catalogWire = raw;
    await click('浏览 API 文档');
    assert.ok(contains('响应信封或返回字段无效'));
  }
  catalogWire = undefined;
  const beforeDocs = commands.length;
  await click('浏览 API 文档');
  assert.ok(contains('显示 8 / ' + inventory.length + ' 条命令') && contains('API v1'));
  assert.ok(contains('keys:rest...') && contains('Kotlin 超时 180 秒'));
  await click('显示更多命令');
  assert.ok(contains('显示 16 / ' + inventory.length + ' 条命令'));
  const [docSearch,group] = tools();
  assert.ok(contains('常见错误码') && contains('config_conflict') && contains('返回 · BackupPreview'));
  docSearch.value = 'dashboardruntime';
  docSearch.handlers.input();
  assert.ok(contains('返回 · DashboardRuntime') && contains('tasks.list · section<TaskList>') && contains('progress · uint'));
    docSearch.value = 'providerHealth';
    docSearch.handlers.input();
    assert.ok(contains('providers.health') && contains('返回 · ProviderHealth') && contains('class · string?'));
    docSearch.value = 'get_service_info';
    docSearch.handlers.input();
    assert.ok(contains('services.get') && contains('getServiceInfo') && !contains('services.health'));
  docSearch.value = '';
  docSearch.handlers.input();
  group.value = 'events';
  group.handlers.change();
  assert.ok(contains('[since:u64=0] [event:raw="*"] [status:raw]') && contains('忽略末尾多余参数'));
  for (const q of ['events.confirm','acknowledge_event','ACKNOWLEDGEEVENT','已投递事件','seq:u64']) {
    docSearch.value = q;
    docSearch.handlers.input();
    assert.ok(contains('events.ack') && !contains('events.queue'),q);
  }
  group.value = 'config';
  group.handlers.change();
  assert.ok(contains('没有符合条件的命令'));
  docSearch.value = 'migrateConfig';
  docSearch.handlers.input();
  assert.ok(contains('version:u32') && contains('显示 1 / 1 条命令'));
  await click('收起 API 文档');
  assert.deepEqual(commands.slice(beforeDocs),['commands.list']);
  assert.ok(!contains('version:u32') && contains('example.get'));
  assert.equal(storage.size,0);
  const catalog = replies['commands.list'];
  replies['commands.list'] = {...catalog,count:0};
  await click('浏览 API 文档');
  assert.ok(contains('管理命令目录格式异常') && !contains('公共管理命令'));
  const sample = {...inventory[0], description:'<img src=x onerror=alert(1)>'};
  replies['commands.list'] = {...catalog,count:1,commands:[sample]};
  await click('浏览 API 文档');
  assert.ok(centerNodes().some(n=>n.textContent === sample.description));
  await click('收起 API 文档');
  replies['commands.list'] = catalog;
  const [search, modules, scope] = tools();
  search.value = 'LOGS.READ';
  search.handlers.input();
  assert.ok(contains('显示 1 / 1') && !contains('example.get'));
  scope.value = 'full';
  scope.handlers.change();
  assert.ok(contains('没有符合条件'));
  scope.value = 'none';
  scope.handlers.change();
  assert.ok(contains('logs.read'));
  search.value = '';
  search.handlers.input();
  assert.ok(contains('显示 2 / 2'));
  modules.value='demo';
  modules.handlers.change();
  confirmed=false;
  await click('保存当前基线');
  assert.equal(storage.size,0);
  confirmed=true;
  await click('保存当前基线');
  const storageKey='chiribana.governance.baseline.v1';
  const saved=JSON.parse(storage.get(storageKey)).snapshot;
  assert.equal(saved.permissions.modules[0].strict,undefined);
  assert.equal(saved.dependencies,undefined);
  const diffCommand = "contracts.diff '" + JSON.stringify(saved) + "'";
  replies[diffCommand] = {breaking:1,review:0,compatible:0,unknownBaselineVersions:1,changes:[
    {module:'demo',capability:'example',method:'get',severity:'breaking',code:'required_argument_added',
     beforeVersion:'1',afterVersion:'1.1',majorIncreased:false}]};
  await click('检查接口与权限');
  assert.ok(contains('必填参数增加') && contains('未提升主版本') && contains('缺少历史版本'));
  noDiff = true;
  await click('检查接口与权限');
  assert.ok(contains('当前 CLI 不支持版本对比') && contains('example.get'));
  noDiff = false;
  confirmed=false;
  await click('清除基线');
  assert.equal(storage.size,1);
  confirmed=true;
  await click('清除基线');
  assert.equal(storage.size,0);
  storage.set(storageKey,'{broken');
  await click('检查接口与权限');
  assert.ok(contains('已保留原基线') && contains('example.get'));
  await click('清除基线');
  const available = window.localStorage;
  window.localStorage = undefined;
  await click('检查接口与权限');
  assert.ok(contains('无法使用本地存储') && contains('example.get'));
  window.localStorage = available;
  const table = replies['governance.report'].permissions.modules;
  table.push({module:'other',valid:true,providers:{list:{methods:Array.from({length:15},(_,i)=>'item'+i)}}});
  await click('检查接口与权限');
  assert.ok(contains('显示 12 / 18'));
  await click('显示更多方法');
  assert.ok(contains('显示 18 / 18'));
  tools()[1].value='demo';
  tools()[1].handlers.change();
  assert.ok(contains('显示 3 / 3') && !contains('list.item'));
  table.pop();
  const contracts = replies['governance.report'].contracts;
  contracts.covered = 2;
  contracts.resultOnly = 1;
  contracts.contracts = [
    {module:'demo',capability:'example',method:'get',contract:{args:[{id:'integer'}],optionalArgs:['boolean'],rest:'integer',result:'object',required:{stats:{ok:'boolean'}}}},
    {module:'demo',capability:'logs',method:'read',contract:{args:[],resultOnly:true,result:'object'}},
  ];
  await click('检查接口与权限');
  for (const phrase of ['仅校验返回值 → object','{"id":"integer"}, boolean?, ...integer','{"stats":{"ok":"boolean"}}','仅返回值 1 项']) {
    assert.ok(all(elements.get('centers')).some(e=>e.textContent?.includes(phrase)),phrase);
  }
  contracts.covered = 1;
  contracts.contracts = [{module:'demo',capability:'example',method:'get',contract:{args:[],result:'object'}}];
  delete contracts.resultOnly;
  delete replies['governance.report'].contracts.modules;
  await click('检查接口与权限');
  assert.ok(all(elements.get('centers')).some(e=>e.textContent?.includes('1 / 3 个方法')));
  assert.ok(!all(elements.get('centers')).some(e=>e.textContent?.includes('demo · 契约覆盖')));
  await click('健康检查');
  assert.match(elements.get('centers-status').textContent, /异常/);
  replies["services.health 'demo'"].healthy = null;
  await click('健康检查');
  assert.match(elements.get('centers-status').textContent, /未知/);
  confirmed = false;
  await click('重载');
  assert.ok(!commands.includes("services.reload 'demo'"));
  confirmed = true;
  await click('查看结果');
  assert.match(elements.get('centers-status').textContent, /healthy/);
  for (const label of ['重载','后台查询','取消任务','重新排队','确认收到','后台分发']) await click(label);
  await click('开启统计');
  metrics.enabled=true;
  await click('暂停计划');
  plan.paused=true;
  await click('关闭统计');
  await click('恢复计划');
  for (const label of ['创建每分钟计划','检查到期计划','移除计划','清空样本']) await click(label);
  replies['dashboard.runtime']['metrics.summary']={error:{message:'unreadable'}};
  await elements.get('centers-refresh').handlers.click();
  assert.ok(all(elements.get('centers')).some(e=>e.textContent?.includes('unreadable')));
  assert.ok(all(elements.get('centers')).some(e=>e.textContent?.includes('42%')));
  assert.deepEqual(new Set(commands), new Set(Object.keys(replies)));
  for (const cmd of Object.keys(replies).filter(c => /^(config\.(rollback|transaction|commit)|services\.reload|tasks\.(cancel|start)|events\.(retryDead|ack|dispatchAsync))/.test(c))) {
    assert.equal(commands.filter(c => c === cmd).length, 1, cmd);
  }
  legacy = true;
  Object.assign(replies, replies['dashboard.snapshot'], sections);
  elements.get('refresh-button').handlers.click();
  await tick();
  assert.equal(elements.get('modules-error').hidden, true);
  await elements.get('centers-refresh').handlers.click();
  assert.ok(all(elements.get('centers')).some(e=>e.textContent?.includes('42%')));
  assert.ok(!all(elements.get('centers')).some(e=>e.textContent==='检查到期计划'));
  await click('检查接口与权限');
  assert.ok(all(elements.get('centers')).some(e=>e.textContent?.includes('当前 CLI 未提供')));
  await click('浏览 API 文档');
  assert.ok(contains('当前 CLI 未提供命令目录') && contains('42%'));
  for (const key of Object.keys(replies['dashboard.snapshot'])) assert.ok(commands.includes(key));
}
console.log('WebUI smoke tests passed');
