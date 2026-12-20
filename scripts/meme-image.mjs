#!/usr/bin/env node
/**
 * 免 Key 简中梗图 / 表情包检索、防盗链验活与无水印落盘工具（纯 Node.js 22+ 内置模块，零外部依赖）
 *
 * 导出接口：
 *   - searchMemeImages(query, options)
 *   - verifyImageUrl(url, options)
 *   - downloadMemeImage(url, destDir, filenameHint, options)
 *
 * CLI 用法：
 *   node scripts/meme-image.mjs search "<关键词>" [--limit 6] [--download <目录>] [--no-verify] [--json]
 *   node scripts/meme-image.mjs verify <url_or_filepath...> [--json]
 */

import { createHash } from 'node:crypto';
import { mkdir, readFile, stat, writeFile } from 'node:fs/promises';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const DEFAULT_UA =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';
const DEFAULT_REFERER = 'https://cubk.cn/';
const DEFAULT_TIMEOUT_MS = 4500;
const DEFAULT_MIN_BYTES = 2048;
const DEFAULT_MAX_PROBE_BYTES = 1024 * 1024 * 2;
const DEFAULT_VERIFY_CONCURRENCY = 8;

const BLOCKED_HOST_PATTERNS = [
  /(^|\.)699pic\.com$/i,
  /(^|\.)588ku\.com$/i,
  /(^|\.)nipic\.com$/i,
  /(^|\.)vcg\.com$/i,
  /(^|\.)veer\.com$/i,
  /(^|\.)shutterstock\.com$/i,
  /(^|\.)istockphoto\.com$/i,
  /(^|\.)gettyimages\.com$/i,
  /(^|\.)dreamstime\.com$/i,
  /(^|\.)123rf\.com$/i,
  /(^|\.)alamy\.com$/i,
  /(^|\.)ibaotu\.com$/i,
  /(^|\.)51yuansu\.com$/i,
  /(^|\.)90sheji\.com$/i,
  /(^|\.)58pic\.com$/i,
  /(^|\.)ooopic\.com$/i,
  /(^|\.)pic\.sogou\.com$/i,
];

const WATERMARK_STRIP_HOSTS = [/(^|\.)qiubiaoqing\.com$/i];

const NAMED_ENTITIES = {
  amp: '&',
  lt: '<',
  gt: '>',
  quot: '"',
  apos: "'",
  nbsp: ' ',
};

function decodeHtmlEntities(input) {
  if (!input) return '';
  return String(input).replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (match, entity) => {
    const lower = entity.toLowerCase();
    if (lower in NAMED_ENTITIES) return NAMED_ENTITIES[lower];
    if (lower.startsWith('#x')) {
      const code = Number.parseInt(lower.slice(2), 16);
      return Number.isFinite(code) ? String.fromCodePoint(code) : match;
    }
    if (lower.startsWith('#')) {
      const code = Number.parseInt(lower.slice(1), 10);
      return Number.isFinite(code) ? String.fromCodePoint(code) : match;
    }
    return match;
  });
}

function cleanTitle(raw) {
  if (!raw) return '';
  const stripped = String(raw).replace(/<[^>]*>/g, '');
  return decodeHtmlEntities(stripped).replace(/\s+/g, ' ').trim();
}

function normalizeHttpUrl(raw) {
  if (!raw || typeof raw !== 'string') return '';
  const trimmed = decodeHtmlEntities(raw.trim()).replace(/\\\//g, '/');
  if (!/^https?:\/\//i.test(trimmed)) return '';
  try {
    const u = new URL(trimmed);
    return u.href;
  } catch {
    return '';
  }
}

function isBlockedUrl(url) {
  if (!url) return true;
  try {
    const { hostname } = new URL(url);
    return BLOCKED_HOST_PATTERNS.some((re) => re.test(hostname));
  } catch {
    return true;
  }
}

function stripWatermarkQuery(url) {
  if (!url) return '';
  try {
    const u = new URL(url);
    const shouldStrip =
      WATERMARK_STRIP_HOSTS.some((re) => re.test(u.hostname)) ||
      /watermark/i.test(u.search);
    if (shouldStrip) {
      u.search = '';
      return u.href;
    }
    return url;
  } catch {
    return url;
  }
}

function detectImageFormat(buf) {
  if (!buf || buf.length < 4) return null;
  // PNG: 89 50 4E 47
  if (buf[0] === 0x89 && buf[1] === 0x50 && buf[2] === 0x4e && buf[3] === 0x47) {
    return { format: 'png', ext: '.png' };
  }
  // JPEG: FF D8 FF
  if (buf[0] === 0xff && buf[1] === 0xd8 && buf[2] === 0xff) {
    return { format: 'jpeg', ext: '.jpg' };
  }
  // GIF: 47 49 46 38 ("GIF8")
  if (buf[0] === 0x47 && buf[1] === 0x49 && buf[2] === 0x46 && buf[3] === 0x38) {
    return { format: 'gif', ext: '.gif' };
  }
  // WEBP: 52 49 46 46 .... 57 45 42 50 ("RIFF....WEBP")
  if (
    buf.length >= 12 &&
    buf[0] === 0x52 &&
    buf[1] === 0x49 &&
    buf[2] === 0x46 &&
    buf[3] === 0x46 &&
    buf[8] === 0x57 &&
    buf[9] === 0x45 &&
    buf[10] === 0x42 &&
    buf[11] === 0x50
  ) {
    return { format: 'webp', ext: '.webp' };
  }
  return null;
}

function sanitizeFilename(input, maxLen = 36) {
  const cleaned = String(input || 'meme')
    .replace(/[<>:"/\\|?*\x00-\x1f]/g, '_')
    .replace(/\s+/g, '_')
    .replace(/_+/g, '_')
    .replace(/^[._]+|[._]+$/g, '');
  const base = cleaned || 'meme';
  return base.length > maxLen ? base.slice(0, maxLen).replace(/_+$/g, '') : base;
}

function concatUint8Arrays(chunks, totalLength) {
  const out = new Uint8Array(totalLength);
  let offset = 0;
  for (const chunk of chunks) {
    out.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return out;
}

async function runWithConcurrency(items, concurrency, worker) {
  const results = new Array(items.length);
  let nextIndex = 0;
  const count = Math.max(1, Math.min(concurrency, items.length));

  async function runOne() {
    while (true) {
      const idx = nextIndex++;
      if (idx >= items.length) return;
      results[idx] = await worker(items[idx], idx);
    }
  }

  await Promise.all(Array.from({ length: count }, () => runOne()));
  return results;
}

// ============================================================================
// 三源检索引擎（百度图片 JSON + Bing 异步图片搜索 + 360 图片 JSON）
// ============================================================================

function parseBaiduFallback(text) {
  const items = [];
  const blockRe = /\{[^{}]*"middleURL"\s*:\s*"[^"]+"[^{}]*\}/g;
  const blocks = text.match(blockRe) || [];
  for (const block of blocks) {
    const mid = block.match(/"middleURL"\s*:\s*"([^"]+)"/)?.[1] || '';
    const thumb = block.match(/"thumbURL"\s*:\s*"([^"]+)"/)?.[1] || '';
    const title = block.match(/"fromPageTitleEnc"\s*:\s*"([^"]*)"/)?.[1] || '';
    if (mid || thumb) {
      items.push({ middleURL: mid, thumbURL: thumb, fromPageTitleEnc: title });
    }
  }
  if (items.length > 0) return items;

  // 最后兜底：按顺序扫描独立字段
  const midMatches = [...text.matchAll(/"middleURL"\s*:\s*"([^"]+)"/g)];
  const titleMatches = [...text.matchAll(/"fromPageTitleEnc"\s*:\s*"([^"]*)"/g)];
  for (let i = 0; i < midMatches.length; i++) {
    items.push({
      middleURL: midMatches[i][1],
      thumbURL: '',
      fromPageTitleEnc: titleMatches[i]?.[1] || '',
    });
  }
  return items;
}

async function searchBaidu(query, timeoutMs) {
  const url = `https://image.baidu.com/search/acjson?tn=resultjson_com&ipn=rj&ct=201326592&ie=utf-8&oe=utf-8&word=${encodeURIComponent(query)}&pn=0&rn=20`;
  const res = await fetch(url, {
    headers: {
      'User-Agent': DEFAULT_UA,
      Referer: 'https://image.baidu.com/',
      Accept: 'application/json, text/plain, */*',
      'Accept-Language': 'zh-CN,zh;q=0.9',
    },
    signal: AbortSignal.timeout(timeoutMs),
  });
  if (!res.ok) throw new Error(`Baidu HTTP ${res.status}`);
  const rawText = await res.text();
  const sanitized = rawText.replace(/\\(?!["\\/bfnrtu])/g, '\\\\');

  let rows = [];
  try {
    const parsed = JSON.parse(sanitized);
    rows = Array.isArray(parsed?.data) ? parsed.data : [];
  } catch {
    rows = parseBaiduFallback(rawText);
  }

  const candidates = [];
  for (const row of rows) {
    if (!row || typeof row !== 'object') continue;
    const middleUrl = normalizeHttpUrl(row.middleURL);
    const thumbUrl = normalizeHttpUrl(row.thumbURL);
    const embedCandidates = [middleUrl, thumbUrl].filter(Boolean);
    const primaryEmbed = embedCandidates[0];
    if (!primaryEmbed || isBlockedUrl(primaryEmbed)) continue;

    candidates.push({
      source: 'baidu',
      title: cleanTitle(row.fromPageTitleEnc || row.fromPageTitle || query),
      embedCandidates: [...new Set(embedCandidates)].filter((u) => !isBlockedUrl(u)),
      rawUrl: primaryEmbed,
      pageUrl: normalizeHttpUrl(row.fromURLHost ? `https://${row.fromURLHost}` : ''),
    });
  }
  return candidates;
}

async function searchBing(query, timeoutMs) {
  const url = `https://cn.bing.com/images/async?q=${encodeURIComponent(query)}&first=0&count=20&mmasync=1`;
  const res = await fetch(url, {
    headers: {
      'User-Agent': DEFAULT_UA,
      Referer: 'https://cn.bing.com/images',
      'Accept-Language': 'zh-CN,zh;q=0.9',
    },
    signal: AbortSignal.timeout(timeoutMs),
  });
  if (!res.ok) throw new Error(`Bing HTTP ${res.status}`);
  const html = await res.text();

  const candidates = [];
  const metaRe = /\bm="([^"]*?)"/g;
  for (const match of html.matchAll(metaRe)) {
    const decoded = decodeHtmlEntities(match[1]);
    let meta;
    try {
      meta = JSON.parse(decoded);
    } catch {
      continue;
    }
    const murl = normalizeHttpUrl(meta?.murl);
    const turl = normalizeHttpUrl(meta?.turl);
    if (!murl && !turl) continue;
    if (murl && isBlockedUrl(murl)) continue;

    const cleanRaw = murl ? stripWatermarkQuery(murl) : turl;
    // 外链候选同时评估去黑名单后的原图 murl 与 100% 免防盗链的 Bing 缩略图 turl
    const embedCandidates = [...new Set([murl, turl].filter((u) => u && !isBlockedUrl(u)))];
    if (embedCandidates.length === 0) continue;

    candidates.push({
      source: 'bing',
      title: cleanTitle(meta?.t || meta?.desc || query),
      embedCandidates,
      rawUrl: cleanRaw,
      pageUrl: normalizeHttpUrl(meta?.purl || ''),
    });
  }
  return candidates;
}

async function searchSo360(query, timeoutMs) {
  const url = `https://image.so.com/j?q=${encodeURIComponent(query)}&src=srp&sn=0&pn=15`;
  const res = await fetch(url, {
    headers: {
      'User-Agent': DEFAULT_UA,
      Referer: 'https://image.so.com/',
      Accept: 'application/json, text/plain, */*',
      'Accept-Language': 'zh-CN,zh;q=0.9',
    },
    signal: AbortSignal.timeout(timeoutMs),
  });
  if (!res.ok) throw new Error(`360 HTTP ${res.status}`);
  const parsed = await res.json();
  const list = Array.isArray(parsed?.list) ? parsed.list : [];

  const candidates = [];
  for (const row of list) {
    if (!row || typeof row !== 'object') continue;
    const imgUrl = normalizeHttpUrl(row.img);
    const thumbUrl = normalizeHttpUrl(row.thumb);
    if (imgUrl && isBlockedUrl(imgUrl)) continue;

    const embedCandidates = [...new Set([imgUrl, thumbUrl].filter((u) => u && !isBlockedUrl(u)))];
    if (embedCandidates.length === 0) continue;

    candidates.push({
      source: 'so360',
      title: cleanTitle(row.title || query),
      embedCandidates,
      rawUrl: imgUrl ? stripWatermarkQuery(imgUrl) : thumbUrl,
      pageUrl: normalizeHttpUrl(row.link || ''),
    });
  }
  return candidates;
}

function interleaveCandidates(lists) {
  const out = [];
  const maxLen = Math.max(0, ...lists.map((l) => l.length));
  for (let i = 0; i < maxLen; i++) {
    for (const list of lists) {
      if (i < list.length) out.push(list[i]);
    }
  }
  return out;
}

// ============================================================================
// 防盗链与魔数验活
// ============================================================================

/**
 * 校验公网图片 URL 是否在指定 Referer 下可访问、为真实图片且满足最小体积
 * @param {string} url
 * @param {object} [options]
 * @param {string} [options.referer='https://cubk.cn/']
 * @param {number} [options.timeoutMs=4500]
 * @param {number} [options.minBytes=2048]
 */
export async function verifyImageUrl(url, options = {}) {
  const start = Date.now();
  const referer = options.referer ?? DEFAULT_REFERER;
  const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;
  const minBytes = options.minBytes ?? DEFAULT_MIN_BYTES;

  const normalized = normalizeHttpUrl(url);
  if (!normalized) {
    return { ok: false, url, status: 0, contentType: '', format: null, bytes: 0, referer, reason: 'invalid_url', elapsedMs: Date.now() - start };
  }

  let reader;
  try {
    const headers = {
      'User-Agent': DEFAULT_UA,
      Accept: 'image/avif,image/webp,image/apng,image/*,*/*;q=0.8',
    };
    if (referer) headers.Referer = referer;

    const res = await fetch(normalized, {
      method: 'GET',
      redirect: 'follow',
      headers,
      signal: AbortSignal.timeout(timeoutMs),
    });

    const status = res.status;
    const contentType = (res.headers.get('content-type') || '').toLowerCase();
    const contentLengthHeader = Number.parseInt(res.headers.get('content-length') || '', 10);
    const hasContentLength = Number.isFinite(contentLengthHeader) && contentLengthHeader >= 0;

    if (status !== 200) {
      await res.body?.cancel().catch(() => {});
      return { ok: false, url: normalized, finalUrl: res.url, status, contentType, format: null, bytes: 0, referer, reason: `http_${status}`, elapsedMs: Date.now() - start };
    }

    if (hasContentLength && contentLengthHeader < minBytes) {
      await res.body?.cancel().catch(() => {});
      return { ok: false, url: normalized, finalUrl: res.url, status, contentType, format: null, bytes: contentLengthHeader, referer, reason: `too_small_${contentLengthHeader}`, elapsedMs: Date.now() - start };
    }

    const body = res.body;
    if (!body) {
      return { ok: false, url: normalized, finalUrl: res.url, status, contentType, format: null, bytes: 0, referer, reason: 'empty_body', elapsedMs: Date.now() - start };
    }

    reader = body.getReader();
    const chunks = [];
    let readBytes = 0;
    let detected = null;

    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      if (value && value.byteLength > 0) {
        chunks.push(value);
        readBytes += value.byteLength;

        if (!detected && readBytes >= 12) {
          const head = concatUint8Arrays(chunks, readBytes);
          detected = detectImageFormat(head);
          const isImageHeader = contentType.startsWith('image/');
          if (!detected && !isImageHeader) {
            await reader.cancel().catch(() => {});
            return { ok: false, url: normalized, finalUrl: res.url, status, contentType, format: null, bytes: readBytes, referer, reason: 'not_image', elapsedMs: Date.now() - start };
          }
        }

        // 已确认真实魔数/image header，且总体积已确定达到阈值，提前中止节省带宽
        const confirmedSize = hasContentLength ? contentLengthHeader : readBytes;
        const isImageHeader = contentType.startsWith('image/');
        if ((detected || isImageHeader) && confirmedSize >= minBytes && readBytes >= 16) {
          await reader.cancel().catch(() => {});
          return {
            ok: true,
            url: normalized,
            finalUrl: res.url,
            status,
            contentType,
            format: detected?.format || contentType.split('/')[1]?.split(';')[0] || 'unknown',
            ext: detected?.ext || '.bin',
            bytes: confirmedSize,
            bytesExact: hasContentLength,
            referer,
            elapsedMs: Date.now() - start,
          };
        }

        if (readBytes >= DEFAULT_MAX_PROBE_BYTES) {
          break;
        }
      }
    }

    if (readBytes < 12) {
      return { ok: false, url: normalized, finalUrl: res.url, status, contentType, format: null, bytes: readBytes, referer, reason: `too_small_${readBytes}`, elapsedMs: Date.now() - start };
    }

    const head = concatUint8Arrays(chunks, Math.min(readBytes, 16));
    detected = detected || detectImageFormat(head);
    const isImageHeader = contentType.startsWith('image/');
    const finalBytes = hasContentLength ? contentLengthHeader : readBytes;

    if (!detected && !isImageHeader) {
      return { ok: false, url: normalized, finalUrl: res.url, status, contentType, format: null, bytes: finalBytes, referer, reason: 'not_image', elapsedMs: Date.now() - start };
    }
    if (finalBytes < minBytes) {
      return { ok: false, url: normalized, finalUrl: res.url, status, contentType, format: detected?.format || null, bytes: finalBytes, referer, reason: `too_small_${finalBytes}`, elapsedMs: Date.now() - start };
    }

    return {
      ok: true,
      url: normalized,
      finalUrl: res.url,
      status,
      contentType,
      format: detected?.format || contentType.split('/')[1]?.split(';')[0] || 'unknown',
      ext: detected?.ext || '.bin',
      bytes: finalBytes,
      bytesExact: hasContentLength,
      referer,
      elapsedMs: Date.now() - start,
    };
  } catch (err) {
    if (reader) {
      await reader.cancel().catch(() => {});
    }
    const reason = err?.name === 'TimeoutError' || err?.name === 'AbortError' ? 'timeout' : String(err?.message || err);
    return { ok: false, url: normalized, status: 0, contentType: '', format: null, bytes: 0, referer, reason, elapsedMs: Date.now() - start };
  }
}

async function verifyLocalFile(filePath, minBytes = DEFAULT_MIN_BYTES) {
  const start = Date.now();
  const absPath = resolve(filePath);
  try {
    const info = await stat(absPath);
    if (!info.isFile()) {
      return { ok: false, path: absPath, bytes: 0, format: null, reason: 'not_a_file', elapsedMs: Date.now() - start };
    }
    const buf = await readFile(absPath);
    const detected = detectImageFormat(buf);
    if (!detected) {
      return { ok: false, path: absPath, bytes: buf.byteLength, format: null, reason: 'invalid_magic', elapsedMs: Date.now() - start };
    }
    if (buf.byteLength < minBytes) {
      return { ok: false, path: absPath, bytes: buf.byteLength, format: detected.format, reason: `too_small_${buf.byteLength}`, elapsedMs: Date.now() - start };
    }
    return { ok: true, path: absPath, bytes: buf.byteLength, format: detected.format, ext: detected.ext, elapsedMs: Date.now() - start };
  } catch (err) {
    return { ok: false, path: absPath, bytes: 0, format: null, reason: String(err?.message || err), elapsedMs: Date.now() - start };
  }
}

// ============================================================================
// 一键无水印落盘
// ============================================================================

async function fetchImageBuffer(url, { referer = '', timeoutMs = 6000, minBytes = DEFAULT_MIN_BYTES } = {}) {
  const headers = {
    'User-Agent': DEFAULT_UA,
    Accept: 'image/avif,image/webp,image/apng,image/*,*/*;q=0.8',
  };
  if (referer) headers.Referer = referer;

  const res = await fetch(url, {
    method: 'GET',
    redirect: 'follow',
    headers,
    signal: AbortSignal.timeout(timeoutMs),
  });
  if (!res.ok) {
    throw new Error(`HTTP ${res.status}`);
  }
  const ab = await res.arrayBuffer();
  const buf = new Uint8Array(ab);
  if (buf.byteLength < minBytes) {
    throw new Error(`Image too small (${buf.byteLength} bytes < ${minBytes})`);
  }
  const detected = detectImageFormat(buf);
  if (!detected) {
    throw new Error(`Invalid image magic bytes (content-type: ${res.headers.get('content-type') || 'none'})`);
  }
  return { buf, detected, contentType: res.headers.get('content-type') || '', finalUrl: res.url };
}

/**
 * 下载图片到目标目录，优先尝试去水印原图（无 Referer），失败/403 时回退到 fallbackUrl
 * @param {string} url
 * @param {string} destDir
 * @param {string} [filenameHint='meme']
 * @param {object} [options]
 * @param {string|null} [options.fallbackUrl=null]
 * @param {string} [options.referer='']
 * @param {number} [options.timeoutMs=6000]
 * @param {number} [options.minBytes=2048]
 */
export async function downloadMemeImage(url, destDir, filenameHint = 'meme', options = {}) {
  const normalizedUrl = normalizeHttpUrl(url);
  const strippedUrl = normalizedUrl ? stripWatermarkQuery(normalizedUrl) : '';
  const fallbackUrl = options.fallbackUrl ? normalizeHttpUrl(options.fallbackUrl) : '';
  const timeoutMs = options.timeoutMs ?? 6000;
  const minBytes = options.minBytes ?? DEFAULT_MIN_BYTES;

  const attempts = [];
  if (strippedUrl) {
    attempts.push({
      url: strippedUrl,
      referer: '',
      label: strippedUrl !== normalizedUrl ? 'raw_watermark_stripped' : 'raw_direct',
    });
  }
  if (normalizedUrl && normalizedUrl !== strippedUrl) {
    attempts.push({ url: normalizedUrl, referer: '', label: 'raw_original' });
  }
  if (fallbackUrl && !attempts.some((a) => a.url === fallbackUrl)) {
    attempts.push({ url: fallbackUrl, referer: options.referer || '', label: 'fallback_embed' });
  }

  if (attempts.length === 0) {
    throw new Error(`No valid image URL to download: ${url}`);
  }

  const errors = [];
  let chosen = null;
  let usedAttempt = null;

  for (const attempt of attempts) {
    try {
      chosen = await fetchImageBuffer(attempt.url, {
        referer: attempt.referer,
        timeoutMs,
        minBytes,
      });
      usedAttempt = attempt;
      break;
    } catch (err) {
      errors.push(`${attempt.label}(${attempt.url}): ${err?.message || err}`);
    }
  }

  if (!chosen || !usedAttempt) {
    throw new Error(`All download attempts failed: ${errors.join(' | ')}`);
  }

  await mkdir(destDir, { recursive: true });
  const hash = createHash('sha1').update(usedAttempt.url).digest('hex').slice(0, 8);
  const safeName = sanitizeFilename(filenameHint);
  const fileName = `${safeName}_${hash}${chosen.detected.ext}`;
  const localPath = join(resolve(destDir), fileName);
  await writeFile(localPath, chosen.buf);

  return {
    ok: true,
    localPath,
    fileName,
    url: usedAttempt.url,
    usedFallback: usedAttempt.label === 'fallback_embed',
    strategy: usedAttempt.label,
    format: chosen.detected.format,
    ext: chosen.detected.ext,
    bytes: chosen.buf.byteLength,
  };
}

// ============================================================================
// 主检索入口
// ============================================================================

/**
 * 三源并发检索梗图并按需验活与无水印落盘
 * @param {string} query
 * @param {object} [options]
 * @param {number} [options.limit=6]
 * @param {boolean} [options.verify=true]
 * @param {string|null} [options.downloadDir=null]
 * @param {string} [options.referer='https://cubk.cn/']
 * @param {number} [options.timeoutMs=4500]
 * @param {number} [options.minBytes=2048]
 */
export async function searchMemeImages(query, options = {}) {
  const trimmedQuery = String(query || '').trim();
  if (!trimmedQuery) {
    throw new Error('searchMemeImages requires a non-empty query string');
  }

  const start = Date.now();
  const limit = Math.max(1, Number.parseInt(String(options.limit ?? 6), 10) || 6);
  const verify = options.verify !== false;
  const referer = options.referer ?? DEFAULT_REFERER;
  const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;
  const minBytes = options.minBytes ?? DEFAULT_MIN_BYTES;
  const downloadDir = options.downloadDir || null;

  const sourceDefs = [
    { name: 'baidu', fn: () => searchBaidu(trimmedQuery, timeoutMs) },
    { name: 'bing', fn: () => searchBing(trimmedQuery, timeoutMs) },
    { name: 'so360', fn: () => searchSo360(trimmedQuery, timeoutMs) },
  ];

  const settled = await Promise.allSettled(sourceDefs.map((s) => s.fn()));
  const sourceStats = {};
  const lists = [];

  for (let i = 0; i < sourceDefs.length; i++) {
    const name = sourceDefs[i].name;
    const result = settled[i];
    if (result.status === 'fulfilled') {
      sourceStats[name] = { ok: true, count: result.value.length };
      lists.push(result.value);
    } else {
      sourceStats[name] = { ok: false, count: 0, error: String(result.reason?.message || result.reason) };
      lists.push([]);
    }
  }

  // 三源交错合并并按主 URL 去重，避免单源霸屏
  const interleaved = interleaveCandidates(lists);
  const seenKey = new Set();
  const deduped = [];
  for (const item of interleaved) {
    const key = item.rawUrl || item.embedCandidates[0];
    if (!key || seenKey.has(key)) continue;
    seenKey.add(key);
    deduped.push(item);
  }

  const results = [];
  const usedEmbedUrls = new Set();

  if (!verify) {
    for (const item of deduped) {
      if (results.length >= limit) break;
      const embedUrl = item.embedCandidates[0];
      if (!embedUrl || usedEmbedUrls.has(embedUrl)) continue;
      usedEmbedUrls.add(embedUrl);
      results.push({
        source: item.source,
        title: item.title,
        embedUrl,
        rawUrl: item.rawUrl,
        verified: false,
        format: null,
        bytes: null,
        localPath: null,
      });
    }
  } else {
    // 验活阶段优先保留足量候选（最多取 limit * 4 或 24，防过多无效外链拖慢）
    const probePool = deduped.slice(0, Math.min(deduped.length, Math.max(limit * 4, 24)));
    const verifiedList = await runWithConcurrency(
      probePool,
      DEFAULT_VERIFY_CONCURRENCY,
      async (item) => {
        for (const candidateUrl of item.embedCandidates) {
          const check = await verifyImageUrl(candidateUrl, { referer, timeoutMs, minBytes });
          if (check.ok) {
            return {
              source: item.source,
              title: item.title,
              embedUrl: candidateUrl,
              rawUrl: item.rawUrl || candidateUrl,
              verified: true,
              status: check.status,
              format: check.format,
              bytes: check.bytes,
              bytesExact: check.bytesExact,
              referer,
              isHttps: candidateUrl.startsWith('https://'),
              localPath: null,
            };
          }
        }
        return null;
      },
    );

    const passed = verifiedList.filter(Boolean);
    // HTTPS 优先，保留原本三源交错顺序
    passed.sort((a, b) => Number(b.isHttps) - Number(a.isHttps));

    for (const entry of passed) {
      if (results.length >= limit) break;
      if (usedEmbedUrls.has(entry.embedUrl)) continue;
      usedEmbedUrls.add(entry.embedUrl);
      const { isHttps: _ignore, ...cleanEntry } = entry;
      results.push(cleanEntry);
    }
  }

  if (downloadDir && results.length > 0) {
    await Promise.all(
      results.map(async (item, idx) => {
        const prefix = String(idx + 1).padStart(2, '0');
        const hint = `${prefix}_${sanitizeFilename(item.title || trimmedQuery, 24)}`;
        try {
          const dl = await downloadMemeImage(item.rawUrl || item.embedUrl, downloadDir, hint, {
            fallbackUrl: item.embedUrl,
            timeoutMs: Math.max(timeoutMs, 6000),
            minBytes,
          });
          item.localPath = dl.localPath;
          item.bytes = dl.bytes;
          item.format = dl.format;
          item.downloadStrategy = dl.strategy;
          item.usedFallback = dl.usedFallback;
        } catch (err) {
          item.localPath = null;
          item.downloadError = String(err?.message || err);
        }
      }),
    );
  }

  return {
    query: trimmedQuery,
    verified: verify,
    referer,
    totalCandidates: deduped.length,
    sourceStats,
    results,
    elapsedMs: Date.now() - start,
  };
}

// ============================================================================
// CLI 入口
// ============================================================================

function parseCliArgs(argv) {
  const positionals = [];
  const flags = {
    limit: 6,
    download: null,
    verify: true,
    json: false,
    referer: DEFAULT_REFERER,
    help: false,
  };

  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--help' || arg === '-h') {
      flags.help = true;
    } else if (arg === '--json') {
      flags.json = true;
    } else if (arg === '--no-verify') {
      flags.verify = false;
    } else if (arg === '--limit') {
      flags.limit = Number.parseInt(argv[++i] || '6', 10) || 6;
    } else if (arg.startsWith('--limit=')) {
      flags.limit = Number.parseInt(arg.slice(8), 10) || 6;
    } else if (arg === '--download') {
      flags.download = argv[++i] || null;
    } else if (arg.startsWith('--download=')) {
      flags.download = arg.slice(11) || null;
    } else if (arg === '--referer') {
      flags.referer = argv[++i] ?? DEFAULT_REFERER;
    } else if (arg.startsWith('--referer=')) {
      flags.referer = arg.slice(10);
    } else {
      positionals.push(arg);
    }
  }

  return { positionals, flags };
}

function printHelp() {
  console.log(`用法:
  node scripts/meme-image.mjs search "<关键词>" [--limit 6] [--download <目录>] [--no-verify] [--json]
  node scripts/meme-image.mjs verify <url_or_filepath...> [--json]

选项:
  --limit <n>       最多返回图片条数（默认 6）
  --download <dir>  下载落盘目录（优先无 Referer 拉取去水印原图，失败自动回退 embedUrl）
  --no-verify       跳过 Referer 防盗链与魔数验活
  --referer <url>   验活使用的 Referer（默认 https://cubk.cn/）
  --json            以 JSON 格式输出结果`);
}

function formatBytes(bytes) {
  if (!Number.isFinite(bytes) || bytes <= 0) return 'unknown';
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

async function runCli() {
  const { positionals, flags } = parseCliArgs(process.argv.slice(2));
  const [cmd, ...rest] = positionals;

  if (flags.help || !cmd) {
    printHelp();
    process.exit(flags.help ? 0 : 1);
  }

  if (cmd === 'search') {
    const query = rest.join(' ').trim();
    if (!query) {
      console.error('错误: 请提供搜索关键词，例如: search "喝丝瓜汤 表情包"');
      process.exit(1);
    }
    const output = await searchMemeImages(query, {
      limit: flags.limit,
      verify: flags.verify,
      downloadDir: flags.download,
      referer: flags.referer,
    });

    if (flags.json) {
      console.log(JSON.stringify(output, null, 2));
      return;
    }

    const srcSummary = Object.entries(output.sourceStats)
      .map(([k, v]) => (v.ok ? `${k}:${v.count}` : `${k}:ERR(${v.error})`))
      .join(' | ');
    console.log(`关键词: ${output.query} | 命中 ${output.results.length}/${output.totalCandidates} | 耗时 ${output.elapsedMs}ms`);
    console.log(`三源状态: ${srcSummary}`);
    if (output.results.length === 0) {
      console.log('未找到通过校验的图片。');
      return;
    }

    output.results.forEach((item, idx) => {
      console.log(`\n[${idx + 1}] (${item.source}) ${item.title || '(无标题)'}`);
      console.log(`    embedUrl : ${item.embedUrl}`);
      if (item.rawUrl && item.rawUrl !== item.embedUrl) {
        console.log(`    rawUrl   : ${item.rawUrl}`);
      }
      const meta = [
        item.verified ? `已验活(Referer: ${output.referer})` : '未验活',
        item.format ? item.format.toUpperCase() : '',
        item.bytes ? `${formatBytes(item.bytes)} (${item.bytes} bytes)` : '',
      ].filter(Boolean);
      console.log(`    状态     : ${meta.join(' | ')}`);
      if (item.localPath) {
        console.log(`    localPath: ${item.localPath} [${item.downloadStrategy}]`);
      } else if (item.downloadError) {
        console.log(`    下载失败 : ${item.downloadError}`);
      }
    });
    return;
  }

  if (cmd === 'verify') {
    if (rest.length === 0) {
      console.error('错误: 请提供至少一个图片 URL 或本地文件路径');
      process.exit(1);
    }
    const checks = await Promise.all(
      rest.map((target) =>
        /^https?:\/\//i.test(target)
          ? verifyImageUrl(target, { referer: flags.referer })
          : verifyLocalFile(target),
      ),
    );

    if (flags.json) {
      console.log(JSON.stringify(checks, null, 2));
      if (checks.some((c) => !c.ok)) process.exitCode = 1;
      return;
    }

    let anyFail = false;
    for (const c of checks) {
      const target = c.url || c.path;
      if (c.ok) {
        console.log(`[OK]   ${target} | ${c.format?.toUpperCase()} | ${c.bytes} bytes | ${c.elapsedMs}ms`);
      } else {
        anyFail = true;
        console.log(`[FAIL] ${target} | reason=${c.reason} | ${c.bytes} bytes | ${c.elapsedMs}ms`);
      }
    }
    if (anyFail) process.exitCode = 1;
    return;
  }

  console.error(`未知子命令: ${cmd}`);
  printHelp();
  process.exit(1);
}

const isMain = process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  runCli().catch((err) => {
    console.error(`执行失败: ${err?.stack || err?.message || err}`);
    process.exit(1);
  });
}
