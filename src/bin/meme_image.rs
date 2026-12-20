use cubk_writing::meme::{
    format_bytes, search_meme_images, verify_image_url, verify_local_file, DEFAULT_MIN_BYTES,
    DEFAULT_REFERER, DEFAULT_TIMEOUT_MS,
};
use std::process::exit;

const USAGE: &str = "用法:
  meme-image search \"<关键词>\" [--limit 6] [--download <目录>] [--no-verify] [--json]
  meme-image verify <url_or_filepath...> [--json]

选项:
  --limit <n>       最多返回图片条数（默认 6）
  --download <dir>  下载落盘目录（优先无 Referer 拉取去水印原图，失败自动回退 embedUrl）
  --no-verify       跳过 Referer 防盗链与魔数验活
  --referer <url>   验活使用的 Referer（默认 https://cubk.cn/）
  --json            以 JSON 格式输出结果";

fn print_usage() {
    println!("{USAGE}");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut positionals: Vec<String> = Vec::new();
    let mut limit = 6usize;
    let mut download: Option<String> = None;
    let mut verify = true;
    let mut as_json = false;
    let mut referer = DEFAULT_REFERER.to_string();
    let mut help = false;

    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--help" || arg == "-h" {
            help = true;
        } else if arg == "--json" {
            as_json = true;
        } else if arg == "--no-verify" {
            verify = false;
        } else if arg == "--limit" {
            index += 1;
            limit = args
                .get(index)
                .and_then(|v| v.parse::<usize>().ok())
                .filter(|v| *v > 0)
                .unwrap_or(6);
        } else if let Some(value) = arg.strip_prefix("--limit=") {
            limit = value.parse::<usize>().ok().filter(|v| *v > 0).unwrap_or(6);
        } else if arg == "--download" {
            index += 1;
            download = args.get(index).cloned();
        } else if let Some(value) = arg.strip_prefix("--download=") {
            download = Some(value.to_string());
        } else if arg == "--referer" {
            index += 1;
            referer = args
                .get(index)
                .cloned()
                .unwrap_or_else(|| DEFAULT_REFERER.to_string());
        } else if let Some(value) = arg.strip_prefix("--referer=") {
            referer = value.to_string();
        } else {
            positionals.push(arg.clone());
        }
        index += 1;
    }

    if help || positionals.is_empty() {
        print_usage();
        exit(if help { 0 } else { 1 });
    }

    let command = positionals[0].clone();
    let rest = &positionals[1..];

    match command.as_str() {
        "search" => {
            let query = rest.join(" ");
            if query.trim().is_empty() {
                eprintln!("错误: 请提供搜索关键词，例如: search \"喝丝瓜汤 表情包\"");
                exit(1);
            }
            let output = match search_meme_images(
                &query,
                limit,
                verify,
                download.as_deref(),
                &referer,
                DEFAULT_TIMEOUT_MS,
                DEFAULT_MIN_BYTES,
            ) {
                Ok(output) => output,
                Err(err) => {
                    eprintln!("执行失败: {err}");
                    exit(1);
                }
            };

            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&output).expect("SearchOutput 可序列化")
                );
                return;
            }

            let source_summary = output
                .source_stats
                .iter()
                .map(|(name, stat)| {
                    if stat.ok {
                        format!("{name}:{}", stat.count)
                    } else {
                        format!("{name}:ERR({})", stat.error.as_deref().unwrap_or("unknown"))
                    }
                })
                .collect::<Vec<_>>()
                .join(" | ");
            println!(
                "关键词: {} | 命中 {}/{} | 耗时 {}ms",
                output.query,
                output.results.len(),
                output.total_candidates,
                output.elapsed_ms
            );
            println!("三源状态: {source_summary}");
            if output.results.is_empty() {
                println!("未找到通过校验的图片。");
                return;
            }
            for (idx, item) in output.results.iter().enumerate() {
                println!(
                    "\n[{}] ({}) {}",
                    idx + 1,
                    item.source,
                    if item.title.is_empty() {
                        "(无标题)"
                    } else {
                        &item.title
                    }
                );
                println!("    embedUrl : {}", item.embed_url);
                if !item.raw_url.is_empty() && item.raw_url != item.embed_url {
                    println!("    rawUrl   : {}", item.raw_url);
                }
                let mut meta = Vec::new();
                meta.push(if item.verified {
                    format!("已验活(Referer: {})", output.referer)
                } else {
                    "未验活".to_string()
                });
                if let Some(format) = &item.format {
                    meta.push(format.to_uppercase());
                }
                if let Some(bytes) = item.bytes {
                    meta.push(format!("{} ({} bytes)", format_bytes(bytes), bytes));
                }
                println!("    状态     : {}", meta.join(" | "));
                if let Some(local_path) = &item.local_path {
                    println!(
                        "    localPath: {} [{}]",
                        local_path,
                        item.download_strategy.as_deref().unwrap_or("")
                    );
                } else if let Some(error) = &item.download_error {
                    println!("    下载失败 : {error}");
                }
            }
        }
        "verify" => {
            if rest.is_empty() {
                eprintln!("错误: 请提供至少一个图片 URL 或本地文件路径");
                exit(1);
            }
            let checks: Vec<_> = rest
                .iter()
                .map(|target| {
                    let lower = target.to_lowercase();
                    if lower.starts_with("http://") || lower.starts_with("https://") {
                        verify_image_url(target, &referer, DEFAULT_TIMEOUT_MS, DEFAULT_MIN_BYTES)
                    } else {
                        verify_local_file(target, DEFAULT_MIN_BYTES)
                    }
                })
                .collect();

            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&checks).expect("VerifyResult 可序列化")
                );
                if checks.iter().any(|check| !check.ok) {
                    exit(1);
                }
                return;
            }

            let mut any_fail = false;
            for check in &checks {
                let target = check
                    .url
                    .as_deref()
                    .or(check.path.as_deref())
                    .unwrap_or("(unknown)");
                if check.ok {
                    println!(
                        "[OK]   {} | {} | {} bytes | {}ms",
                        target,
                        check.format.as_deref().unwrap_or("UNKNOWN").to_uppercase(),
                        check.bytes,
                        check.elapsed_ms
                    );
                } else {
                    any_fail = true;
                    println!(
                        "[FAIL] {} | reason={} | {} bytes | {}ms",
                        target,
                        check.reason.as_deref().unwrap_or("unknown"),
                        check.bytes,
                        check.elapsed_ms
                    );
                }
            }
            if any_fail {
                exit(1);
            }
        }
        other => {
            eprintln!("未知子命令: {other}");
            print_usage();
            exit(1);
        }
    }
}
