use cubk_writing::lint::{format_lint_report, is_valid_mode, lint_cubk_text, VALID_MODES};
use serde_json::json;
use std::path::Path;
use std::process::exit;

const USAGE: &str = "用法:\n  lint-cubk [--mode tech|critique|banter|readme|doc] [--strict-warnings] [--json] <file...>\n\n选项:\n  --mode <m>        体裁（默认 critique）\n  --strict-warnings 有 warning 也以非零退出\n  --json            输出 JSON";

fn print_usage() {
    println!("{USAGE}");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mode = "critique".to_string();
    let mut strict = false;
    let mut as_json = false;
    let mut files: Vec<String> = Vec::new();
    let mut index = 0;

    while index < args.len() {
        let arg = &args[index];
        match arg.as_str() {
            "--help" | "-h" => {
                print_usage();
                return;
            }
            "--json" => as_json = true,
            "--strict-warnings" => strict = true,
            "--mode" => {
                index += 1;
                if index >= args.len() {
                    eprintln!("错误: --mode 需要一个参数");
                    exit(2);
                }
                mode = args[index].clone();
            }
            other if other.starts_with("--mode=") => {
                mode = other["--mode=".len()..].to_string();
            }
            other if other.starts_with("--") => {
                eprintln!("未知选项: {other}");
                print_usage();
                exit(2);
            }
            other => files.push(other.to_string()),
        }
        index += 1;
    }

    if !is_valid_mode(&mode) {
        eprintln!(
            "Invalid mode \"{mode}\". Expected one of: {}",
            VALID_MODES.join(", ")
        );
        exit(2);
    }

    if files.is_empty() {
        print_usage();
        exit(2);
    }

    let mut failures = 0usize;
    let mut warnings_total = 0usize;
    let mut json_results = Vec::new();

    for file in &files {
        let markdown = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(err) => {
                eprintln!("[ERROR] 无法读取 {file}: {err}");
                exit(2);
            }
        };
        let base_dir = Path::new(file).parent().map(Path::to_path_buf);
        let result = match lint_cubk_text(&markdown, &mode, base_dir.as_deref()) {
            Ok(result) => result,
            Err(err) => {
                eprintln!("{err}");
                exit(2);
            }
        };

        if !result.pass {
            failures += 1;
        }
        warnings_total += result.warnings.len();

        if as_json {
            let mut value = serde_json::to_value(&result).expect("LintResult 可序列化");
            value["file"] = json!(file);
            json_results.push(value);
        } else {
            print!("{}", format_lint_report(&result, file));
        }
    }

    if as_json {
        let output = json!({
            "mode": mode,
            "total": files.len(),
            "failed": failures,
            "warningCount": warnings_total,
            "strictWarnings": strict,
            "results": json_results,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&output).expect("JSON 可序列化")
        );
    } else {
        println!(
            "\n模式: {mode} | 文件: {} | 红牌失败: {failures} | 告警: {warnings_total}",
            files.len()
        );
    }

    if failures > 0 || (strict && warnings_total > 0) {
        exit(1);
    }
}
