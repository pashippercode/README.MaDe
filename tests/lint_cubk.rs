use cubk_writing::lint::{format_lint_report, lint_cubk_text, preprocess_markdown, VALID_MODES};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn lint(text: &str, mode: &str) -> cubk_writing::lint::LintResult {
    lint_cubk_text(text, mode, None).expect("模式合法")
}

fn issue_ids(issues: &[cubk_writing::lint::Issue]) -> HashSet<&str> {
    issues.iter().map(|issue| issue.rule_id.as_str()).collect()
}

fn matches_of<'a>(issues: &'a [cubk_writing::lint::Issue], rule: &str) -> Vec<&'a str> {
    issues
        .iter()
        .filter(|issue| issue.rule_id == rule)
        .map(|issue| issue.matched.as_str())
        .collect()
}

fn tech_files() -> HashSet<&'static str> {
    [
        "arkose-captcha-research.md",
        "dumping-leetcode.md",
        "how-baidu-netdisk-crashing-minecraft.md",
        "implementing-event-system.md",
        "lifting-ysm-mxc-format.md",
        "obliterating-zelix-klass-master.md",
        "openysm-technical-report.md",
        "reversing-moon-client-4-0.md",
        "reversing-novoline.md",
        "wplace-protocol.md",
        "yes-steve-model-technical-report.md",
        "ysm-protocol-security.md",
    ]
    .into_iter()
    .collect()
}

#[test]
fn valid_modes_and_invalid_mode_error() {
    assert_eq!(VALID_MODES, ["tech", "critique", "banter", "readme", "doc"]);
    assert!(lint_cubk_text("test", "invalid", None).is_err());
}

#[test]
fn blocks_punctuation_emoji_sycophancy_not_but_ai_cliche_and_cyber_slop() {
    let bad = "🚀💩😡 这不是优化，而是赋能——总而言之这坨赛博肉骨粉值得我们深思……（恼）（大恼）（男人叹气声）";
    let res = lint(bad, "critique");
    assert!(!res.pass);
    let ids = issue_ids(&res.errors);
    for rule in [
        "ban-emoji",
        "ban-not-but",
        "ban-punct",
        "ban-ai-cliche",
        "ban-cyber-slop",
    ] {
        assert!(ids.contains(rule), "缺少红牌 {rule}");
    }
    assert_eq!(matches_of(&res.errors, "ban-emoji"), ["🚀", "💩", "😡"]);
}

#[test]
fn allows_real_original_phrases_and_single_reaction_emoji_lines() {
    let good = [
        "玩《赛博朋克2077》时候开 `——不是而是` 不会误报，这个死老冯东西写得真烂。。",
        "总而言之这东西值得注意的是真有保姆级槽点，骂赛博卖淫对不对时他不接茬。",
        "🤝",
        "```js",
        "// 赛博肉骨粉 —— 🚀",
        "```",
    ]
    .join("\n");
    let res = lint(&good, "critique");
    assert!(res.pass, "{:?}", res.errors);
    assert!(!issue_ids(&res.errors).contains("ban-cyber-slop"));

    let meth = lint("这套方法论有点大厂味。", "critique");
    assert!(meth.pass);
    assert!(issue_ids(&meth.warnings).contains("warn-methodology"));
}

#[test]
fn exempts_quote_blocks_images_bold_lines_irony_targets_and_meta_parens() {
    let sample = [
        "> 黎曼猜想被证明了✨，全链路赋能——这不是工具，而是未来……",
        "![说明！](https://example.com/a_(b).png)",
        "**\"激战持续了数个小时……最终我们攻克了新城。\"**",
        "在这个被\"这不是……而是……\"灌满的互联网里。",
        "长长的 README（通常包含🚀）让人绷不住。",
    ]
    .join("\n");
    let res = lint(&sample, "critique");
    assert!(res.pass, "{:?}", res.errors);
    assert_eq!(res.stats.exclaim_count, 0);
}

#[test]
fn markdown_link_urls_support_balanced_parentheses() {
    let line = "看[特工](https://zh.wikipedia.org/wiki/%E5%8C%97%E9%A2%A8_(2018%E5%B9%B4%E9%9B%BB%E5%BD%B1))和后文。\n第二行。";
    let masked = preprocess_markdown(line, "critique");
    assert_eq!(masked.split('\n').count(), 2);
    assert!(
        masked.contains("看[特工](") && !masked.contains("2018"),
        "{masked}"
    );
}

#[test]
fn blocks_storyteller_trope_and_slang_sentence_initial() {
    let bad = "死老冯，江湖上总有好家伙先把结论撂这，骂前先交体验税，气死您。";
    let res = lint(bad, "critique");
    let ids = issue_ids(&res.errors);
    assert!(ids.contains("ban-slang-syntax"));
    assert!(ids.contains("ban-storyteller-boomer"));
}

#[test]
fn doc_mode_exempts_hey_deepseek_irony_section() {
    let doc = "## 文笔概要 / hey deepseek sum it up\n- 这不是A，而是B\n## 下一节\n正常说明。";
    assert!(lint(doc, "doc").pass);
    assert!(!lint(doc, "critique").pass);
}

#[test]
fn tech_mode_downgrades_dash_and_not_but_to_warnings() {
    let text = "系统并非栈指令，而是语法树——这是本项目的方法论。";
    let tech = lint(text, "tech");
    assert!(tech.pass);
    let ids = issue_ids(&tech.warnings);
    assert!(ids.contains("warn-emdash"));
    assert!(ids.contains("warn-not-but"));
    assert!(!ids.contains("warn-methodology"));

    let crit = lint("这并非栈指令，而是语法树——这是方法论。", "critique");
    assert!(!crit.pass);
    let ids = issue_ids(&crit.errors);
    assert!(ids.contains("ban-punct"));
    assert!(ids.contains("ban-not-but"));
}

#[test]
fn tech_and_readme_detect_profanity_density_and_banter_detects_h2() {
    let prof = "这他妈就是坨狗屎。".repeat(40);
    for mode in ["tech", "readme"] {
        let res = lint(&prof, mode);
        assert!(issue_ids(&res.warnings).contains("warn-mode-profanity"));
    }
    let banter = lint("## 居然写了个二级标题\n一逗到底随便骂两句", "banter");
    assert!(issue_ids(&banter.warnings).contains("warn-banter-heading"));
}

#[test]
fn fake_cubk_probe_triggers_all_core_warnings() {
    let probe = [
        "### **那我问你！** 老子今天就喷爆！",
        "以下是测评：先省流：更要命的是，这就好比平心而论说穿了猛一听很强。",
        "一个大的、丑的、慢的、笨的、烂的、没有文档的、连测试都跑不过的垃圾。",
        "这玩意纯属滚木，简直太嘉豪了，蒙古溜溜梅无损音频狗屁通死老冯全给你安排上。",
        "看 [开源](https://en.wikipedia.org/wiki/Openwashing) 和 [Claude](https://gta.fandom.com/wiki/Claude) 还有 [老狗屎](https://github.com/Ray-T-r/Minecraft-Forbric-mod-loader/issues/59)。",
        "这还不够，看 [过时](https://cjjc.weblio.jp/content/%E8%BF%87%E6%97%B6) 和 [傻子](https://baike.baidu.com/item/%E5%82%BB%E5%AD%90/1203902)。",
    ]
    .join("\n");
    let probe = format!("{probe}\n{}", "写得太烂了！".repeat(60));

    let res = lint(&probe, "critique");
    let ids = issue_ids(&res.warnings);
    for rule in [
        "warn-roar-heading",
        "warn-fake-pronoun",
        "warn-llm-transition",
        "warn-parallel-rant",
        "warn-banned-meme",
        "warn-copied-meme-link",
        "warn-exclaim-temp",
    ] {
        assert!(ids.contains(rule), "缺少告警 {rule}，实际: {ids:?}");
    }
    assert!(!ids.contains("warn-slang-binge"));
    assert_eq!(matches_of(&res.warnings, "warn-banned-meme"), ["嘉豪"]);
    assert_eq!(matches_of(&res.warnings, "warn-copied-meme-link").len(), 5);
    assert!(format_lint_report(&res, "probe.md").contains("[WARN]"));
}

#[test]
fn critique_low_flavor_detection_and_exemption() {
    let dry_audit = "这个编译器的构建脚本存在明显的可靠性问题，源码体积和网络传言不一致，部分测试使用异常路径满足了类型契约。".repeat(20);
    assert!(issue_ids(&lint(&dry_audit, "critique").warnings).contains("warn-low-flavor"));
    assert!(!issue_ids(&lint(&dry_audit, "tech").warnings).contains("warn-low-flavor"));

    let non_ai = [
        "很显然这个播放器的渲染管线打开就令人蒙古，实际上这帮草台班子最轮椅的操作就是拿死老冯弹窗给解码线程直接操飞了说是，",
        "看 [这个](https://example.com/1) 和 [那个](https://example.com/2) 和 [这里](https://example.com/3) 还有 [那里](https://example.com/4)。",
        "雷霆会员弹窗让人有点绷不住，只能说内部状态机错误拉出了精品大果，什么意味。？是这样的吗。。",
    ]
    .join("\n")
    .repeat(5);
    let res = lint(&non_ai, "critique");
    assert!(
        !issue_ids(&res.warnings).contains("warn-low-flavor"),
        "{:?}",
        res.warnings
    );
}

#[test]
fn anti_homogenization_gate() {
    let homo = [
        "我平时拿小克、狗屁通、大肥鱼还有大烧货写代码，今天来看看这个项目。",
        "以下是笔者使用 PowerPoint™ 在 5 普朗克时间内制作的架构图，简直是集百家之短的 Winacunix。",
        "看完笑掉我 2147483648 颗睾丸导致溢出，当场大脑空指针异常，场面堪比等待戈多和波将金村的巴甫洛夫实验。",
    ]
    .join("\n");
    let res = lint(&homo, "critique");
    let ids = issue_ids(&res.warnings);
    assert!(ids.contains("warn-opening-slang-pileup"));
    assert!(ids.contains("warn-copied-trope"));
    assert!(ids.contains("warn-boomer-trope"));
}

#[test]
fn criticizing_jiahao_does_not_trigger_banned_meme() {
    let res = lint("我提议废除嘉豪，让嘉豪二字重归名字。", "banter");
    assert!(!issue_ids(&res.warnings).contains("warn-banned-meme"));
}

#[test]
fn broken_local_images_ai_figure_captions_seo_alt_and_image_count() {
    let dir = tempfile::tempdir().expect("临时目录");
    let ok_png = dir.path().join("ok.png");
    let tiny_png = dir.path().join("tiny.png");
    std::fs::write(&ok_png, vec![0x41u8; 200]).unwrap();
    std::fs::write(&tiny_png, vec![0x41u8; 32]).unwrap();

    let md = [
        "![1](./ok.png)",
        "![一张非常生动有趣的搞笑表情包](./tiny.png)",
        "![Image](./missing.png)",
        "<img src=\"https://example.com/a.webp\" alt=\"截图展示了报错界面细节\">",
        "如图所示，图1：这里明显翻车了。",
        "```md",
        "![死图示例](./not-checked-in-code.png)",
        "```",
    ]
    .join("\n");

    let res = lint_cubk_text(&md, "critique", Some(dir.path())).expect("模式合法");
    assert!(!res.pass);
    assert_eq!(res.stats.image_count, 4);
    assert_eq!(
        matches_of(&res.errors, "ban-broken-local-image"),
        ["./tiny.png", "./missing.png"]
    );
    assert_eq!(
        matches_of(&res.errors, "ban-ai-fig-caption"),
        ["如图所示", "图1："]
    );
    assert_eq!(matches_of(&res.warnings, "warn-seo-image-alt").len(), 2);

    let long_no_img =
        "很显然这个溜溜梅玩意打开令人蒙古，只能说小克狗屁通大肥鱼力大砖飞说是。".repeat(40);
    assert!(issue_ids(&lint(&long_no_img, "critique").warnings).contains("warn-no-meme-image"));
    assert!(!issue_ids(&lint(&long_no_img, "tech").warnings).contains("warn-no-meme-image"));

    let with_image = format!("{long_no_img}\n![1](./ok.png)");
    let res = lint_cubk_text(&with_image, "critique", Some(dir.path())).expect("模式合法");
    assert!(!issue_ids(&res.warnings).contains("warn-no-meme-image"));
}

#[test]
fn cli_strict_warnings_exit_code() {
    let dir = tempfile::tempdir().expect("临时目录");
    let file = dir.path().join("warn-only.md");
    std::fs::write(&file, "### 标题！\n老子觉得这东西还行。").unwrap();
    let cli = env!("CARGO_BIN_EXE_lint-cubk");

    let normal = Command::new(cli)
        .args(["--mode", "critique"])
        .arg(&file)
        .output()
        .expect("运行 lint CLI");
    assert_eq!(normal.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&normal.stdout);
    assert!(stdout.contains("[WARN]"), "{stdout}");

    let strict = Command::new(cli)
        .args(["--mode", "critique", "--strict-warnings"])
        .arg(&file)
        .output()
        .expect("运行 lint CLI");
    assert_eq!(strict.status.code(), Some(1));
}

#[test]
fn corpus_regression_35_of_36_clean_and_quoted_exception_passes() {
    let corpus = root().join("corpus");
    let mut files: Vec<String> = std::fs::read_dir(&corpus)
        .expect("读取 corpus")
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "md"))
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| name != "INDEX.md" && name != "_github_voice.md")
        .collect();
    files.sort();
    assert_eq!(files.len(), 36);

    let tech = tech_files();
    let mut failures: Vec<(String, Vec<String>)> = Vec::new();
    for file in &files {
        let mode = if file.starts_with("short-") {
            "banter"
        } else if tech.contains(file.as_str()) {
            "tech"
        } else {
            "critique"
        };
        let text = std::fs::read_to_string(corpus.join(file)).unwrap();
        let res = lint(&text, mode);
        if !res.pass {
            failures.push((
                file.clone(),
                res.errors
                    .iter()
                    .map(|issue| format!("L{}:{}:{}", issue.line, issue.rule_id, issue.matched))
                    .collect(),
            ));
        }
    }
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].0, "stop-rewriting-minecraft-stuff-with-llm.md");
    assert_eq!(
        failures[0].1,
        [
            "L36:ban-punct:——",
            "L36:ban-emoji:🔧",
            "L39:ban-emoji:✅",
            "L49:ban-emoji:🚀",
        ]
    );

    let stop_path = corpus.join("stop-rewriting-minecraft-stuff-with-llm.md");
    let original = std::fs::read_to_string(stop_path).unwrap();
    let quoted = original
        .split('\n')
        .map(|line| line.trim_end_matches('\r'))
        .enumerate()
        .map(|(idx, line)| {
            if [35usize, 38, 48].contains(&idx) {
                format!("> {line}")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(lint(&quoted, "critique").pass);
}

#[test]
fn skill_md_stays_small_with_valid_frontmatter() {
    let text = std::fs::read_to_string(root().join("SKILL.md")).unwrap();
    assert!(
        text.starts_with("---\nname: cubk-writing")
            || text.starts_with("---\r\nname: cubk-writing")
    );
    assert!(text.len() <= 5000, "SKILL.md too large: {}B", text.len());
}

#[test]
fn corpus_contains_index_all_articles_and_github_voice() {
    let corpus = root().join("corpus");
    assert!(corpus.join("INDEX.md").exists());
    assert!(corpus.join("_github_voice.md").exists());
    let count = std::fs::read_dir(&corpus)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "md"))
        .count();
    assert!(count >= 38, "Expected >= 38 corpus files, got {count}");
}

#[test]
fn main_documents_pass_doc_mode_with_zero_errors() {
    for rel in [
        "SKILL.md",
        "README.md",
        "references/modes.md",
        "references/memes-and-links.md",
        "corpus/INDEX.md",
    ] {
        let text = std::fs::read_to_string(root().join(rel)).unwrap();
        let res = lint(&text, "doc");
        assert!(res.pass, "{rel} failed: {:?}", res.errors);
    }
}

#[test]
fn gitignore_does_not_contain_ds_store() {
    let text = std::fs::read_to_string(root().join(".gitignore")).unwrap();
    assert!(!text.contains(".DS_Store"));
}

#[test]
fn meme_cli_verifies_real_and_fake_png() {
    let dir = tempfile::tempdir().expect("临时目录");
    let real_png = dir.path().join("real.png");
    let fake_png = dir.path().join("fake.png");
    let mut png = vec![0u8; 2200];
    png[..8].copy_from_slice(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
    std::fs::write(&real_png, png).unwrap();
    std::fs::write(&fake_png, vec![0x41u8; 2200]).unwrap();

    let cli = env!("CARGO_BIN_EXE_meme-image");
    let ok_run = Command::new(cli)
        .args(["verify", real_png.to_str().unwrap(), "--json"])
        .output()
        .expect("运行 meme CLI");
    assert_eq!(ok_run.status.code(), Some(0));
    let ok_json: serde_json::Value = serde_json::from_slice(&ok_run.stdout).expect("解析 JSON");
    assert_eq!(ok_json[0]["ok"], true);
    assert_eq!(ok_json[0]["format"], "png");

    let bad_run = Command::new(cli)
        .args(["verify", fake_png.to_str().unwrap(), "--json"])
        .output()
        .expect("运行 meme CLI");
    assert_eq!(bad_run.status.code(), Some(1));
    let bad_json: serde_json::Value = serde_json::from_slice(&bad_run.stdout).expect("解析 JSON");
    assert_eq!(bad_json[0]["ok"], false);
    assert_eq!(bad_json[0]["reason"], "invalid_magic");
}

#[allow(dead_code)]
fn unused_path_helper(path: &Path) -> String {
    path.to_string_lossy().to_string()
}
