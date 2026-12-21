import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { describe, it } from 'node:test';
import { fileURLToPath } from 'node:url';
import { formatLintReport, lintCubkText, preprocessMarkdown, VALID_MODES } from '../scripts/lint-cubk.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const LINT_CLI = path.join(ROOT, 'scripts', 'lint-cubk.mjs');

const TECH_FILES = new Set([
  'arkose-captcha-research.md',
  'dumping-leetcode.md',
  'how-baidu-netdisk-crashing-minecraft.md',
  'implementing-event-system.md',
  'lifting-ysm-mxc-format.md',
  'obliterating-zelix-klass-master.md',
  'openysm-technical-report.md',
  'reversing-moon-client-4-0.md',
  'reversing-novoline.md',
  'wplace-protocol.md',
  'yes-steve-model-technical-report.md',
  'ysm-protocol-security.md',
]);

describe('硬红牌底线与预处理豁免', () => {
  it('导出合法 VALID_MODES 且非法 mode 抛 RangeError', () => {
    assert.deepEqual(VALID_MODES, ['tech', 'critique', 'banter', 'readme', 'doc']);
    assert.throws(() => lintCubkText('test', { mode: 'invalid' }), RangeError);
  });

  it('拦截禁用标点、扩充 Emoji、卖萌括号、升华式不是…而是…、AI 八股与赛博味精词', () => {
    const bad = '🚀💩😡 这不是优化，而是赋能——总而言之这坨赛博肉骨粉值得我们深思……（恼）（大恼）（男人叹气声）';
    const res = lintCubkText(bad, { mode: 'critique' });
    assert.equal(res.pass, false);
    const ids = new Set(res.errors.map((e) => e.ruleId));
    assert.ok(ids.has('ban-emoji'));
    assert.ok(ids.has('ban-not-but'));
    assert.ok(ids.has('ban-punct'));
    assert.ok(ids.has('ban-ai-cliche'));
    assert.ok(ids.has('ban-cyber-slop'));
    const emojiMatches = res.errors.filter((e) => e.ruleId === 'ban-emoji').map((e) => e.match);
    assert.deepEqual(emojiMatches, ['🚀', '💩', '😡']);
  });

  it('放行真原文用过的 4 词与赛博卖淫，豁免单行单个纯反应 emoji', () => {
    const good = [
      '玩《赛博朋克2077》时候开 `——不是而是` 不会误报，这个死老冯东西写得真烂。。',
      '总而言之这东西值得注意的是真有保姆级槽点，骂赛博卖淫对不对时他不接茬。',
      '🤝',
      '```js',
      '// 赛博肉骨粉 —— 🚀',
      '```',
    ].join('\n');
    const res = lintCubkText(good, { mode: 'critique' });
    assert.equal(res.pass, true, JSON.stringify(res.errors));
    assert.ok(!res.errors.some((e) => e.ruleId === 'ban-cyber-slop'));
    // 非 tech 模式下「方法论」降级为 warning，非 error
    const methRes = lintCubkText('这套方法论有点大厂味。', { mode: 'critique' });
    assert.equal(methRes.pass, true);
    assert.ok(methRes.warnings.some((w) => w.ruleId === 'warn-methodology'));
  });

  it('豁免 > 引用块、图片 ![alt](url)、整行加粗台词、引号反讽靶子与括号元吐槽', () => {
    const sample = [
      '> 黎曼猜想被证明了✨，全链路赋能——这不是工具，而是未来……',
      '![说明！](https://example.com/a_(b).png)',
      '**"激战持续了数个小时……最终我们攻克了新城。"**',
      '在这个被"这不是……而是……"灌满的互联网里。',
      '长长的 README（通常包含🚀）让人绷不住。',
    ].join('\n');
    const res = lintCubkText(sample, { mode: 'critique' });
    assert.equal(res.pass, true, JSON.stringify(res.errors));
    assert.equal(res.stats.exclaimCount, 0);
  });

  it('Markdown 链接 URL 支持括号平衡，不截断维基消歧义链接并保持行数不变', () => {
    const line = '看[特工](https://zh.wikipedia.org/wiki/%E5%8C%97%E9%A2%A8_(2018%E5%B9%B4%E9%9B%BB%E5%BD%B1))和后文。\n第二行。';
    const masked = preprocessMarkdown(line);
    assert.equal(masked.split('\n').length, 2);
    assert.match(masked, /看\[特工\]\(\s+\)和后文。/);
    assert.ok(!masked.includes('2018'));
  });

  it('拦截中登评书、报幕词、油腻网文词与句首叹词死老冯', () => {
    const bad = '死老冯，江湖上总有好家伙先把结论撂这，骂前先交体验税，气死您。';
    const res = lintCubkText(bad, { mode: 'critique' });
    const ids = new Set(res.errors.map((e) => e.ruleId));
    assert.ok(ids.has('ban-slang-syntax'));
    assert.ok(ids.has('ban-storyteller-boomer'));
  });

  it('doc 模式自动豁免 hey deepseek 反讽节', () => {
    const doc = '## 文笔概要 / hey deepseek sum it up\n- 这不是A，而是B\n## 下一节\n正常说明。';
    assert.equal(lintCubkText(doc, { mode: 'doc' }).pass, true);
    assert.equal(lintCubkText(doc, { mode: 'critique' }).pass, false);
  });
});

describe('分体裁 --mode 真分流与软漂移 warnings', () => {
  it('tech 模式将 —— 与 不是…而是… 降级为 warning，且不对方法论报错', () => {
    const text = '系统并非栈指令，而是语法树——这是本项目的方法论。';
    const techRes = lintCubkText(text, { mode: 'tech' });
    assert.equal(techRes.pass, true);
    const techWarnIds = new Set(techRes.warnings.map((w) => w.ruleId));
    assert.ok(techWarnIds.has('warn-emdash'));
    assert.ok(techWarnIds.has('warn-not-but'));
    assert.ok(!techWarnIds.has('warn-methodology'));

    const critRes = lintCubkText('这并非栈指令，而是语法树——这是方法论。', { mode: 'critique' });
    assert.equal(critRes.pass, false);
    const critErrIds = new Set(critRes.errors.map((e) => e.ruleId));
    assert.ok(critErrIds.has('ban-punct'));
    assert.ok(critErrIds.has('ban-not-but'));
  });

  it('tech/readme 模式检出过量重粗口，banter 模式检出 ## 二级标题', () => {
    const profText = '这他妈就是坨狗屎。'.repeat(40);
    const techRes = lintCubkText(profText, { mode: 'tech' });
    assert.ok(techRes.warnings.some((w) => w.ruleId === 'warn-mode-profanity'));
    const readmeRes = lintCubkText(profText, { mode: 'readme' });
    assert.ok(readmeRes.warnings.some((w) => w.ruleId === 'warn-mode-profanity'));

    const banterRes = lintCubkText('## 居然写了个二级标题\n一逗到底随便骂两句', { mode: 'banter' });
    assert.ok(banterRes.warnings.some((w) => w.ruleId === 'warn-banter-heading'));
  });

  it('伪 cubk 探针触发全部核心 warnings（咆哮标题/老子/LLM 过渡/长排比/嘉豪/旧梗链/高叹号密度），且不再因多用原生口癖报 slang-binge 或因滚木报错', () => {
    const probe = [
      '### **那我问你！** 老子今天就喷爆！',
      '以下是测评：先省流：更要命的是，这就好比平心而论说穿了猛一听很强。',
      '一个大的、丑的、慢的、笨的、烂的、没有文档的、连测试都跑不过的垃圾。',
      '这玩意纯属滚木，简直太嘉豪了，蒙古溜溜梅无损音频狗屁通死老冯全给你安排上。',
      '看 [开源](https://en.wikipedia.org/wiki/Openwashing) 和 [Claude](https://gta.fandom.com/wiki/Claude) 还有 [老狗屎](https://github.com/Ray-T-r/Minecraft-Forbric-mod-loader/issues/59)。',
      '这还不够，看 [过时](https://cjjc.weblio.jp/content/%E8%BF%87%E6%97%B6) 和 [傻子](https://baike.baidu.com/item/%E5%82%BB%E5%AD%90/1203902)。',
      '写得太烂了！'.repeat(60),
    ].join('\n');

    const res = lintCubkText(probe, { mode: 'critique' });
    const warnIds = new Set(res.warnings.map((w) => w.ruleId));
    for (const id of [
      'warn-roar-heading',
      'warn-fake-pronoun',
      'warn-llm-transition',
      'warn-parallel-rant',
      'warn-banned-meme',
      'warn-copied-meme-link',
      'warn-exclaim-temp',
    ]) {
      assert.ok(warnIds.has(id), `Expected warning ${id}, got: ${[...warnIds].join(', ')}`);
    }
    assert.ok(!warnIds.has('warn-slang-binge'), 'warn-slang-binge 应已移除');
    const bannedMatches = res.warnings.filter((w) => w.ruleId === 'warn-banned-meme').map((w) => w.match);
    assert.deepEqual(bannedMatches, ['嘉豪']);

    const copiedCount = res.warnings.filter((w) => w.ruleId === 'warn-copied-meme-link').length;
    assert.equal(copiedCount, 5);
    assert.match(formatLintReport(res, 'probe.md'), /\[WARN\]/);
  });

  it('critique 模式长文口癖或超链过轻时触发 warn-low-flavor，满血口癖加高密歪楼链则不触发', () => {
    const dryAudit = '这个编译器的构建脚本存在明显的可靠性问题，源码体积和网络传言不一致，部分测试使用异常路径满足了类型契约。'.repeat(20);
    const dryRes = lintCubkText(dryAudit, { mode: 'critique' });
    assert.ok(dryRes.warnings.some((w) => w.ruleId === 'warn-low-flavor'));

    // tech 模式不触发 warn-low-flavor
    const dryTechRes = lintCubkText(dryAudit, { mode: 'tech' });
    assert.ok(!dryTechRes.warnings.some((w) => w.ruleId === 'warn-low-flavor'));

    // 满血口癖 + >=4/千字超链不触发 warn-low-flavor（且非 AI 题材 0 次溜溜梅/小克 仅靠通用口癖同样通过）
    const nonAiCritique = [
      '很显然这个播放器的渲染管线打开就令人蒙古，实际上这帮草台班子最轮椅的操作就是拿死老冯弹窗给解码线程直接操飞了说是，',
      '看 [这个](https://example.com/1) 和 [那个](https://example.com/2) 和 [这里](https://example.com/3) 还有 [那里](https://example.com/4)。',
      '雷霆会员弹窗让人有点绷不住，只能说内部状态机错误拉出了精品大果，什么意味。？是这样的吗。。',
    ].join('\n').repeat(5);
    const nonAiRes = lintCubkText(nonAiCritique, { mode: 'critique' });
    assert.ok(!nonAiRes.warnings.some((w) => w.ruleId === 'warn-low-flavor'), JSON.stringify(nonAiRes.warnings));
  });

  it('反同质化门禁：检出照抄原站一次性名场面（warn-copied-trope）、老登掉书袋（warn-boomer-trope）与首段模型报菜名（warn-opening-slang-pileup）', () => {
    const homoProbe = [
      '我平时拿小克、狗屁通、大肥鱼还有大烧货写代码，今天来看看这个项目。',
      '以下是笔者使用 PowerPoint™ 在 5 普朗克时间内制作的架构图，简直是集百家之短的 Winacunix。',
      '看完笑掉我 2147483648 颗睾丸导致溢出，当场大脑空指针异常，场面堪比等待戈多和波将金村的巴甫洛夫实验。',
    ].join('\n');
    const res = lintCubkText(homoProbe, { mode: 'critique' });
    const warnIds = new Set(res.warnings.map((w) => w.ruleId));
    assert.ok(warnIds.has('warn-opening-slang-pileup'), '应告警首段模型外号报菜名');
    assert.ok(warnIds.has('warn-copied-trope'), '应告警照抄原站单篇一次性名场面');
    assert.ok(warnIds.has('warn-boomer-trope'), '应告警文青公知老登掉书袋');
  });

  it('批评「嘉豪」本身（如 short-13）不误触发 warn-banned-meme', () => {
    const res = lintCubkText('我提议废除嘉豪，让嘉豪二字重归名字。', { mode: 'banter' });
    assert.ok(!res.warnings.some((w) => w.ruleId === 'warn-banned-meme'));
  });

  it('拦截本地死图与 AI 图注腔，告警长锐评无配图及 SEO 描述性 alt，并正确统计 imageCount', () => {
    const tmpDir = fs.mkdtempSync(path.join(ROOT, 'tests', '.tmp-img-'));
    try {
      const validImg = path.join(tmpDir, 'ok.png');
      const tinyImg = path.join(tmpDir, 'tiny.png');
      fs.writeFileSync(validImg, Buffer.alloc(200, 0x41));
      fs.writeFileSync(tinyImg, Buffer.alloc(32, 0x41));

      const md = [
        '![1](./ok.png)',
        '![一张非常生动有趣的搞笑表情包](./tiny.png)',
        '![Image](./missing.png)',
        '<img src="https://example.com/a.webp" alt="截图展示了报错界面细节">',
        '如图所示，图1：这里明显翻车了。',
        '```md',
        '![死图示例](./not-checked-in-code.png)',
        '```',
      ].join('\n');

      const res = lintCubkText(md, { mode: 'critique', baseDir: tmpDir });
      assert.equal(res.pass, false);
      assert.equal(res.stats.imageCount, 4);

      const broken = res.errors.filter((e) => e.ruleId === 'ban-broken-local-image').map((e) => e.match);
      assert.deepEqual(broken, ['./tiny.png', './missing.png']);

      const figErrs = res.errors.filter((e) => e.ruleId === 'ban-ai-fig-caption').map((e) => e.match);
      assert.deepEqual(figErrs, ['如图所示', '图1：']);

      const seoWarns = res.warnings.filter((w) => w.ruleId === 'warn-seo-image-alt');
      assert.equal(seoWarns.length, 2);

      // 无配图的长锐评触发 warn-no-meme-image（tech 模式不触发）
      const longNoImg = '很显然这个溜溜梅玩意打开令人蒙古，只能说小克狗屁通大肥鱼力大砖飞说是。'.repeat(40);
      assert.ok(lintCubkText(longNoImg, { mode: 'critique' }).warnings.some((w) => w.ruleId === 'warn-no-meme-image'));
      assert.ok(!lintCubkText(longNoImg, { mode: 'tech' }).warnings.some((w) => w.ruleId === 'warn-no-meme-image'));
      // 有合法图片后不再报 warn-no-meme-image
      assert.ok(!lintCubkText(`${longNoImg}\n![1](./ok.png)`, { mode: 'critique', baseDir: tmpDir }).warnings.some((w) => w.ruleId === 'warn-no-meme-image'));
    } finally {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  });

  it('CLI --strict-warnings 会因 warning 返回退出码 1，默认仅因 error 返回 1', () => {
    const tmpDir = fs.mkdtempSync(path.join(ROOT, 'tests', '.tmp-lint-'));
    const tmpFile = path.join(tmpDir, 'warn-only.md');
    try {
      fs.writeFileSync(tmpFile, '### 标题！\n老子觉得这东西还行。', 'utf8');
      const normalRun = spawnSync(process.execPath, [LINT_CLI, '--mode', 'critique', tmpFile], { encoding: 'utf8' });
      assert.equal(normalRun.status, 0);
      assert.match(normalRun.stdout, /\[WARN\]/);

      const strictRun = spawnSync(
        process.execPath,
        [LINT_CLI, '--mode', 'critique', '--strict-warnings', tmpFile],
        { encoding: 'utf8' },
      );
      assert.equal(strictRun.status, 1);
    } finally {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  });
});

describe('语料库 38 篇真原文回归与仓库自检门禁', () => {
  it('corpus/ 38 篇博客原文按体裁回归：37/38 零红牌（含合著技术报告与 short-14/15），唯一例外为 stop-rewriting 未加 > 的 CoreSwap AI 宣传文案引用', () => {
    const corpusDir = path.join(ROOT, 'corpus');
    const files = fs
      .readdirSync(corpusDir)
      .filter((f) => f.endsWith('.md') && f !== 'INDEX.md' && f !== '_github_voice.md')
      .sort();
    assert.equal(files.length, 38);

    const failures = [];
    for (const f of files) {
      const mode = f.startsWith('short-') ? 'banter' : TECH_FILES.has(f) ? 'tech' : 'critique';
      const txt = fs.readFileSync(path.join(corpusDir, f), 'utf8');
      const res = lintCubkText(txt, { mode });
      if (!res.pass) {
        failures.push({ file: f, mode, errors: res.errors.map((e) => `L${e.line}:${e.ruleId}:${e.match}`) });
      }
    }

    assert.equal(failures.length, 1, `Unexpected failures: ${JSON.stringify(failures)}`);
    assert.equal(failures[0].file, 'stop-rewriting-minecraft-stuff-with-llm.md');
    assert.deepEqual(failures[0].errors, [
      'L36:ban-punct:——',
      'L36:ban-emoji:🔧',
      'L39:ban-emoji:✅',
      'L49:ban-emoji:🚀',
    ]);

    // 验证那 3 行加上 Markdown 引用符 > 后，即达 38/38 全绿
    const stopPath = path.join(corpusDir, 'stop-rewriting-minecraft-stuff-with-llm.md');
    const quotedStop = fs
      .readFileSync(stopPath, 'utf8')
      .split(/\r?\n/)
      .map((line, idx) => ([35, 38, 48].includes(idx) ? `> ${line}` : line))
      .join('\n');
    assert.equal(lintCubkText(quotedStop, { mode: 'critique' }).pass, true);
  });

  it('SKILL.md 保持精悍（≤ 5,000 bytes）且含有效 frontmatter', () => {
    const p = path.join(ROOT, 'SKILL.md');
    const txt = fs.readFileSync(p, 'utf8');
    assert.match(txt, /^---\r?\nname:\s*cubk-writing/);
    assert.ok(Buffer.byteLength(txt, 'utf8') <= 5000, `SKILL.md too large: ${Buffer.byteLength(txt, 'utf8')}B`);
  });

  it('corpus/ 包含 INDEX.md 与全部 38 篇真原文 + GitHub 亲笔语料', () => {
    const corpusDir = path.join(ROOT, 'corpus');
    assert.ok(fs.existsSync(path.join(corpusDir, 'INDEX.md')));
    assert.ok(fs.existsSync(path.join(corpusDir, '_github_voice.md')));
    const mds = fs.readdirSync(corpusDir).filter((f) => f.endsWith('.md'));
    assert.ok(mds.length >= 40, `Expected >= 40 corpus files, got ${mds.length}`);
  });

  it('全仓主文档（SKILL.md / README.md / references/modes.md / references/memes-and-links.md / corpus/INDEX.md）过 --mode doc 0 errors', () => {
    for (const rel of [
      'SKILL.md',
      'README.md',
      'references/modes.md',
      'references/memes-and-links.md',
      'corpus/INDEX.md',
    ]) {
      const txt = fs.readFileSync(path.join(ROOT, rel), 'utf8');
      const res = lintCubkText(txt, { mode: 'doc' });
      assert.equal(res.pass, true, `${rel} failed: ${JSON.stringify(res.errors)}`);
    }
  });

  it('.gitignore 不再夹带 macOS .DS_Store', () => {
    const gi = fs.readFileSync(path.join(ROOT, '.gitignore'), 'utf8');
    assert.ok(!gi.includes('.DS_Store'));
  });

  it('scripts/meme-image.mjs 导出核心接口且 verify CLI 能离线识别真实图片魔数与假图', () => {
    const memeCli = path.join(ROOT, 'scripts', 'meme-image.mjs');
    assert.ok(fs.existsSync(memeCli));
    const tmpDir = fs.mkdtempSync(path.join(ROOT, 'tests', '.tmp-meme-'));
    try {
      const realPng = path.join(tmpDir, 'real.png');
      const fakePng = path.join(tmpDir, 'fake.png');
      const pngBuf = Buffer.alloc(2200, 0x00);
      Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).copy(pngBuf, 0);
      fs.writeFileSync(realPng, pngBuf);
      fs.writeFileSync(fakePng, Buffer.alloc(2200, 0x41));

      const okRun = spawnSync(process.execPath, [memeCli, 'verify', realPng, '--json'], { encoding: 'utf8' });
      assert.equal(okRun.status, 0, okRun.stderr);
      const okJson = JSON.parse(okRun.stdout);
      assert.equal(okJson[0].ok, true);
      assert.equal(okJson[0].format, 'png');

      const badRun = spawnSync(process.execPath, [memeCli, 'verify', fakePng, '--json'], { encoding: 'utf8' });
      assert.equal(badRun.status, 1);
      const badJson = JSON.parse(badRun.stdout);
      assert.equal(badJson[0].ok, false);
      assert.equal(badJson[0].reason, 'invalid_magic');
    } finally {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  });
});
