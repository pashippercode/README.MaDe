#!/usr/bin/env node
/**
 * cubk-writing 底线自查与风格漂移体检脚本（零外部依赖，Node.js 22+ ESM）
 * - 硬红牌（errors）：拦截 AI 公关腔、禁用标点/表情、升华对照壳、赛博味精词、中登评书腔、本地死图与 AI 图注腔
 * - 软告警（warnings）：按体裁分流体检咆哮标题、叹号密度、假人设、软 LLM 过渡词、排比总结、废除梗、照搬旧梗链、critique 口癖/梗味过轻（warn-low-flavor）、缺梗图（warn-no-meme-image）与 SEO 描述性 alt（warn-seo-image-alt）
 *
 * 用法：
 *   node scripts/lint-cubk.mjs [--mode tech|critique|banter|readme|doc] [--strict-warnings] [--json] <file...>
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const VALID_MODES = Object.freeze(['tech', 'critique', 'banter', 'readme', 'doc']);

const EMOJI_CHAR_RE = /[🚀🔧✨💡✅🔥📌🎯💩😡🥱😩🫠💀👿🤬😅😭🙏🥹]/gu;
const SINGLE_EMOJI_LINE_RE = /^\p{Extended_Pictographic}(?:\uFE0F|\u200D\p{Extended_Pictographic})*$/u;
const GRAPHEME_SEGMENTER = typeof Intl !== 'undefined' && Intl.Segmenter
  ? new Intl.Segmenter('en', { granularity: 'grapheme' })
  : null;

const COPIED_MEME_URLS = [
  'en.wikipedia.org/wiki/openwashing',
  'gta.fandom.com/wiki/claude',
  'minecraft-forbric-mod-loader/issues/59',
  'cjjc.weblio.jp/content/%e8%bf%87%e6%97%b6',
  'cjjc.weblio.jp/content/过时',
  'baike.baidu.com/item/%e5%82%bb%e5%ad%90/1203902',
  'baike.baidu.com/item/傻子/1203902',
];

const WARN_FLAVOR_RE =
  /很显然|实际上|令人蒙古|暂时蒙古|蒙古|溜溜梅|无损音频|小克|狗屁通|大肥鱼|大烧货|哈基米|普朗克|雷霆|力大砖飞|精品大果|死老冯|司凤|轮椅|赤石|野狗|草台班子|内部状态机|绷不住|拉屎|说是|只能说|什么意味|是这样的吗|给[^\n，,。！？!?]{1,14}操飞|。[？！?!]|。。+|™/g;

const WARN_COPIED_TROPE_RE =
  /(?:2147483648|睾丸[^\n。！？!?]{0,14}(?:溢出|吓爆)|吓爆[^\n。！？!?]{0,10}睾丸|大脑空指针|与此同时[，,\s]*这是|PowerPoint(?:™|\(TM\))?\s*在\s*\d+\s*普朗克|Winacunix|集成?百家之短)/gi;

const WARN_BOOMER_TROPE_RE =
  /(?:波将金村?|等待戈多|西西弗斯|布雷顿森林|阿喀琉斯|塔西佗|卡夫卡式?|奥威尔式?|堂吉诃德|巴甫洛夫|缄默誓言)/g;

const AI_MODEL_NICKNAME_GROUPS = [
  /(?:无损音频|小克)/,
  /(?:狗屁通|生成式预训练转换器)/,
  /大肥鱼/,
  /大烧货/,
  /哈基米/,
];

function maskKeepNewlines(str) {
  return str.replace(/[^\n]/g, ' ');
}

function safeDecode(url) {
  try {
    return decodeURIComponent(url);
  } catch {
    return url;
  }
}

/**
 * 扫描并掩码 Markdown 图片 ![alt](url) 与链接 URL 部分 [anchor](url)
 * 支持 URL 内部平衡括号（例如维基消歧义 _(2018年電影)）
 */
function maskMarkdownLinksAndImages(text, { maskImages = true, maskLinkUrls = true } = {}) {
  const len = text.length;
  const out = [];
  let i = 0;

  while (i < len) {
    const isImage = text[i] === '!' && text[i + 1] === '[';
    const isLinkStart = isImage || text[i] === '[';

    if (!isLinkStart) {
      out.push(text[i]);
      i++;
      continue;
    }

    const bracketOpen = isImage ? i + 1 : i;
    // 找匹配的 ]（不允许跨行）
    let j = bracketOpen + 1;
    let bracketDepth = 1;
    while (j < len && text[j] !== '\n' && bracketDepth > 0) {
      if (text[j] === '[') bracketDepth++;
      else if (text[j] === ']') bracketDepth--;
      j++;
    }

    if (bracketDepth !== 0 || text[j] !== '(') {
      out.push(text[i]);
      i++;
      continue;
    }

    const parenOpen = j;
    // 找平衡的 )（不允许跨行，允许 URL 内嵌成对括号如 _(2018年電影)）
    let k = parenOpen + 1;
    let parenDepth = 1;
    while (k < len && text[k] !== '\n' && parenDepth > 0) {
      if (text[k] === '(') parenDepth++;
      else if (text[k] === ')') parenDepth--;
      k++;
    }

    if (parenDepth !== 0) {
      out.push(text[i]);
      i++;
      continue;
    }

    const fullEnd = k; // index after ')'
    const urlPart = text.slice(parenOpen + 1, fullEnd - 1);

    if (isImage && maskImages) {
      out.push(' '.repeat(fullEnd - i));
    } else if (!isImage && maskLinkUrls && /^https?:\/\//i.test(urlPart.trim())) {
      out.push(text.slice(i, parenOpen + 1));
      out.push(' '.repeat(urlPart.length));
      out.push(')');
    } else if (!isImage && maskLinkUrls && /^(?:#|\/|\.\.?\/)/.test(urlPart.trim())) {
      out.push(text.slice(i, parenOpen + 1));
      out.push(' '.repeat(urlPart.length));
      out.push(')');
    } else {
      out.push(text.slice(i, fullEnd));
    }
    i = fullEnd;
  }

  return out.join('');
}

/**
 * 基础结构掩码（保持行数不变）：YAML、代码块、ignore 块、doc hey deepseek 节、HTML 注释、行内代码
 */
function stripCodeAndComments(markdown, { mode = 'critique' } = {}) {
  let text = String(markdown).replace(/\r\n/g, '\n');

  // 1. 顶部 YAML frontmatter
  text = text.replace(/^---\n[\s\S]*?\n---(?=\n|$)/, maskKeepNewlines);
  // 2. 围栏代码块
  text = text.replace(/^(```|~~~)[^\n]*\n[\s\S]*?\n\1[ \t]*(?=\n|$)/gm, maskKeepNewlines);
  // 3. 局部豁免注释块
  text = text.replace(
    /<!--\s*lint-cubk-ignore-start\s*-->[\s\S]*?(?:<!--\s*lint-cubk-ignore-end\s*-->|$)/g,
    maskKeepNewlines,
  );
  // 4. doc 模式下自动豁免显式 cos DeepSeek 的反讽节
  if (mode === 'doc') {
    const lines = text.split('\n');
    let ignoreLevel = 0;
    for (let i = 0; i < lines.length; i++) {
      const m = lines[i].match(/^\s*(#{1,6})\s+(.*)$/);
      if (m) {
        const level = m[1].length;
        if (ignoreLevel > 0 && level <= ignoreLevel) ignoreLevel = 0;
        if (/hey\s+deepseek/i.test(m[2])) {
          ignoreLevel = level;
          continue;
        }
      }
      if (ignoreLevel > 0) lines[i] = ' '.repeat(lines[i].length);
    }
    text = lines.join('\n');
  }
  // 5. 普通 HTML 注释与行内反引号代码
  text = text.replace(/<!--[\s\S]*?-->/g, maskKeepNewlines);
  text = text.replace(/(`+)[^`\n]*?\1/g, (m) => ' '.repeat(m.length));

  return text;
}

export function preprocessMarkdown(markdown, { mode = 'critique' } = {}) {
  let text = stripCodeAndComments(markdown, { mode });

  // 6. 屏蔽 Markdown 引用块行（常用于贴他人 AI Slop、条款、评论公开处刑）
  text = text.replace(/^[ \t]*>.*$/gm, (m) => ' '.repeat(m.length));

  // 7. 屏蔽整行加粗对白/台词引用（如 **"……"**）
  text = text.replace(/^[ \t]*\*\*[ \t]*["“][^"\n”]*["”][ \t]*\*\*[ \t]*$/gm, (m) => ' '.repeat(m.length));

  // 8. 屏蔽 Markdown 图片语法 ![alt](url) 与链接 URL（支持 URL 括号平衡）
  text = maskMarkdownLinksAndImages(text, { maskImages: true, maskLinkUrls: true });

  // 9. 屏蔽显式点名嘲讽的 AI 套话引号靶子（如 "这不是……而是……"）
  text = text.replace(
    /["“]\s*(?:这|它)?(?:并?不是|并非)[^"”\n]{0,20}(?:……|\.{3}|…)[^"”\n]{0,20}而是[^"”\n]{0,10}["”]/g,
    (m) => ' '.repeat(m.length),
  );

  // 10. 屏蔽括号内元吐槽举例（如（通常包含🚀））
  text = text.replace(
    /[（(][^）)\n]*(?:通常包含|常见于|满篇|全是|往往包含|比如|例如)[^）)\n]*[）)]/g,
    (m) => ' '.repeat(m.length),
  );

  return text;
}

function isSingleEmojiLine(rawLine) {
  const trimmed = rawLine.trim();
  if (!trimmed) return false;
  if (GRAPHEME_SEGMENTER) {
    const segments = [...GRAPHEME_SEGMENTER.segment(trimmed)];
    if (segments.length !== 1) return false;
  }
  return SINGLE_EMOJI_LINE_RE.test(trimmed);
}

function countCjk(text) {
  const cjk = text.match(/[\u4e00-\u9fff]/g);
  return cjk ? cjk.length : 0;
}

function countWordsAndCjk(text) {
  const cjk = text.match(/[\u4e00-\u9fff]/g) || [];
  const words = text.match(/[A-Za-z0-9]+(?:['’-][A-Za-z0-9]+)*/g) || [];
  return cjk.length + words.length;
}

function extractUrls(text) {
  const urls = [];
  const len = text.length;
  let i = 0;

  while (i < len) {
    // 匹配 Markdown ](url) 或裸 URL
    if (text[i] === ']' && text[i + 1] === '(') {
      let k = i + 2;
      let depth = 1;
      while (k < len && text[k] !== '\n' && depth > 0) {
        if (text[k] === '(') depth++;
        else if (text[k] === ')') depth--;
        k++;
      }
      if (depth === 0) {
        const candidate = text.slice(i + 2, k - 1).trim();
        if (/^https?:\/\//i.test(candidate)) {
          const line = text.slice(0, i).split('\n').length;
          urls.push({ url: candidate, line });
        }
        i = k;
        continue;
      }
    }
    i++;
  }

  // 裸 URL 补充（避免重复计数：忽略前面紧跟 '(' 或 '<' 的）
  const bareRe = /(?<![(\w])https?:\/\/[^\s<>"'`，。！？；：）)]+(?:\([^\s<>"'`)]*\)[^\s<>"'`，。！？；：）)]*)*/gi;
  let m;
  while ((m = bareRe.exec(text)) !== null) {
    const line = text.slice(0, m.index).split('\n').length;
    if (!urls.some((u) => u.line === line && u.url === m[0])) {
      urls.push({ url: m[0], line });
    }
  }

  return urls;
}

/**
 * 提取非代码/非注释/非引用文本中的所有 Markdown 图片 ![alt](src) 与 HTML <img>
 * 支持括号平衡 URL，并剔除 Markdown 图片可选 title
 */
function extractImages(text) {
  const images = [];
  const len = text.length;
  let i = 0;

  while (i < len) {
    if (text[i] === '!' && text[i + 1] === '[') {
      let j = i + 2;
      let bracketDepth = 1;
      while (j < len && text[j] !== '\n' && bracketDepth > 0) {
        if (text[j] === '[') bracketDepth++;
        else if (text[j] === ']') bracketDepth--;
        j++;
      }
      if (bracketDepth === 0 && text[j] === '(') {
        const alt = text.slice(i + 2, j - 1);
        let k = j + 1;
        let parenDepth = 1;
        while (k < len && text[k] !== '\n' && parenDepth > 0) {
          if (text[k] === '(') parenDepth++;
          else if (text[k] === ')') parenDepth--;
          k++;
        }
        if (parenDepth === 0) {
          const inner = text.slice(j + 1, k - 1).trim();
          // 去掉可选 "title" 或 'title'，兼容 <path with spaces>
          let src = inner;
          if (inner.startsWith('<')) {
            const closeIdx = inner.indexOf('>');
            src = closeIdx > 1 ? inner.slice(1, closeIdx) : inner;
          } else {
            const titleMatch = inner.match(/^(.*?)\s+(?:"[^"]*"|'[^']*')\s*$/);
            if (titleMatch) src = titleMatch[1].trim();
          }
          if (src) {
            const line = text.slice(0, i).split('\n').length;
            images.push({ alt, src, line });
          }
          i = k;
          continue;
        }
      }
    }
    i++;
  }

  const htmlImgRe = /<img\b([^>]*)>/gi;
  let m;
  while ((m = htmlImgRe.exec(text)) !== null) {
    const attrs = m[1];
    const srcMatch = attrs.match(/\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+))/i);
    if (!srcMatch) continue;
    const src = (srcMatch[1] ?? srcMatch[2] ?? srcMatch[3] ?? '').trim();
    if (!src) continue;
    const altMatch = attrs.match(/\balt\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+))/i);
    const alt = altMatch ? (altMatch[1] ?? altMatch[2] ?? altMatch[3] ?? '') : '';
    const line = text.slice(0, m.index).split('\n').length;
    images.push({ alt, src, line });
  }

  return images;
}

function isRemoteOrDataImageSrc(src) {
  return /^(?:https?:\/\/|data:|\/\/)/i.test(src);
}

const SEO_ALT_RE = /(?:表情包|梗图|截图展示|示意图|画面展示|配图)/;

const RULES = [
  {
    id: 'ban-punct',
    msg: '禁用标点或二次元卖萌括号（—— / …… / 「」 / （笑） / （恼）等）',
    re: /(?:——|……|[「」]|[（(]\s*(?:笑|不是|划掉|大雾|雾|逃|光速逃|狗头|手动狗头|滑稽|误|bushi|恼|大恼|迫真|喜|悲|男人叹气声)\s*[）)])/gi,
    techRe: /(?:……|[「」]|[（(]\s*(?:笑|不是|划掉|大雾|雾|逃|光速逃|狗头|手动狗头|滑稽|误|bushi|恼|大恼|迫真|喜|悲|男人叹气声)\s*[）)])/gi,
  },
  {
    id: 'ban-emoji',
    msg: '禁用装饰性或鬼畜咆哮 Emoji',
    re: EMOJI_CHAR_RE,
    skipLine: (rawLine) => isSingleEmojiLine(rawLine),
  },
  {
    id: 'ban-not-but',
    msg: 'AI 经典升华对照壳（这不是……，而是……），删掉否定半句直接下判断',
    nonTechOnly: true,
    re: /(?:这|它|真正[^\n，,。！？!?]{0,6})(?:并?不是|并非)(?:(?!并?不是|并非)[^。！？!?\n]){1,35}[，,]\s*而是/g,
  },
  {
    id: 'ban-ai-cliche',
    msg: 'AI / 公关 / 大厂八股禁词',
    re: /(?:综上所述|显而易见|不难发现|毫无疑问|毋庸置疑|不可否认的是|归根结底|由此可见|双刃剑|未来可期|任重而道远|值得我们深思|欢迎批评指正|希望本文对你有所帮助|敬请谅解|抛砖引玉|才疏学浅|赋能|抓手|闭环|底层逻辑|痛点|护城河|降维打击|颗粒度|顶层设计|全链路|丝滑流畅|优雅地解决|干货满满|一文读懂)/g,
  },
  {
    id: 'ban-cyber-slop',
    msg: 'Gemini 高频味精词（赛博xxx），直接写具体对象',
    re: /赛博(?!朋克|空间|卖淫)[\u4e00-\u9fffA-Za-z0-9]{1,4}/g,
  },
  {
    id: 'ban-storyteller-boomer',
    msg: '中登评书 / 报幕腔 / 网文油腻词，换成 19 岁 CS 生直球口语',
    nonDocOnly: true,
    re: /(?:江湖上|瞅见|先把结论撂这|把结论撂这|先交体验税|交体验税|丑话说在前头|气死您|气死你|好家伙|差点气笑了)/g,
  },
  {
    id: 'ban-slang-syntax',
    msg: '`死老冯` 只能作定语修饰具体垃圾软件/物件，不可放句首当独立感叹词',
    nonDocOnly: true,
    re: /(?:^|[。！？!?\n]\s*)死老冯(?=[，,！!。])/g,
  },
  {
    id: 'ban-ai-fig-caption',
    msg: '禁用 AI/教科书式图注引导（如图所示 / 如下图所示 / 见下图 / 图1：），改紧邻极短冷面 `> 图注` 或裸砸',
    nonDocOnly: true,
    re: /(?:如图所示|如下图所示|见下图|图\s*[1-9一二三四五六七八九十]\s*[：:])/g,
  },
];

const WARN_LLM_TRANSITION_RE =
  /(?:更幽默的是|更猎奇的是|更要命的是|最他妈幽默的是|这就好比|平心而论|说穿了|猛一听|先省流[：:]|以下是测评)/g;

const WARN_NOT_BUT_RE = /(?:并?不是|并非)(?:(?!并?不是|并非)[^。！？!?\n]){1,45}而是/g;
const WARN_PROFANITY_RE = /他妈|死老冯|傻逼|狗屎/g;
const WARN_BANNED_MEME_RE = /嘉豪/g;
const JIAHAO_CRITIQUE_CONTEXT_RE = /(?:废除|提议|别再|不要再用|停止|滥用|叫\s*[“"']?嘉豪|重归名字)/;

export function lintCubkText(markdown, { mode = 'critique', baseDir = null } = {}) {
  if (!VALID_MODES.includes(mode)) {
    throw new RangeError(`Invalid mode "${mode}". Expected one of: ${VALID_MODES.join(', ')}`);
  }

  const normalized = String(markdown).replace(/\r\n/g, '\n');
  const rawLines = normalized.split('\n');
  const codeStripped = stripCodeAndComments(normalized, { mode });
  const masked = preprocessMarkdown(normalized, { mode });
  const maskedLines = masked.split('\n');

  const errors = [];
  const warnings = [];
  const errorNotButSpans = new Set();

  // 1. 行级硬红牌检测
  for (let i = 0; i < maskedLines.length; i++) {
    const line = maskedLines[i];
    const rawLine = rawLines[i] || '';
    const excerpt = rawLine.trim().slice(0, 90);

    for (const rule of RULES) {
      if (rule.nonDocOnly && mode === 'doc') continue;
      if (rule.nonTechOnly && mode === 'tech') continue;
      if (rule.skipLine && rule.skipLine(rawLine)) continue;

      const re = mode === 'tech' && rule.techRe ? rule.techRe : rule.re;
      re.lastIndex = 0;
      let m;
      while ((m = re.exec(line)) !== null) {
        errors.push({
          ruleId: rule.id,
          line: i + 1,
          match: m[0].trim(),
          message: rule.msg,
          excerpt,
        });
        if (rule.id === 'ban-not-but') {
          errorNotButSpans.add(`${i}:${m.index}:${m[0].length}`);
        }
      }
    }
  }

  // 2. 统计与分体裁软漂移告警层
  let headingCount = 0;
  let roarHeadingCount = 0;
  let exclaimCount = 0;
  let profanityCount = 0;
  let flavorCount = 0;
  const bodyChunks = [];

  for (let i = 0; i < maskedLines.length; i++) {
    const line = maskedLines[i];
    const rawLine = rawLines[i] || '';
    const excerpt = rawLine.trim().slice(0, 90);

    // 标题检测（含 roar 咆哮标题、banter 二级标题，以及标题内禁词/假代词/黑话统计）
    const hm = line.match(/^[ \t]*(#{1,6})\s+(.*)$/);
    const isHeading = Boolean(hm);
    if (hm) {
      headingCount++;
      const level = hm[1].length;
      const headingText = hm[2];
      if (mode !== 'doc' && /[！!]/.test(headingText)) {
        roarHeadingCount++;
        warnings.push({
          ruleId: 'warn-roar-heading',
          line: i + 1,
          match: headingText.trim().slice(0, 60),
          message: '标题含感叹号（真迹 0/312 标题含叹号），建议改冷面陈述标题',
          excerpt,
        });
      }
      if (mode === 'banter' && level === 2) {
        warnings.push({
          ruleId: 'warn-banter-heading',
          line: i + 1,
          match: hm[0].trim().slice(0, 60),
          message: 'banter 短动态模式不建议使用 `##` 二级标题',
          excerpt,
        });
      }
    }

    if (!isHeading) {
      bodyChunks.push(line);

      // 正文感叹号统计（排除 != 与图片已掩码）
      const exMatches = line.match(/(?:！|(?<![=!])!(?!=))/g);
      if (exMatches) exclaimCount += exMatches.length;

      // 粗口统计
      const profMatches = line.match(WARN_PROFANITY_RE);
      if (profMatches) profanityCount += profMatches.length;
    }

    // 原生标志口癖统计（标题与正文均计入）
    if (mode !== 'doc') {
      const flMatches = line.match(WARN_FLAVOR_RE);
      if (flMatches) flavorCount += flMatches.length;
    }

    // tech 模式下 —— 降级为 warning
    if (mode === 'tech') {
      const emRe = /——/g;
      let m;
      while ((m = emRe.exec(line)) !== null) {
        warnings.push({
          ruleId: 'warn-emdash',
          line: i + 1,
          match: m[0],
          message: 'tech 模式下破折号 —— 降级提示（个人口吻建议改逗号或括号）',
          excerpt,
        });
      }
    }

    // 非 tech/doc 模式下 方法论 降级提示
    if (mode !== 'tech' && mode !== 'doc') {
      const methRe = /方法论/g;
      let m;
      while ((m = methRe.exec(line)) !== null) {
        warnings.push({
          ruleId: 'warn-methodology',
          line: i + 1,
          match: m[0],
          message: '出现「方法论」，非技术报告语境下偏大厂/学术腔，建议改具体说法',
          excerpt,
        });
      }
    }

    // 普通 不是/并非…而是…（tech 全部 & 非 tech 中未被红牌捕获的概念纠偏）
    if (mode !== 'doc') {
      WARN_NOT_BUT_RE.lastIndex = 0;
      let m;
      while ((m = WARN_NOT_BUT_RE.exec(line)) !== null) {
        const key = `${i}:${m.index}:${m[0].length}`;
        // 跳过已被 ban-not-but 红牌覆盖或与其重叠的片段
        const covered = errorNotButSpans.has(key) || [...errorNotButSpans].some((s) => {
          const [li, idx, len] = s.split(':').map(Number);
          return li === i && m.index <= idx && m.index + m[0].length >= idx + len;
        });
        if (covered) continue;
        warnings.push({
          ruleId: 'warn-not-but',
          line: i + 1,
          match: m[0].trim(),
          message: '出现「不是/并非…而是…」对照结构（确认是否属必要技术事实纠偏）',
          excerpt,
        });
      }
    }

    // 假人设代词：老子
    if (mode !== 'doc') {
      const pRe = /老子/g;
      let m;
      while ((m = pRe.exec(line)) !== null) {
        warnings.push({
          ruleId: 'warn-fake-pronoun',
          line: i + 1,
          match: m[0],
          message: '全库 0 次「老子」，疑似贴吧大哥串台；建议改用 `笔者` 或 `我`',
          excerpt,
        });
      }
    }

    // 软 LLM 递进/说理/报幕过渡壳
    if (mode !== 'doc') {
      WARN_LLM_TRANSITION_RE.lastIndex = 0;
      let m;
      while ((m = WARN_LLM_TRANSITION_RE.exec(line)) !== null) {
        warnings.push({
          ruleId: 'warn-llm-transition',
          line: i + 1,
          match: m[0],
          message: '命中全库 0 次的软 LLM 过渡/报幕壳，建议删掉直接甩事实',
          excerpt,
        });
      }
    }

    // 长定语排比总结（单句 >= 5 个 `的、`）
    if (mode !== 'doc') {
      const sentences = line.split(/[。！？!?]/);
      for (const s of sentences) {
        const deCount = (s.match(/的、/g) || []).length;
        if (deCount >= 5) {
          warnings.push({
            ruleId: 'warn-parallel-rant',
            line: i + 1,
            match: `${deCount} 个「的、」排比`,
            message: '单句出现连续 >= 5 个「的、」长定语排比总结，疑似鬼畜结辩腔',
            excerpt,
          });
        }
      }
    }

    // 废除梗检测（仅保留非批评语境的「嘉豪」；已移除「滚木」限制以释放口癖生产力）
    if (mode !== 'doc') {
      WARN_BANNED_MEME_RE.lastIndex = 0;
      let m;
      while ((m = WARN_BANNED_MEME_RE.exec(line)) !== null) {
        if (JIAHAO_CRITIQUE_CONTEXT_RE.test(line)) continue;
        warnings.push({
          ruleId: 'warn-banned-meme',
          line: i + 1,
          match: m[0],
          message: '「嘉豪」为作者亲口呼吁废除的烂梗（非批评该词时请勿使用）',
          excerpt,
        });
      }

      WARN_COPIED_TROPE_RE.lastIndex = 0;
      while ((m = WARN_COPIED_TROPE_RE.exec(line)) !== null) {
        warnings.push({
          ruleId: 'warn-copied-trope',
          line: i + 1,
          match: m[0].trim(),
          message: '疑似照抄原站或 README 单篇一次性名场面（反同质化：请紧贴当前靶子技术死穴现造新比喻）',
          excerpt,
        });
      }

      WARN_BOOMER_TROPE_RE.lastIndex = 0;
      while ((m = WARN_BOOMER_TROPE_RE.exec(line)) !== null) {
        warnings.push({
          ruleId: 'warn-boomer-trope',
          line: i + 1,
          match: m[0],
          message: '命中全库 0 次的文青/公知老登历史艺术掉书袋典故，建议改用 19 岁工科生计算机/日常荒诞比喻',
          excerpt,
        });
      }
    }
  }

  const bodyText = bodyChunks.join('\n');
  const wordCount = countWordsAndCjk(bodyText);
  const cjkCount = countCjk(bodyText);
  const exclaimPer1k = wordCount > 0 ? Number(((exclaimCount * 1000) / wordCount).toFixed(2)) : 0;
  const profanityPer1k = wordCount > 0 ? Number(((profanityCount * 1000) / wordCount).toFixed(2)) : 0;
  const flavorPer1k = cjkCount > 0 ? Number(((flavorCount * 1000) / cjkCount).toFixed(2)) : 0;

  // 正文感叹号密度告警（字数 >= 300 时触发）
  if (mode !== 'doc' && wordCount >= 300) {
    const threshold = mode === 'critique' ? 1.0 : 0.5;
    if (exclaimPer1k > threshold) {
      warnings.push({
        ruleId: 'warn-exclaim-temp',
        line: 1,
        match: `${exclaimCount} 个叹号 / ${wordCount} 字 (${exclaimPer1k}/千字)`,
        message: `${mode} 模式感叹号密度超阈值（>${threshold}/千字），注意保持冷面标点反差`,
        excerpt: '',
      });
    }
  }

  // tech / readme 重粗口密度告警
  if ((mode === 'tech' || mode === 'readme') && wordCount >= 300 && profanityPer1k > 1.0) {
    warnings.push({
      ruleId: 'warn-mode-profanity',
      line: 1,
      match: `${profanityCount} 次粗口 / ${wordCount} 字 (${profanityPer1k}/千字)`,
      message: `${mode} 模式重粗口密度过高（>1.0/千字），容易和锐评体裁串味`,
      excerpt: '',
    });
  }

  // 提取非引用/非代码区域的全部外链与图片（供 old-meme-link / low-flavor / image rules 共用）
  const nonQuotedForUrls = codeStripped.replace(/^[ \t]*>.*$/gm, (m) => ' '.repeat(m.length));
  const foundUrls = mode !== 'doc' ? extractUrls(nonQuotedForUrls) : [];
  const foundImages = extractImages(nonQuotedForUrls);
  const imageCount = foundImages.length;
  const linkCount = foundUrls.length;
  const linkPer1k = cjkCount > 0 ? Number(((linkCount * 1000) / cjkCount).toFixed(2)) : 0;

  // 本地死图检测 & SEO 描述性 alt 告警（非 doc 模式）
  if (mode !== 'doc') {
    for (const img of foundImages) {
      const excerpt = (rawLines[img.line - 1] || '').trim().slice(0, 90);
      if (!isRemoteOrDataImageSrc(img.src)) {
        const cleanSrc = safeDecode(img.src.split(/[?#]/)[0]);
        const resolved = baseDir ? path.resolve(baseDir, cleanSrc) : path.resolve(cleanSrc);
        let ok = false;
        try {
          const st = fs.statSync(resolved);
          ok = st.isFile() && st.size >= 100;
        } catch {
          ok = false;
        }
        if (!ok) {
          errors.push({
            ruleId: 'ban-broken-local-image',
            line: img.line,
            match: img.src,
            message: '本地图片不存在或体积过小（<100 bytes），禁止死图占位',
            excerpt,
          });
        }
      }

      const trimmedAlt = img.alt.trim();
      if (trimmedAlt.length > 12 || SEO_ALT_RE.test(trimmedAlt)) {
        warnings.push({
          ruleId: 'warn-seo-image-alt',
          line: img.line,
          match: trimmedAlt.slice(0, 40),
          message: '真迹图片 alt 仅写 `1`/`Image`/`alt text`，勿写 SEO 描述性 alt',
          excerpt,
        });
      }
    }
  }

  // critique 模式：首段模型外号报菜名告警（防巴甫洛夫开篇堆砌）
  if (mode === 'critique') {
    const firstParaIdx = maskedLines.findIndex((l) => l.trim() && !/^[ \t]*#/.test(l));
    if (firstParaIdx !== -1) {
      const firstPara = maskedLines[firstParaIdx];
      const hitGroups = AI_MODEL_NICKNAME_GROUPS.filter((re) => re.test(firstPara));
      if (hitGroups.length >= 3) {
        warnings.push({
          ruleId: 'warn-opening-slang-pileup',
          line: firstParaIdx + 1,
          match: `首段同时堆砌 ${hitGroups.length} 家模型外号`,
          message: '开篇首段扎堆点名多家无关 AI 模型外号报菜名，请仅保留当前讨论实际涉及的对象',
          excerpt: (rawLines[firstParaIdx] || '').trim().slice(0, 90),
        });
      }
    }
  }

  // critique 模式：口癖与歪楼梗浓度过轻告警（反干瘪源码审计报告）
  if (mode === 'critique' && cjkCount >= 800) {
    if (flavorCount < 6 || flavorPer1k < 3.5 || linkPer1k < 4) {
      const reasons = [];
      if (flavorCount < 6) reasons.push(`口癖 ${flavorCount} 次 (<6)`);
      if (flavorPer1k < 3.5) reasons.push(`口癖密度 ${flavorPer1k}/千汉字 (<3.5)`);
      if (linkPer1k < 4) reasons.push(`超链密度 ${linkPer1k}/千汉字 (<4)`);
      warnings.push({
        ruleId: 'warn-low-flavor',
        line: 1,
        match: reasons.join('，'),
        message: '锐评口癖或歪楼梗浓度过轻，疑似滑回干瘪源码审计报告',
        excerpt: '',
      });
    }
    if (cjkCount >= 1000 && imageCount === 0) {
      warnings.push({
        ruleId: 'warn-no-meme-image',
        line: 1,
        match: `0 张配图 / ${cjkCount} 汉字`,
        message: '锐评长文未插入任何梗图或处刑配图，建议调用 `node scripts/meme-image.mjs search` 挑选 3~5 张先进梗图',
        excerpt: '',
      });
    }
  }

  // 照搬经典旧梗 URL 检测（基于保留了原始 URL 但排除了代码块/YAML/引用块之外的文本）
  if (mode !== 'doc') {
    for (const { url, line } of foundUrls) {
      const lowerRaw = url.toLowerCase();
      const lowerDecoded = safeDecode(url).toLowerCase();
      const hit = COPIED_MEME_URLS.find(
        (needle) => lowerRaw.includes(needle) || lowerDecoded.includes(needle),
      );
      if (hit) {
        warnings.push({
          ruleId: 'warn-copied-meme-link',
          line,
          match: url,
          message: '疑似照搬示例/旧文梗链，建议贴靶现造或裸写',
          excerpt: (rawLines[line - 1] || '').trim().slice(0, 90),
        });
      }
    }
  }

  return {
    mode,
    pass: errors.length === 0,
    errors,
    warnings,
    stats: {
      wordCount,
      cjkCount,
      exclaimCount,
      exclaimPer1k,
      profanityCount,
      profanityPer1k,
      flavorCount,
      flavorPer1k,
      linkCount,
      linkPer1k,
      imageCount,
      headingCount,
      roarHeadingCount,
    },
  };
}

export function formatLintReport(result, filePath = '<stdin>') {
  const status = result.pass ? 'PASS' : 'FAIL';
  const warnCount = result.warnings ? result.warnings.length : 0;
  const out = [`[${status}] ${filePath} (mode=${result.mode}, ${result.errors.length} errors, ${warnCount} warnings)`];
  for (const e of result.errors) {
    out.push(`  - [${e.ruleId}] L${e.line}: 命中「${e.match}」— ${e.message}`);
    if (e.excerpt) out.push(`    > ${e.excerpt}`);
  }
  if (warnCount > 0) {
    out.push(`  [WARN] (${warnCount})`);
    for (const w of result.warnings) {
      out.push(`  - [WARN ${w.ruleId}] L${w.line}: 命中「${w.match}」— ${w.message}`);
      if (w.excerpt) out.push(`    > ${w.excerpt}`);
    }
  }
  return out.join('\n');
}

function runCli(argv) {
  let mode = 'critique';
  let json = false;
  let strictWarnings = false;
  const files = [];

  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--help' || a === '-h') {
      console.log('Usage: node scripts/lint-cubk.mjs [--mode tech|critique|banter|readme|doc] [--strict-warnings] [--json] <file...>');
      process.exit(0);
    } else if (a === '--json') {
      json = true;
    } else if (a === '--strict-warnings') {
      strictWarnings = true;
    } else if (a === '--mode') {
      mode = argv[++i] || '';
    } else if (a.startsWith('--mode=')) {
      mode = a.slice(7);
    } else if (a.startsWith('-')) {
      console.error(`Unknown flag: ${a}`);
      process.exit(2);
    } else {
      files.push(a);
    }
  }

  if (!VALID_MODES.includes(mode) || files.length === 0) {
    console.error(`Invalid arguments. Mode must be one of [${VALID_MODES.join(', ')}] and at least 1 file is required.`);
    process.exit(2);
  }

  const results = [];
  let failed = 0;
  let warningCount = 0;
  for (const f of files) {
    if (!fs.existsSync(f)) {
      console.error(`File not found: ${f}`);
      process.exit(2);
    }
    const res = lintCubkText(fs.readFileSync(f, 'utf8'), {
      mode,
      baseDir: path.dirname(path.resolve(f)),
    });
    const fileFailed = !res.pass || (strictWarnings && res.warnings.length > 0);
    if (fileFailed) failed++;
    warningCount += res.warnings.length;
    results.push({ file: f, ...res });
    if (!json) console.log(formatLintReport(res, f));
  }

  if (json) {
    console.log(JSON.stringify({ mode, total: files.length, failed, warningCount, strictWarnings, results }, null, 2));
  }
  process.exit(failed > 0 ? 1 : 0);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  runCli(process.argv.slice(2));
}
