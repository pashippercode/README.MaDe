# cubk 真原文语料目录（按体裁路由 + 纯度防污染总表）

写前**先定 `--mode`，再从下表挑 1~2 篇同体裁纯血样本精读**；禁止无脑全仓 `rg` 把不同体裁或 Tier-2 合著文本混进同一篇稿子。

## 零、检索与纯度防污染红线

1. **严禁跨体裁串味**：硬核逆向（`tech`）与 README（`readme`）默认 0 歪楼梗链、近 0 叹号；短动态（`banter`）全员 0 叹号 0 问号（`short-7..15` 中仅 `short-14` 打破 0 外链基线，含 1 直链 + 1 视频 1 截图）；锐评（`critique`）也不是每篇都高密甩链，照样有 0~4 链冷面算账长文。
2. **合著与副本隔离**：
   - `yes-steve-model-technical-report.md` 对应 `OpenYSM` 团队合著报告（`_github_voice.md` `O04` 副本），首尾含明显学院/团队润色腔（如`方法论`、`本工作`、`我们团队`、`——`、`并非…而是…`），**仅可参考中段二进制协议与算法拆解，严禁模仿首尾句式**。
   - `obliterating-zelix-klass-master.md` 为 4 人合著逆向复盘，冷面工程风，0 叹 0 梗链，不代表个人锐评口吻。
   - `openysm-technical-report.md` 含`我们`×46 与 1 处`并非…而是…`技术事实勘误，属团队协作技术报告声部，勿当作个人暴躁锐评样本。
3. **Tier-2 马甲禁采区**：使用 `rg` 搜 `_github_voice.md` 时，**严禁将 `L1489–1773` 当作 `cubk` 个人语感采样**（详见文末行号区间表）。
4. **高频反转立场核验**：写前别被二手梗表带偏：`short-13.md` 原话反对滥用`嘉豪`（提议废除），`short-10.md` 明说自己不是 LLM Hater（配合 `short-8.md` 长期订阅 Claude），`_github_voice.md` `D18`（`L753`）亲口定调`不被超链接裹挟是更高级的自由`。
5. **人称与标点基线**：全库 38 篇真原文里`老子`与自称`本人`均为 0 次（锐评用戏谑`笔者`+`我`双轨）；标题含感叹号篇数为 0/38；粗口集中在 `critique`/`banter`，`tech`/`readme` 极低或为 0。

## 一、按体裁快速路由（先看这里）

| 体裁（`--mode`） | 首选纯血样本 | 关键定量与气口锚点 |
| :--- | :--- | :--- |
| **高密现造歪楼链锐评**（`critique`） | `evaluate-forbric.md`、`evaluate-kamucl.md`、`stop-rewriting-minecraft-stuff-with-llm.md`、`design-philosophy-through-openclaw.md`、`mad-cow-disease-in-llm.md` | 歪楼链按需现造（中位约 11.9/千字），粗口冷打（约 5.0/千字），全角`！`极克制（约 0.6/千字），多用`笔者`+`我`双轨与`很显然`/`实际上` |
| **低链/零链冷面算账长锐评**（`critique`） | `evaluate-enenowo.md`、`evaluate-for-a-patriotism-visual-textbox.md`、`ysm-protocol-security.md`、`respond-rust-related-comment.md` | 0~4 链，靠查实证（如 GDP/票价/代码细节）单点死磕算账，绝不靠甩梗链凑字数 |
| **严格 0 梗链硬核逆向/技术教程**（`tech`） | `arkose-captcha-research.md`、`openysm-technical-report.md`、`lifting-ysm-mxc-format.md`、`reversing-novoline.md`、`reversing-moon-client-4-0.md`、`wplace-protocol.md`、`implementing-event-system.md`、`dumping-leetcode.md` | 歪楼梗链严格 0 条（全为正经直链），叹号近 0，粗口极低（约 0.4/千字），允许摘要、对照表与流程图 |
| **0 叹号极简短动态**（`banter`） | `short-7.md` ~ `short-15.md`（及 `_github_voice.md` `L506–1231`） | 全员 0 `！` 0 `？`（仅 `short-14` 含 1 直链与 2 处媒体，其余 8 篇 0 外链），直球`我`视角，多逗号急促连句（逗句比 3.83） |
| **极简 README / 发布说明**（`readme`） | `_github_voice.md` `L67–505`、`b-games-release.md`、`supermarket-together-cheat.md` | 0 粗口、惜字如金、直给构建/安装/用法/AI 账单，Release 极简留白 |

## 二、全量语料检索总表（38 篇博客 + GitHub 合集）

> 列说明：`字数`/`外链`/`尾注`沿用入库基线口径；`推荐 mode` 为唯一主路由（`_github_voice.md` 按行区间分多档）。

| 文件 | 推荐 mode | 题材/标签 | 字数 | 外链 | 尾注 | 气口与采样提示 | 标题 |
| :--- | :--- | :--- | ---: | ---: | ---: | :--- | :--- |
| `arkose-captcha-research.md` | `tech` | 编程, 验证码, 逆向, 报告 | 1557 | 1 | 0 | 严格 0 梗链硬核逆向；0 `！` 0 `？`；`笔者`6/`我们`3 | Funcaptcha (ArkoseLab Captcha) 协议逆向笔记 |
| `attention-to-health-of-llm.md` | `critique` | LLM, 杂谈 | 2598 | 1 | 0 | 低链冷骂 LLM 杂谈；仅 1 链、2 `！`、高粗口 | 关爱LLM健康 |
| `b-games-release.md` | `readme` | 游戏, 发布 | 350 | 0 | 0 | 0 链极简发布说明；0 粗口，含 2 `！` | B游戏发布 |
| `beware-dharamshala-cult-invasion.md` | `critique` | Tulpa, 杂谈 | 1807 | 72 | 0 | 超高密歪楼链杂谈锐评（72 链）；`笔者`17；L1 含亲笔`保姆级` | 神秘的互联网体内造人宗教 |
| `design-philosophy-through-openclaw.md` | `critique` | 编程, 杂谈, LLM | 2918 | 39 | 6 | 高密现造歪楼链锐评（39 链 + 6 尾注）；1 `！`；设计哲学剖析 | 从OpenClaw聊设计哲学 |
| `dumping-leetcode.md` | `tech` | 编程, 笔记 | 436 | 1 | 0 | 严格 0 梗链短逆向笔记；0 `！` 0 `？` | 逆向Leetcode Runtime |
| `evaluate-axolotl-launcher.md` | `critique` | 评论, Minecraft | 2322 | 28 | 0 | 高密歪楼链锐评（28 链）；`笔者`37；6 `！`（罕见偏高） | 评Axolotl Launcher，你的最后一款Cherry Studio，Code Agent |
| `evaluate-enenowo.md` | `critique` | 评论, Minecraft | 4791 | 4 | 4 | 低链冷面算账长锐评（4 链）；查 GDP/票价死磕实证；含亲笔`赛博卖淫`与 1 处事实澄清`不是…而是…` | 评嗯嗯owo，给父母拉出来当挡箭牌卖淫的弱智 |
| `evaluate-for-a-patriotism-visual-textbox.md` | `critique` | 游戏, 评论 | 3266 | 2 | 0 | 低链冷面算账长锐评（2 链）；1 `！`高粗口冷骂；引用块含游戏台词`……` | 评《润之》，一个消费爱国情怀的垃圾视觉课本 |
| `evaluate-forbric.md` | `critique` | 编程, Minecraft, 评论 | 2168 | 44 | 0 | 高密现造歪楼链锐评代表作（44 链）；正文仅 1 `！`（`。？`/`。！`）；`笔者`11 | 评价 Forbric Mod Loader，最爱炒作，最爱许愿的模组加载器 |
| `evaluate-kamucl.md` | `critique` | 评论, Minecraft | 1421 | 44 | 0 | 高密现造歪楼链锐评代表作（44 链/千字极高）；1 `！`；`笔者`9 | 评KAMUCL，2026年最搞笑的我的世界发射台 |
| `evaluate-nexa-cl.md` | `critique` | 评论, Minecraft | 3708 | 18 | 0 | 中高链高火力锐评（18 链）；1 `！` 16 `？`，粗口全库最高档 | 评 NexaCL，最搞笑的启动器商业帝国 |
| `how-baidu-netdisk-crashing-minecraft.md` | `tech` | 编程, 笔记 | 403 | 17 | 0 | 短排障笔记（非 0 梗链：含少量歪楼链如`Shell`→壳牌）；结尾集中 3 `！`；纯教程勿仿其梗链（线上版 2026-12-21 已避险删改，本地保留原版及 `short-15` 呼应） | 百度网盘为什么会导致我的世界崩溃 |
| `ideology-of-pcl.md` | `critique` | 评论, Minecraft | 1820 | 39 | 3 | 高密歪楼链锐评（39 链）；0 `！` 0 `？`极冷；含 1 处`不是…而是…`事实辨析 | PCL 2的意识形态 |
| `implementing-event-system.md` | `tech` | 编程 | 891 | 5 | 0 | 严格 0 梗链技术教程；0 `！` 0 `？` 0 粗口；5 条正经直链 | 实现Java事件系统 |
| `lifting-ysm-mxc-format.md` | `tech` | 逆向, 报告, YSM | 2074 | 5 | 0 | 严格 0 梗链硬核逆向；0 `！` 0 粗口，含表；L115 含 1 处技术勘误`并非…而是…` | 还原 Yes Steve Model 3.0 MXC 格式 |
| `mad-cow-disease-in-llm.md` | `critique` | 杂谈, LLM | 2622 | 92 | 3 | 高密现造歪楼链锐评代表作（92 链全库最高）；0 `！` 1 `？`极冷；L3 讽刺引用`这不是……而是……` | AI不会说人话是因为AI患上了疯牛病 |
| `obliterating-zelix-klass-master.md` | `tech` | 编程, 逆向, 报告 | 5918 | 9 | 0 | **4 人合著逆向**（冷面工程风）；严格 0 梗链、0 `！` 0 `？`；含摘要/对照表/流程图 | Zelix Klass Master 混淆器研究 |
| `openysm-technical-report.md` | `tech` | 报告, 逆向, YSM | 3502 | 8 | 0 | 严格 0 梗链硬核逆向（团队合著报告声部，`我们`×46）；0 `！`；L246 含 1 处技术勘误`并非…而是…` | Yes Steve Model Java层分析报告 |
| `respond-rust-related-comment.md` | `critique` | 编程, Rust | 3813 | 1 | 0 | 低链冷面算账长锐评（1 链）；1 `！` 12 `？`硬核技术对线；`笔者`0/`我们`0 | 回应关于 Rust 性能的评论 |
| `reversing-moon-client-4-0.md` | `tech` | 编程, 逆向, 报告, Minecraft | 1690 | 1 | 0 | 严格 0 梗链硬核逆向；0 `！` 0 `？`；高逗句比冷面实操 | 逆向 Moon 4.0 |
| `reversing-novoline.md` | `tech` | 编程, 逆向, 报告, Minecraft | 3815 | 1 | 2 | 严格 0 梗链硬核逆向；仅 1 `！`（`好吧！`），含表；L297 含亲笔`值得注意的是` | 逆向 Novoline |
| `riemann-hypothesis-has-been-proven.md` | `critique` | LLM, 杂谈, 评论 | 1575 | 18 | 0 | 高密歪楼链冷讽杂谈（18 链）；0 `！` 3 `？` | 黎曼猜想被证明了和我月薪三千有什么关系？ |
| `short-10.md` | `banter` | 短动态 | 57 | 0 | 0 | 0 `！` 0 `？` 0 外链短动态；**不反 LLM 立场原帖**（自明不是 LLM Hater） | 不知为何很多人认为我是LLM Hater |
| `short-11.md` | `banter` | 短动态 | 198 | 0 | 0 | 0 `！` 0 `？` 0 外链短动态；直球吐槽 | 有人在X上评论了我的文章 |
| `short-12.md` | `banter` | 短动态 | 98 | 0 | 0 | 0 `！` 0 `？` 0 外链短动态；长逗号连句、随手双空格自嘲`无损音频`梗 | 不知为何很多人对我管Opus叫“无损音频… |
| `short-13.md` | `banter` | 短动态 | 205 | 0 | 0 | 0 `！` 0 `？` 0 外链短动态；**反对滥用`嘉豪`原帖**（原话提议废除`嘉豪`） | 你太嘉豪了 |
| `short-14.md` | `banter` | 短动态 | 11 | 1 | 0 | 0 `！` 0 `？` 1 直链 + 1 视频 1 图短动态；**首篇带外链与媒体的 short**，延续 BGames 梗，预告 `il2cpp-parser` | il2cpp被操了 |
| `short-15.md` | `banter` | 短动态 | 42 | 0 | 0 | 0 `！` 0 `？` 0 外链短动态；联动百度网盘崩 MC 旧文，新造 `李彦宏和达里奥的爱情故事.txt` 冷面玩笑 | 我希望百度网盘在修复崩溃我的世界的BUG… |
| `short-7.md` | `banter` | 短动态 | 796 | 0 | 0 | 0 `！` 0 `？` 0 外链长短动态；极高逗句比随手回应 | 有个人告诉我有人在自己的文章里评论了我对… |
| `short-8.md` | `banter` | 短动态 | 21 | 0 | 0 | 0 `！` 0 `？` 0 外链英文短动态；实证长期订阅 Claude Max/Ultra | My Claude account wi… |
| `short-9.md` | `banter` | 短动态 | 41 | 0 | 0 | 0 `！` 0 `？` 0 外链极短技术随感 | 如果一个GameMaker游戏使用了YY… |
| `stop-rewriting-minecraft-stuff-with-llm.md` | `critique` | LLM, 杂谈, Minecraft | 2867 | 43 | 0 | 高密现造歪楼链锐评代表作（43 链）；1 `！` 13 `？`高粗口；L17 含亲笔`总而言之` | 别他妈使用 Rust 重写 Minecraft 的东西了 |
| `supermarket-together-cheat.md` | `readme` | 编程, 发布 | 84 | 1 | 0 | 极简工具发布说明；1 直链、0 `！` 0 粗口（线上页已 404，本地保留） | Supermarket Together修改器 |
| `why-minecraft-eula-is-bullshit.md` | `critique` | 杂谈, Minecraft | 4523 | 48 | 0 | 高密歪楼链长锐评（48 链）；`笔者`53 全库最高；1 `！`冷面输出 | Minecraft Eula在中国是废纸 |
| `wplace-protocol.md` | `tech` | 协议, 笔记 | 4646 | 73 | 0 | 严格 0 梗链协议逆向；0 `！`，含表（73 链中约 63 个为色卡小图，文本链 10 条全直链） | Wplace协议分析 |
| `yes-steve-model-technical-report.md` | `tech` | 报告, 逆向, YSM | 8590 | 12 | 0 | **合著与润色隔离警示**：对应 `OpenYSM` 团队合著报告（`O04` 副本），首尾含学院/团队润色腔（`方法论`/`我们团队`/`——`/`并非…而是…`），**仅参考中段二进制协议拆解，严禁模仿首尾句式** | Yes Steve Model 技术报告 |
| `ysm-protocol-security.md` | `critique` | 杂谈, YSM | 1540 | 0 | 0 | 零链冷面安全算账杂谈（0 链 0 `！` 0 `？` 0 粗口）；偏技术冷静判断，勿强塞梗链 | 浅谈 YSM 多人联机下的模型安全 |
| `_github_voice.md` | `readme` / `banter` / `critique` | GitHub 亲笔合集 + Tier-2 对照 | 1773 行 | - | - | **严禁整文件乱读或直接混搜**；必须按下节行号区间分纯度与体裁采样，`L1489–1773` 为禁采隔离区 | GitHub 亲笔 README、Release、讨论区（72 帖/90 命中）、`Puzzle#9` 与 `Forbric#59`（末段含 Tier-2 对照） |

## 三、`_github_voice.md` 分段行号采样指南（防 Tier-2 污染）

| 行号区间 | 分级与内容 | 对应 `--mode` | 采样与禁令 |
| :--- | :--- | :--- | :--- |
| `L67–469` | **Tier-1** 个人主页 Bio 与 17 篇实锤组织/个人 README（`R01`–`R17`）及 `b-music-ios` 新增节（`R04-delta`） | `readme` | 0 粗口、直给安装/构建/AI 账单与冷幽默自嘲（如 `R08` 自称“很愚蠢，只有一个 Class”、`R17` `Unity Ready` 与“代码相当狗屎不要看了”） |
| `L470–505` | **Tier-1** Release Notes 极简留白（`REL-1`/`REL-3`：`b-launcher` 7 版、`laomushi-tts`、`il2cpp-parser` `1`）与亲笔中文 Commit 采样（`REL-2`/`REL-4`） | `readme` | 体会极端信息熵主义，杜绝“本次更新带来了”式废话 Changelog；`b-launcher` `0.8.0` bot 日志已排除 |
| `L506–1231` | **Tier-1** 博客评论区 `D01`–`D18` + `D-NEW`(9) + `D-BF`(38) + 系统测试(4)（`L506–1019`）与跨仓回复 `M01`–`M20` + `Puzzle#9`(6) + `rattle#132`/`b-music#27`（`L1020–1231`） | `banter` / `critique` | 短答直球范本（`useless`、`lgtc`、`td`、`Love your work`、`不被超链接裹挟是更高级的自由`）与硬核对线/反杀（`无损音频5.5`、`一普朗克时间跑路了`、`我建议删除本项目。`、`盗版是工作，骂盗版是生活`） |
| `L1232–1488` | **Tier-1** `Forbric#59` 首发测评与 26 条实战对线（`F00`–`F26`） | `critique` | 长对线 + 24h POC 反杀 + `F12` 误伤道歉范本；**禁抄开头 `Winacunix` 原句模板** |
| **`L1489–1773`** | **Tier-2 隔离红线**：共用马甲 `NoSteveModel`（`OpenYSM`）对照仓（`L1489–1749`）与下游整理者注记（`L1750–1773`） | **禁止** | 含`综上所述`、`我们团队`、`敬请期待`、`方法论`等非个人日常腔，**严禁当作 `cubk` 个人语感采样** |
