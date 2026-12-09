# 测试、证据和目标平台验收

## R6RS 附录 A 模型对照

在指定构建机准备官方模型归档和已核验的 Chez 运行时，为每次执行选择新的输出目录。

```sh
bash tools/env-run.sh python3 tools/run_r6rs_model.py --archive "$MODEL_ARCHIVE" --chez-runtime "$CHEZ_RUNTIME" --output "$MODEL_RESULTS"
```

当前快照默认按源行核对附录 A 的全部 13 组。338 个源程序中，315 个有指定终态，Rust 和 JVM 在这些程序上的输出逐项一致。22 个程序的结果未指定，第 1077 行发散。三类源行均记录在 `all/coverage.json` 中。Chez 在第 305、308、434 行偏离允许终态，独立记录在报告中。可用 `--suite multiple-values` 单独运行多值专题。[逐行模型记录](progress/evidence/jvm-model-all-4944df6-r01-models/report.json)

核对仓外 Java 嵌入示例时，传入构建机项目内的 Maven、离线仓库种子和新的输出目录。工具在独立副本中安装当前快照，检查核心 JAR 资源，并将三个示例的输出逐字节与该快照的参考 CLI 对照。[仓外示例复验](progress/evidence/jvm-model-all-4944df6-r01-sdk-replay/report.json)

```sh
bash tools/env-run.sh python3 tools/verify_jvm_offline_embedding.py --maven "$MAVEN_BIN" --repository "$MAVEN_SEED" --output "$SDK_RESULTS"
```

## 当前 JVM 对照入口

基础对象、数值工作区、数值词法、浮点打印预算和源码位置五个专项直接执行当前 JUnit 验证过的 CLI JAR。宿主 I/O、UTF-8 捕获、调试状态、检查器、Unicode 语料和 Unicode 词法六个专项使用同一 JAR 及其经过摘要校验的依赖来编译探针。原始报告的 `jvm_reference` 记录实际提交、源码归档、JUnit 报告以及运行制品。历史测试中以 UTF-16 宽度推导字符串拼接上限的预期已按当前 JVM 的 1,048,576 个 Unicode 标量上限修订。

唯一上游为 `../languages/parrot-scheme-jvm`。本机只读采集，快照更新步骤见[独立远端环境](REMOTE_BUILD.md)。远端的原版 JUnit、确定性参考、逐断言迁移和双 VM 差分默认读取[JVM 来源配置](../compat/current-jvm-source.json)。同一快照已有合格的 JUnit 报告时，专项复验可直接复用该报告绑定的 JAR 和依赖。

哈希表构造、文件策略、库限制、核心算术、复数网格、语法模式、字节向量限制、语法模板、记录身份、数值谓词、遍历、临时标识符、条件和端口限额这 14 个专项均从当前 JUnit 的 JAR 与依赖编译独立探针。断言、超越函数和确定性指数回放也默认使用该制品。显式提供旧补丁时可以复现历史实验。每份当前报告的 `jvm_reference` 记录上游提交及源码、JUnit 报告和制品的摘要。

从 Rust 项目根目录运行当前快照的完整双 VM 对照，报告名使用新的批次名。

```sh
bash tools/remote.sh run python3 tools/compat.py --java-home .env/jdk --deterministic-reference --full --report docs/evidence/current-language-repeat-01.json
```

在 Linux 后台运行 JUnit 时，可用 `env --default-signal=INT` 启动验收命令。REPL 中断测试会向子 JVM 发送 SIGINT，继承忽略设置时会一直运行到分配预算耗尽。[相同 CLI 的三次信号复验](progress/evidence/jvm-release-024-773bb52-r02-source/report.json)

当前 REPL 中断、CLI 参数与格式化、动态 `eval` 和打印专项分别使用 `run_repl_interrupt_review.py`、`run_cli_boundary_review.py`、`run_eval_datum_review.py` 和 `run_printer_review.py`。例如在 Rust 项目根目录运行以下命令，使用未占用的报告名：

```sh
bash tools/remote.sh run python3 tools/run_eval_datum_review.py --report docs/evidence/eval-datum-repeat-01.json
```

历史章节中的旧提交、源码归档和补丁链用于复核对应批次。后续新增的审查和测试均从当前配置取得参考。

外部 R6RS 套件有 29 个入口。默认运行冻结的原样测试。自 JVM 提交 `163d91c` 起，可以在测试副本中应用上游的可移植 I/O 补丁，核对读取异常的条件类型、回调写入的字符数及端口位置恢复。两次运行使用不同报告名。

```sh
bash tools/remote.sh run python3 tools/run_external_language_suite.py --report docs/evidence/external-upstream-repeat-01.json
bash tools/remote.sh run python3 tools/run_external_language_suite.py --portable-io --report docs/evidence/external-portable-io-repeat-01.json
```

报告中的 `completed` 表示全部入口运行完毕且输入摘要稳定，`success` 表示每个入口都通过。两个缺少上游依赖的入口也会执行，退出码及诊断保存在各自的 `results` 中。直接聚合、经 eval 聚合和独立入口分别计数。

## 数值过程的内存不足恢复测试

在开发机配置好远端连接后运行以下命令。每次使用新的批次名。要比较某个隔离候选，在命令末尾加上 `--candidate 候选目录名`。

```sh
bash tools/remote.sh run python3 tools/run_numeric_call_allocation.py --batch numeric-call-repeat-01
```

探针在 `std` 和 `no_std` 下分别运行 29 组输入，覆盖 11 个过程：`odd?`、`even?`、`numerator`、`denominator`、`zero?`、`positive?`、`negative?`、`floor`、`ceiling`、`truncate`、`round`。输入包括最小正非正规数、最大有限浮点数、正负半整数，以及需要多次让出的宽分数。

每组先累计整个操作跨所有 CALL 分片的实际分配次数，再在独立进程中逐次注入单次和持续拒绝。分片间读取调试状态的开销在计数窗口之外。收到资源错误后，测试执行 GC、验证先前绑定，并在同一 VM 重试且核对结果。报告保存在 `docs/evidence/<批次名>.json`，记录源码及探针摘要、每个进程的退出码、分片数和拒绝次数。进程总数随实际分配次数变化。

## 候选源码与构建目录

在开发机运行 `bash tools/remote.sh run --candidate <候选名> cargo test --offline --locked -p parrot-scheme-rust --lib`。该入口在指定远端进入 `.env/<候选名>`，将 Cargo 产物写入这份候选自己的 `target`。基线、修正版以及合入后的正式工作区分别保留构建目录。基线和修正版需要形成复现证据时，各从空构建目录开始，记录二进制和源码摘要。交叉验证另外检查目标架构和实际运行的测试二进制。

文本哈希批次曾从通用入口执行 `cd .env/<候选名>`。此操作继承正式工作区的 `CARGO_TARGET_DIR`。切换源码后，公开 VM 测试链接到旧实现，调用栈出现候选已经删除的 `unicode::fold`。改用候选专用入口后，旧版在拒绝 4096 字节字符缓冲区时终止，修正版通过同一输入与分配条件。正式源码随后在新的本批目标目录中完整回归。[失败栈与二进制摘要](evidence/text-hash-slices-20261203-r01-setup.json) · [独立复验](evidence/text-hash-slices-20261203-r01-verified.json)

2026-11-26当前：控制fixed-r04在每候选独立target中通过std2524/no_std2076、
双配置七回归及Clippy，父同源24工程退出后合并vm/resources两文件。新主源
4236迁移、1071差分、29段专项、语法8/宏10/库9/记录8/宿主15组及语义重放已通过，
24工程继续；当前8192样本乘6属性压力测试进行中。专项r01误选std专有套件的
no_std筛选导致零测试，门禁正确失败，按实际可用套件r02复验；不改原件或语言预期。
候选r03共用target的混用失败保留，新候选已按名称隔离构建目录。最终平台由完整
九链成功后接续，仿真和发布不代替两项暂无设备板测。

2026-11-26最新：父宏节点修复主源4236迁移、1071差分、24工程已全部成功。
后续预算及局部语法r04候选std2517/no_std2069完整预检、17输出边界、12局部语法
双VM及八项永久回归双配置通过后，核对来源仅合并两文件。当前新主源完整迁移、
1071差分、24工程、资源/取消/局部语法专项和宏10/库9/记录8组重跑中；不继承
父主源或隔离候选的完整验收。标准39发现新增局部语法限制一项待正式复验关闭。
以下段落均为历史记录，当前以进度页和固定批次原件为准。

2026-11-26最新：显式宿主域主源完整4236迁移、1069差分和24工程成功后，合并
宏输出单次节点计数及128深度修复。独立17项双VM边界、std2509/no_std2061全套
成功，新增两条共享深度语料，当前1071差分及宏10/库9/记录8组成功，完整迁移及
24工程继续。另发现idle展开VM输出复制未计比例额度，预算候选双配置24场景和
Clippy通过，仍在隔离全套，不把候选通过继承为主源验收。标准当前38发现中该宏
节点缺陷待同源正式复验关闭，预算缺口归T02-02继续。原Reader父平台ARM5447、
MCU1087及安装32成功按原来源保留；下文旧“继续/未合并”均为历史进展。

2026-11-26当前：精确幂主线候选6f2c5ea9的4236迁移、1069差分、23工程及标准
追踪已全部通过。后续统一NativeWork的80次专项、隔离std2491/no_std2049全套通过后
合并七文件；新主线4236迁移、1069差分、库配置76次、框架8项及八组语义重放已成功，
23工程继续。标准403义务/748声明/37发现按新来源核验成功，不能继承旧平台结论。

Reader收口专项七组成功：全部三入口词法、EOF、10502数值文法输入、ICU15.1的
1112064标量乘三分类、11位置及std/no_std公开source各22项。另以接近usize上限
的内部状态复现双配置各三次panic，保留失败。checked加法及消费前检查修复在独立
候选四配置72次Reader回归、Clippy和std2494/no_std2052完整预检成功，尚未合并。
测试不是实际已读取数GiB；默认有限源码下的正确性与极端宿主计数上界分别记录。
该已知缺陷收口前，Reader任务维持进行中。最终平台与发布统一验证合入修复后的源。

以下按各批次当时来源阅读；“最终”只表示该批次测试退出，不表示整个项目完成。

2026-11-26最终：java-migration-budget-r01为4236登记点通过，differential-budget-r01
为1069/1069，engineering-budget-r01为23/23且输入不变，覆盖Rust1.85/1.93的std/no_std
全量回归及三交叉目标。新专项为双配置各15项、跨阶段300项、配置76次、ARM新增30次、
真实Parrot8项、24654普通初等函数输入及既有数学矩阵，分别登记，不跨批次求和。
标准追踪绑定当前迁移与重放证据。原八组失败及夹具导入错误保留，全部测试已结束；
ARM30只是本次数值专项，不继承旧完整ARM/MCU结果。

2026-11-26数值预算候选：比较、符号/abs/min/max、取整、整除和gcd/lcm补齐预留。
原10项8失败的报告保留，修复10/10，扩展15/15；std/no_std各十五项包括混合次正规数
精确转换、复数虚部计费、GCD循环取消、类型错误及短路未访问比较不收费。四配置库
专项76次通过，ARM64目标新增单元双配置共30次通过，均核对source_unchanged。

公开API探针NumericBudgetIntegration.rs覆盖25过程乘普通求值/宏/eval乘work/allocation
乘std/no_std共300项；预先构造4096位操作数，然后通过NativeContext耗用剩余额度，
必须触达探针、Resource越过guard、用量不超限、同VM新求值返回42。首轮漏写标准
R5RS兼容库导入，120项后在quotient名称解析前失败，旧夹具与驱动备份保留；补齐
(rnrs r5rs)及相应expand/eval环境后300/300通过，未修改语言源码或预期。
24654个sin/cos/exp逐位输入、338复数/8218普通exp/80特殊值三端重放及基础身份14项
均同源通过；当前1069差分通过，完整迁移与工程尚未结束。上述数字是各自限定批次，
不累加为标准覆盖数或总体完成度。

2026-11-25最终候选：迁移r02为4236登记点全通过，差分r02为1069/1069，工程r02为
23/23且输入不变，覆盖Rust1.85/1.93的std/no_std完整测试及三目标检查。独立组件与
公开API报告分别为numeric-iteration-budget双配置r02、library-iterations-r02的76次、
iteration-integration-r03的24项、iteration-budget-arm64-r02的18项、parrot-iterations-r01
的8项；数学实现模块与已重放的49230及338/8218/80报告摘要一致，标准r02绑定新迁移。
首轮工程22/23的fmt失败及夹具失败均保留。ARM18是新增数值专项，不声称当前完整ARM
或MCU已再跑；库配置候选的5308/1087仍以各自原始来源解释。

2026-11-25累计预算候选：新增numeric::tests九项直接回归，先保留乘方4/5失败及
连分数3/4失败，修复后9/9通过。用显式注入账本排除Reader与编译成本，检查内部迭代、
增长因子、取消优先、预算不越界、同VM恢复及正常值。std/no_std、完整迁移、共享差分
和工程门禁独立执行，未结束前不把专项等同于全量通过。库配置候选ARM最终5308/5308，
包含六类语言套件；原报告scope中的“五类”为工具说明旧文字，实际逐套件summaries及
工具源保留，原件不改写。新数值候选不沿用该ARM结论。

当前增量：std/no_std各九项直接测试、四配置76次、完整迁移4236登记点、差分1069项
均通过且来源不变。独立公开API探针再按expt/rationalize乘普通求值/宏展开/eval乘
work/allocation两域，在std/no_std共24项检查触达回调、Resource越过guard、额度边界
及同VM恢复。首轮夹具漏写rnrs eval，四项后提前退出，失败及旧探针备份保留；修正后
24/24通过。探针和驱动位于.runtime/IterationBudgetIntegration.rs及
.runtime/run_iteration_integration_20261125.py，摘要写入原报告，并随候选源码备份保存。
普通sin/cos/exp扩大到49230个IEEE输入全部逐位通过；既有338复数、8218普通exp和
80特殊值三端重放后，标准追踪绑定当前迁移及新报告，403义务、748声明、36发现核对通过。

2026-11-25库配置候选：专项std/no_std乘debug/release共76次全部通过，包含所有库逐值导出、
导入绕过、宏/eval、Engine交互及Executor。完整/基础乘std/no_std各三独立进程的内存与销毁
测量通过；MCU严格1MiB堆10项、格式加五feature配置Clippy6项、真实框架8项通过。
默认完整六阶段迁移、1069差分及23工程已全部通过且源输入不变。完整MCU1087项通过，
ARM标准2262项通过、no_std及共享继续，结果按最终报告登记；下文旧通过不能继承。

最新收尾：`engineering-port-buffer-20261124-r02`全部23/23且源码集合不变，候选SHA256 `fcae82b08e67b2b7eba81646d1e8c3337646764657907044a88407ec25245766`；ARM64全部5269/5269且来源不变，含std2242/no_std1956/共享1068/分配3。之后仅更新独立MCU栈哨兵、OOM终止及工具；当前示例完整1086项、默认堆18项及同源三阶段冷启动通过，栈观察159468字节。27组证据校验及格式/四配置Clippy5项通过，原两项失败保留。23工程与MCU增量按各自固定快照分别验收。以下保留各批次当时状态。

2026-11-24当前端口缓冲候选：六阶段4236迁移登记点、1068共享程序差分、21项工程、16组端口容量及17组读取边界通过。新增std/no_std真实4MiB端口扩容失败门禁后，最终23项工程正完成Rust1.85矩阵，输入保持不变。Cortex-M7约19MiB显式堆配置运行18基础加全部1068共享共1086项通过；各VM销毁增量0、峰值请求15637699字节，默认16MiB失败保留。ARM64 std2242项通过，完整报告尚待no_std及后续阶段。同步/异步各900秒完成2336225/526911轮，三制品双clean及32安装场景通过。所有数值按独立报告核验，以下段落是各历史候选，不能累计为语言完成度或全天候设备测试。MCU栈高水位、全域OOM、长操作暂停及库裁剪仍待验收。

当前Root槽表候选新增公开分配故障专项：预热后标量导入、pair_car/cdr、vector_ref和Root克隆释放必须零申请；持续拒绝全部申请仍成功。登记表七次实际扩容逐点拒绝返回Resource，累计账本不变，原根、GC和同VM恢复可用。主机/ARM64乘std/no_std四配置各9项已通过；另各32轮并发最后释放、GC与载荷析构所有权通过。测试产物目录逐报告独立，避免不同feature并行构建替换同名rlib。完整候选门禁与专项分开记录。

当前完整迁移r30六阶段4236登记点执行通过，1489自动、2747人工映射、未迁移0；共享差分r30为1068/1068且源码不变。标准r35核验403义务、748声明、879测试关联及36发现零开放。完整工程由15项扩展为20项：新增工程输入集合正反例和Root分配/并发的std、no_std四门禁。`engineering-roots-20261124-r02`全部20项通过、源码集合不变，五个新增子报告分别固定，不重复相加为语言用例。原首轮非不变失败保留。

工程输入集合现在排除`docs/licenses`的生成输出，继续保留语言、工具、静态合同及参考源码；四项正反例验证真实输入变化仍改变候选摘要。首次工程启动后新增许可归档及修改校验工具，必须保留非不变报告后使用新候选重跑，不把旧候选结果升级。四包AGPL独立补丁与许可清单、篡改拒绝及真实框架验收见PARROT-LICENSE.md。

20门禁结束后仅修改证据登记器：登记前复用追踪器的任务集合校验，重复任务、未知任务、重复完整裁定和范围外裁定均在读原报告与创建证据目录前拒绝。真实子进程六项回归通过，实际current逐字节不变；此工具增量不改语言候选，也不冒充重新执行20门禁。错误重复引用曾触发追踪校验，修正前current备份保留在.runtime/progress-reconciliation/duplicate-reference-before-20261124.json。

15分钟驻留首轮及完整ARM遇到聊天中断，进程退出不等于完整收集成功。异步r02缺complete标记、原失败报告保留；同步r02和ARM r01无最终原件，另固定缺失观察，不伪造输出。远端.runtime/durable_validation_20261124.py将三组新批次输出写入.env/durable-validation/roots-20261124-r01的独立日志与退出记录，脱离SSH输出管道后复验。

前一GC候选ARM完整5260项已通过（std2237、no_std1952、共享1068、分配故障3），不能覆盖当前Root变更。以下旧数字与等待状态均属于相应历史批次。

页面r03完整32/32通过，修复的是overview网格最小宽度及main正文长串换行；原r01/r02失败保留。T06-03按当前完整页面证据恢复已验证。初次普通Python缺Playwright未开始用例，随后复用项目.env/progress-browser与独立浏览器缓存执行，未安装系统依赖。

正式ARM64仿真r01已完整5256/5256通过，std2235、no_std1950、共享1068及实际分配失败3项，源码不变。页面浏览器r01/r02两轮390px水平溢出失败均固定，T06-03退回进行中；真实失败不因API200或旧页面验收而隐藏。

当前工程复验r18的15/15门禁全部通过，源码集合不变；r17非不变失败独立保留。ARM64仿真std组2235项通过，整份报告待no_std和1068共享程序及分配探针收尾，不用中途数字裁定全矩阵。

2026-11-24工程与页面核对增量：engineering-20261124-r17-nonimmutable保留15命令退出0但源码集合不变性失败。新增项为许可清单归档的两份Apache Complex.java，现有语言/工具内容未变；仍按失败记录，另起完整工程复验。固定差分r28的1068/1068成功原件原先漏入页面批次索引，现补登原摘要，不重新计算执行次数。页面状态、任务证据及限制说明必须在每次推进后与原件核对。

2026-11-24正式确定性数学修订：用户选择独立补丁统一Rust/JVM，补丁`assert-deterministic-math-20261124.patch`为直接应用冻结树的整合版，不可叠加旧补丁。JVM1299项、迁移r28六阶段4236登记点及正式共享差分r28的1068程序分别全通过。Rust新增有限exp分量和实轴位模式两直接回归，含既有特殊值测试后std/no_std各3/3。正式三函数sin/cos/exp固定24654输入逐字节通过；另338复数、8218普通exp与80特殊值由JVM/Rust std/no_std重放并复核固定500位mpmath旧预期，不重新计算oracle，不放宽正式逐位合同。

标准r31核验403义务、748声明、879测试关联及36发现零开放；r30旧分类摘要预检失败保留，分类25组重跑通过后绑定新来源。同步/异步当前源码各300秒分别796089/180786轮，三制品双clean一致；十五项工程门禁及ARM64完整用户态仿真仍运行。旧位预期、失败原件及候选报告保持原样。以下“待批准”“三开放”等均为历史状态，不用于新候选裁定。

2026-11-24最新正式候选：完整迁移r27的1489自动、2747人工映射登记点对应测试全部通过，未迁移0、六阶段完整及源码不变。r26误登记静态清单，保持未通过且不作执行证据。assert补丁的独立增量manifest固定SHA256；AST核验新增2方法10登记点、原1297方法正文不变，并交叉核对完整迁移stdout中的两个实际Rust测试，六项核验通过。原4236分母保持不变，增量与原JUnit1299方法实际执行分开记录。

正式差分1064/1067仍有三处数学失败；私有合并数学候选独立得到JUnit1299/1299、共享程序1067/1067、std2395/2395及no_std1957/1957。exp专项338复数、8218普通输入、80特殊值及15审计分别通过，但未批准正式参考。工程新增no_std library Clippy后为15命令，正在当前正式候选执行。标准r29核验403义务、748声明、879测试关联及36发现三开放，不等于全部输入证明。

新增assert映射核验的重放命令只在指定远端运行，报告路径必须全新：

```sh
bash tools/remote.sh run python3 tools/run_jvm_patch_migration_review.py \
  --migration docs/progress/evidence/java-migration-20261124-r27/raw.json \
  --report docs/evidence/新的assert增量审计.json
```

2026-11-24新增公开exp测试：原51组41通过；加入负NaN及实轴溢出后80组旧62通过，修复后78通过。剩余两组exp(1±0i)有限实部1ULP差异单独追踪，普通exp的8218输入扩大样本另有6处失败，不能删除反例或放宽位比较。直接std/no_std各2项包含23种显式输入、同VM恢复及原复数极值；新三项特殊值共享程序和一项有限exp反例均保留。正式完整差分规模为1067，旧1063结果只属于上一候选。

私有候选`complex-exp-candidate-20261124-r02`的338/338只裁定有限大实部尺度分解及500位mpmath的4ULP健康检查，不修改正式差分阈值。新确定性候选同时覆盖普通和复数exp，输出分别记录两个矩阵，补丁、源码和制品摘要独立保留，未经参考政策裁定不晋升。

2026-11-24只读复核上游JVM工作区：HEAD仍为3d52ab363387b18415b5e49b2401c0f810ca2ea2，语言源码和JUnit仅原assert两文件修改；另新增未提交的`testkit/r6rs/assert-contract.json`，SHA256为`11443afacb2aa5ed4ed56b863cf26aa7f85c3fb1b9134154fb2af18a927b4e2c`。其中四段完整程序和逐字stdout已纳入`compat/language.json`的`upstream-assert-contract/`条目，保留#!r6rs、表达式组合与换行；现有java_core_control.rs亦覆盖九项分解场景。新增JSON不改写冻结348文件，不计为新增JUnit或4236登记点；后续完整差分须独立记录1063程序及新增四项真实结果，不能把旧1059程序证据当作已执行新语料。

2026-11-24后续候选：调试器提交前pause、清历史去重及取消失败恢复专项12/12、直接10/10通过；完整新候选迁移、差分与异步驻留复验正在运行。上一候选迁移r19为4236登记点六阶段通过，差分r19为1057/1059；异步驻留r01为300秒175780轮、703120次操作及恢复通过。确定性sin/cos独立政策候选16436/16436逐位通过，报告明确candidate-only及未批准为参考；正式差分仍使用上游工作区assert补丁，不将候选测试替代正式验收。

2026-11-24当前候选（下文旧会话均属历史）：JVM阅读记录68/68、冻结348摘要不变；嵌套for30/30和核心算术/初始化14/14通过。最新复数候选迁移r15六阶段4236登记点全部执行（1489自动、2747人工映射、0未迁移）；工程r10为14/14，完整差分r15为1057/1059，原两cos失败保留。复数极值2/14提升到13/14，剩共有exp溢出；独立C99网格568/568，八个oracle奇点单列，不放宽原逐位合同。Parrot r13为8/8、五类资源恢复5/5、端口16/16、语言50包和66项许可核验通过。追踪r23核验403/403义务、748/748声明和31发现，两开放；旧谓词来源失效r22失败与25/25复验保留。新全量读取专项确认文本及二进制两处超限差异，长行边界和属性1447仍运行，不把中间状态当最终通过。

2026-11-24最新续审：本轮eval/formatter候选双CLI专项18/18和60/60、直接回归及Parrot r07八场景通过；完整差分r08为1027/1029，源码不变，两处普通cos失败仍保留。完整迁移14535正在第4/6阶段，随后重跑工程矩阵。旧CLI候选工程r07已14/14、迁移r07六阶段4236登记点通过；标准r17核验403/403义务、748/748声明、36结构检查。JVM逐文件记录37/68、余31；新增eval发现待新迁移核验，不继承旧候选成功。后文旧会话及计数仅属历史。

2026-11-24最新：完整迁移r06六阶段通过4236登记点（1489自动、2747人工映射、未迁移0）；新增三项公开端口合同回归通过。追踪r16核验403/403义务、748/748声明，未复审0，36结构检查通过；每项记录含实现路径和实际执行的正反例，仍不代表全输入标准符合性。列表/UTF8运行时代码的工程r05为14/14、六属性r02每项8192样本通过，源码不变，旧会话1958/93542已结束。新增测试后的工程38603继续执行；差分r06仍1026/1028，不能关闭两处普通cos失败。Parrot r05为8/8，列表54/54、UTF编码35/35及原对象/零副作用/可变结果恢复专项保留；本轮文档明确std默认OsFileSystem及两个无字段条件构造器的规范排版差异。以下旧批次不当作最新候选完整验收。

## 最新候选与证据边界

字节向量候选：固有限制独立双VM专项由4/14修复为14/14，直接十类失败后存储及VM恢复通过，新Parrot r04为8/8。上游工作区assert独立补丁复制出的两个文件与只读来源摘要一致，1299/1299 JUnit通过；新增Rust九场景直接回归通过。原冻结1297及第一补丁1298证据仍保留，两个补丁不可叠加。新迁移54476和1028差分79830正在执行，工程尚未在本候选重跑；前一候选工程r03为14/14，不能继承。标准r09核验387声明，另39声明等待新迁移证据。

当前五遍历修复候选：迁移20261124-r03的4236/4236登记点六阶段完整通过，差分r04为1022/1024，两处普通cos差异仍失败；新增遍历共享反例全部通过。Parrot r03为8/8、记录构造13/13及哈希6/6专项通过。工程会话10045仍运行，不能继承旧工程r02。追踪r08绑定新迁移，403/403义务、375/748声明逐项复审核验，剩373声明；十三发现一开放，36结构检查通过并不代表完整标准符合性。下文为旧候选历史。

后续候选：默认环境的工程20261124-r02为14/14通过；再修复stdlib.ss的五遍历入口十九处诊断/载荷差异，专项19/19、直接同VM恢复、Parrot r03的8/8及记录构造13/13通过。新迁移与1024共享程序差分执行中，不继承旧工程。标准r06已核验344声明，五个新增声明等待新迁移证据；完整标准符合性及工业交付未完成。

2026-11-24默认语法环境修复候选：迁移r02的4236/4236登记点、Parrot r02的8/8、显式/默认环境专项26/26通过；差分r03为1019/1021，两处普通cos差异保留。assert九规范十观察、记录身份8/8及非继续载荷3/3按新候选复验。工程r02运行中，旧工程及属性样本结论不继承。追踪r05核验403/403义务、315/748声明及36项结构校验，剩433声明；复审计数不代表完整符合性。

2026-11-23精确整值谓词候选：完整迁移r69的4236/4236登记点、工程r48的14/14、Parrot r34的8/8、六属性r03各8192样本通过；共享差分r51为1009/1011，两处普通cos末位差异，尚未全面对齐。专用九函数73962/73962逐位比较通过不代表通用Math已经一致。以下旧批次保留历史，不能套用到新源码。

`remote.sh sync` 按checksum比较并让变化文件采用远端当前mtime，防止同步旧时间戳让Cargo复用陈旧产物。`verify.py` 还按源码及工具摘要生成 `.env/target-verification/<sha>/stable` 与 `msrv-1.85` 两个隔离目录；报告记录候选摘要和路径。缓存专项必须使用真实Cargo微型crate证明旧输出复现、修复与无变化同步稳定性，不能仅查看rsync参数。

```sh
bash tools/remote.sh run python3 tools/run_sync_cache_review.py --help
bash tools/remote.sh run python3 tools/run_numeric_predicate_review.py --help
bash tools/remote.sh run python3 tools/build_standard_traceability.py \
  --migration docs/progress/evidence/java-migration-20261124-r02/raw.json \
  --report docs/evidence/standard-traceability-新批次.json
```

标准追踪r33为341/403义务、189/748声明，剩62及559；16项证据门禁核对签名、来源摘要、已执行正反例及缺陷修复原件。新增运行时、单元和CLI用例从完整迁移的相应stdout读取，命名空间与登记点一致，非零退出阶段不能提供成功引用。r31真实引用失败及修复后r32/r33保留。批次scope-corrected只更正任务关联，不代表又执行一轮，也不重复计数。

## 一、远端质量门禁

当前电脑禁止运行编译、测试或安装工具链。以下入口从本机转发至指定远端，隔离策略见 [远端构建说明](REMOTE_BUILD.md)。

```sh
bash tools/remote.sh sync
bash tools/remote.sh run python3 tools/verify.py
bash tools/remote.sh pull-evidence
```

该工具依次执行格式检查、Clippy 全目标警告为错误、静态合同、独立进程嵌入合同、workspace 测试、关闭 std 的语言测试、三种目标交叉检查、宿主 Actor 合同示例和 release 构建。每一步记录完整命令、退出码、stdout/stderr，写入 `docs/evidence/rust-verification.json`。任一步失败或源码在验证期间发生变化，整体失败。

测试使用 `--no-fail-fast`，已知 Java 兼容测试失败不会阻止后续独立的语言、属性、CLI 和文档测试执行。终端只显示命令和状态，全部失败明细保存在报告中。

三个目标已安装于远端独立 Rustup 目录。需要重建远端环境时，仅经隔离入口安装：

```sh
bash tools/remote.sh run rustup target add thumbv7em-none-eabihf wasm32-unknown-unknown aarch64-unknown-linux-musl
```

`cargo check` 不会生成可启动的 MCU 固件，也不证明 Linux 设备上的链接和运行成功。报告里的 targets 只证明所列构建配置，不能扩大解释到所有 MCU 或全部 RK3576 系统。

CI 配置在 .github/workflows/ci.yml，声明 MSRV 1.85 和 stable；GitHub 托管矩阵尚未实际运行。当前远端工程工具包含14项门禁，含Rust1.85的workspace全目标检查、workspace及no_std测试；1.85产物使用候选专用msrv-1.85目录，不改变默认1.93工具链。最新通过批次和源码对应关系见 TASKS.md 及进度页，旧版1285/1107计数不作为新候选结论。交叉目标和严格Clippy对应实际执行的1.93配置，不能扩大到未运行配置。

ARM64 Linux/musl用户态真实指令执行另见[ARM仿真验证](ARM-EMULATION.md)。模拟器仅解包到远端私有`.env`，不注册系统binfmt；它与MCU、RK3576真实板测分别验收。

## 二、测试层次

`crates/scheme/src/heap.rs` 中的内部单元测试检查可达循环保活、不可达循环回收、槽位复用，以及配额拒绝对象替换时保留原值。

`crates/scheme/tests/language.rs` 验证精确数、词法作用域、可变单元、初始化、内部定义、尾递归、apply、多值、续延、不可变字面量、别名、循环、取消、宿主能力和错误。测试包含 10 万次尾递归，检查最大帧数及 GC 真正发生，不能只验证算术结果。

`crates/scheme/tests/properties.rs` 使用 proptest，每个属性默认 256 轮，检查整数算术参考结果、有理数消去、字符串表示往返和随机 Unicode 输入读取不 panic。属性轮数和随机性不等于已完成长期 fuzz；失败时应保留最小化样本，不能删除后重跑掩盖。

`crates/cli/tests/cli.rs` 启动真正 CLI 子进程，检查 stdin、显式输出加最终值、错误前输出保留和 Scheme exit 的进程状态。这些是进程集成测试，不是 MCU/Parrot 真正集成验收。

`embedded_actor` 示例执行有状态宿主能力注册和 run_slice 循环，证明语言侧调度合同。它没有引入 Parrot 依赖，也没有启动实际 Parrot Actor。

## 三、历史 Java 差分批次

2026-11-23新增共同标准修复：assert真分支必须返回原值，旧冻结JVM和Rust均有缺陷，另有Rust额外`&who`差异。用户选择共同修正；后续标准对齐使用`--java-patch patches/jvm/assert-r6rs-return.patch`，旧冻结摘要保持不变。详见[独立补丁说明](../patches/jvm/README.md)。下面未带补丁的命令保留为旧基线验证入口，不得将其与修正版混称；新增十个assert明确预期及and/rest两个直接场景后，assert候选差分r44为934/934，后续身份候选r49已扩至997/997。

浮点逐位审查使用`tools/run_transcendental_review.py --report docs/evidence/新批次.json`，保存固定种子、全部binary64输入、完整Scheme程序与双实现原始输出；NaN只核对类别，其余输出按八字节比较。旧libm的四处flcos差异及扩大通用Math的292处差异均保留。禁用JVM数学内建的r05诊断1076/1076不代表默认JVM验收，不可借启动选项掩盖合同差异。

模板边界审查使用`tools/run_template_boundary_review.py --report docs/evidence/新批次.json`。三路径十五场景r02为9/15，修复列表与向量转义混淆后r03为15/15；首轮漏quote夹具失败单独保留。直接Rust回归还核对静态拒绝无副作用、eval异常条件及同VM恢复，后续完整迁移、工程和差分须绑定同一源码候选。

随后条件与记录候选补齐错误载荷、即时值域、arity、字段索引及构造协议观察，最新差分r48为992/992、完整迁移r63为4236/4236登记点、工程r43为14/14、Parrot r31为8/8，双clean r09三制品及安装r14的32项通过。不把登记点当作独立测试数。完整ARM r05运行中，较早r04的2175+1896语言测试、953共享程序及3分配失败项单独标识。复审追踪r25为243/403义务、133/748声明，六项已登记缺陷有真实失败及修复证据。

匿名nongenerative跨eval八组独立预期r02为6/8，两处真实差异待下一候选修复。r01漏导入(rnrs eval)的夹具错误保留，不能算三个产品缺陷；新工具先放远端.env执行，不改变正在运行ARM候选的源码。本机epoch修复、直接回归和五条新增共享程序尚未同步，不能将现有992项通过结论扩展到该候选。

```sh
bash tools/remote.sh run python3 tools/compat.py --frozen \
  --java-home ~/parrot/lang/scheme/.env/jdk \
  --java-patch patches/jvm/assert-r6rs-return.patch --full
```

语义追踪还校验失败原件、修复证据摘要与当前源码候选；13项正反门禁通过。不得仅给缺陷填写成功批次名或修改旧摘要来关闭问题。原JVM JUnit为1297项；独立补丁新增1个测试方法，1298项通过不应与原测试计数混称。

该批次使用当时保存在远端的冻结源码。

```sh
bash tools/remote.sh run python3 tools/compat.py --frozen \
  --java-home ~/parrot/lang/scheme/.env/jdk --full
bash tools/remote.sh run python3 tools/run_java_tests.py
```

`java-tests-rust.json` 保留自动生成测试、人工迁移映射、未迁移断言和全部失败输出。自动测试通过但仍有未迁移断言时，整体门禁仍失败。当前冻结JVM审计共4236条断言，自动测试1489条、人工映射2747条；r20完整4236/4236通过、未迁移0、源码不变。一个断言可映射多个Rust测试，必须全部通过；一个Rust测试也可覆盖多个原断言，不把测试函数数量冒充原始断言数量。ThreadLocal所有权及null内部表示采用Rust显式账本和类型合同，映射范围中记录差异，仍需人工语义复审。

人工测试包含公开运行时、内部编译器与展开 VM、真正 CLI 子进程、Rust 静态类型/生命周期合同和独立进程嵌入合同。Java 中可以动态构造的 null、非法 UTF-16、线程越权和错误类型操作数，在 Rust 中分别由类型检查、字符串构造和生命周期约束拒绝；这属于接口适配，不宣称两种宿主语言具有相同异常类型。字节码字段合同从当前实现提取确切 Op 声明并记录其哈希，只为不涉及宏计划的字段检查提供不可构造的占位 Plan，禁止手写替代指令模型。

`rust-contracts.json` 记录 18 个正反例，反例只能返回指定编译诊断码。`embedding-probes.json` 记录 Fiber 6、Executor 9、编译取消 7 项公开 API 合同，共 22 个独立进程。FiberProbe 的六个原始场景已分别直接迁入 Engine 测试；ExecutorProbe 的五个场景分解为九项，额外单列容量、排队取消、所有者身份和多值/重复唤醒，不能仅用标量完成代替多值合同。编译取消保留原七场景。

各组启动由 Cargo 返回确切路径的测试产物，每个子进程只执行一个指定合同，20 秒内结束，必须有确切测试名及通过数量，零测试不算成功。报告保存测试及工具源码哈希，源码变化使整体失败。这些子进程不运行 Java、不模拟产物输出；并不声称发布了 JVM 风格的 JAR 或新的独立 Rust SDK 发布包。

该批次曾通过 `--java-root` 显式传入 Java 源码。当前完整对照命令见[当前 JVM 对照入口](#当前-jvm-对照入口)。

基线包含 Java core/cli 的源码、资源、测试、构建 POM 和全部 R6RS JSON 语料。旧 CLI JAR 已确认落后于当前符号零修复，因此不作为执行基线，只保存审计哈希。工具将冻结文件与固定依赖复制校验到本项目，在隔离目录直接重编译 Java 语言核心与探针，记录 javac 版本和全部 class/resource 哈希。正式发布的两次 clean 可重现构建仍需后续验证。

默认运行`compat/language.json`中当前基础集合。`--full`额外运行`compat/pending.json`和Java `testkit/r6rs/*.json`中全部用例；r07为885/885通过，源码不变。文件名pending保留历史身份，不代表当前失败。标准能力没有实现也作为失败记录，不因“暂不支持”跳过。JUnit迁移由独立的4236条原断言门禁覆盖。后续修改必须新建证据批次，不能把r07用于尚未复验的新源码。

探针用结构化分行协议分别传递输出、最终值列表、错误码和 exit。文本按 UTF-8 编码为十六进制，避免换行、制表符或中文破坏记录。Java 源目录和 Maven 缓存只读，编译产物只写到本项目 `.runtime/compat`。完整语料从校验过的冻结副本读取。Rust 探针使用相同 VM API，不通过改写 Scheme 程序伪造兼容。

每例设置进程超时；超时、探针协议损坏、工具异常、缺少编译器或基线漂移都是失败，不能算语言兼容通过。报告保留 Java 和 Rust 原始观察量与 Scheme 原程序。附加 stdout 预期的 Java 用例还核对基线本身，不能两边都出错便算通过。

原报告位置：

- `docs/evidence/differential-foundation.json`：基础集合。
- `docs/evidence/differential-full.json`：完整集合和已知边界。
- `compat/java-baseline.json`：冻结索引和标准导出清单。
- `docs/evidence/java-source-build.json`：本次 Java 隔离编译版本与产物哈希。

报告保存参与验证的 Rust 文件 SHA-256，并检查整个验证期间未变。需要更新 Java 基线时先查看变化，再显式使用 `--freeze`。禁止自动跟随 Java 目录的实时变化，或为了让测试通过而删除失败用例。

## 四、仍需增加的测试

Unicode官方语料专项只能在远端运行，原始语料保存在本项目.env，校验固定SHA256后使用：

```sh
bash tools/remote.sh run python3 tools/run_unicode_corpus_review.py \
  --complete-normalization --report docs/evidence/unicode-corpus-r03.json
```

每次使用新的报告名。r02已通过NormalizationTest15.1全部19074行的20个正规化不变量，共381480次公开VM比较，预期直接来自官方列；另外补齐Part1未列出的1095035合法标量的四种正规化恒等关系，共4380140次比较。WordBreakTest1826行四种大小写转换共7304次比较通过，预期来自固定ICU默认MidLetter规则。保留运行源码、工具、语料摘要和失败样本；词边界转换差分不等于独立边界证明，全部大小写上下文仍未穷举。

宽向量GC专项同样只能在远端执行：

```sh
bash tools/remote.sh run python3 tools/run_gc_workspace_review.py \
  --report docs/evidence/gc-workspace-r03.json
```

System代理分配器只在公开collect_garbage调用窗口测量；1024/262144槽各四种形状共8项，单次请求小于64KiB且总请求小于128KiB，并验证共享、环及闭包代码保活。r01真实失败保留，分批标记修复后r02的8/8通过；这不是全域OOM、任意对象图工作区或暂停时延证明。

失根槽清扫另有独立故障注入，不与宽向量标记混计：

```sh
bash tools/remote.sh run python3 tools/run_gc_sweep_review.py \
  --report docs/evidence/新的清扫批次.json
bash tools/remote.sh run python3 tools/run_heap_allocation_review.py \
  --report docs/evidence/新的堆槽分配失败批次.json
```

公开VM先导入4096/8192/16384个宿主引用并撤销其Root，仅在显式GC窗口记录或拒绝大于等于65536字节的申请。旧实现六组仅两组通过，8192/16384对象清扫会请求65536/131072字节，拒绝时进程abort。新增槽时fallible预留空闲索引后，`gc-sweep-20261124-r03`六组全部通过，窗口最大请求33024字节；同时核对原宿主引用/列表保活、失根槽回收及同VM继续求值和导入。首轮32768字节阈值也拒绝既有标记工作区，原失败保留但不单独归因清扫。std/no_std堆单元各8/8和原堆槽三阈值3/3另记证据。持续拒绝小申请、全部对象图及全部宿主分配仍未验收。

根登记表另有真实2048字节拒绝与恢复，覆盖std/no_std核心和普通datum/宿主引用两种导入共四场景。全部私有根登记返回Result并传播失败；导入前先预留根位置以避免失败计费。新增容量溢出单元在两配置下核对旧句柄、外VM拒绝、失根裁剪和后续追踪。失败定位、调用点范围、独立探针命令与尚未fallible的Arc等内存域见[内存失败与恢复合同](MEMORY-FAILURE-RECOVERY.md)。

无GC宿主根退役探针以全局分配器追踪实际活跃申请，分别运行65536/262144/1048576次布尔datum导入、克隆与释放。旧候选最多保留58716160字节；复用退役登记后std与no_std各三规模的预热后净增长及峰值增长均0字节，并验证旧克隆Root、列表、GC及后续求值。阈值32768字节是固定工作负载回归界限，不是RSS或端侧设备指标。单元失败基线1/3与修复后两配置各3/3分开固定，首轮探针借用检查失败也保留。

继续扩展冻结Java基线之外的规范反例、资源边界和随机组合测试。针对资源配置建立更多std/no_std、debug/release、MSRV和跨字宽矩阵。现有基线的4236条全部有迁移记录，更新基线后必须重新审计，不能继承当前覆盖数字。低内存、可暂停、长期回收及真实设备结果按各自退出条件验收，不由迁移计数替代。

增加分配失败注入、每一安全点取消、GC 压力下每类对象及续延的 root 测试；对 native 错误、重入、阻塞、过期恢复和 VM 销毁建立生命周期合同。采用可复现 seed 和自动最小化的 Reader/编译器 fuzz，未来对外部字节码增加格式 fuzz。

工业嵌入式验收还必须在真实 MCU、RK3576 和真实 Parrot 中执行相同标准语料。记录 RAM/栈峰值、固件大小、GC 暂停、启动时间、吞吐、取消时延、长时间驻留代码、连续任务和泄漏。宿主回调和大数原语没有分片前不得声称硬实时。

## 五、证据解释

基础集合全部通过仅表示这些已列用例与冻结Java一致。完整集合失败时，项目的
“完全复刻”目标仍未完成。GitHub托管CI尚未实际运行，裸机目标目前只有交叉检查；
AArch64 Linux另有真实ELF用户态仿真。`embedded_actor`是独立调度示例，
`adapters/parrot`则已执行真实ThreadActorSystem测试。两者都不是实际板级执行，
不能用邻近层次的成功替代缺失验收。

持续运行专项通过公开VM执行代码替换、卫生宏、环对象退役、闭包与续延保活以及
错误恢复，每128轮GC并采样受管堆、代码与RSS；使用最低轮数和最低时间双门槛。
工具、数值阈值及限定范围见[持续运行与驻留趋势验收](LONG-RUN-VALIDATION.md)。
报告必须绑定当前候选，不用有限时长的固定工作负载推导全天候或设备稳定性。

## 六、复现历史 host-api 的宿主执行器

当前 JVM 的包外宿主验收使用第十节的 `run_sdk_host_suite.py`。以下命令用于复现含 `host-api` 模块的旧 JVM 归档。旧版宿主身份探针 `run_host_identity_review.py` 也使用 `--historical-reference`，并由 `--junit` 指定相应归档的原版报告。

在远端工程根目录使用 `tools/run_managed_consumer_review.py --historical-reference`，指定通过的 SDK 报告、
`compat/host-registry-consumer/managed.rs` 及新的批次名。工具核对归档摘要和解包后的源码，
在空 Cargo 缓存下运行包外消费者、Clippy、七个冻结 JUnit 原方法及两个编译期正反例。
它将包内 vendor 目录的绝对路径写入一次性消费者的 `.cargo/config.toml`。
Clippy 启动的子进程也能从消费者目录发现依赖源。首次失败和之后的复验分别保留原始报告。

## 七、同一源码 SDK 的全宿主验收

在指定远端工程目录运行 `tools/run_source_sdk_review.py`。用 `--license` 指定已登记的
许可批次，`--regression` 指定同一源码的正式回归批次，`--batch` 指定新批次。
工具分别构建两份源码归档，核对每个许可文件，再用空 Cargo 缓存从归档构建。
std 和 no_std 的解包测试按 Cargo 目标逐项核对二进制名称、测试名及出现次数。空目标也要保留。原始日志合并标准输出和错误输出，便于把每条测试记录归到启动它的目标；报告的 `test_targets` 字段给出各目标通过数。来源凭据由 `--source-receipt` 指定，同时核对工作区全量、共享差分原件和 SDK 语言源码摘要。差分使用独立重跑批次时用 `--differential-batch` 指定。

以下为旧版 `host-api` 的逐点复现步骤。对照测试使用该批次解包出的 `parrot-scheme-sdk` 作为 `--candidate`。
元数据探针和 Java 参考源码来自远端独立验收目录。包外执行器使用
`run_managed_consumer_review.py --historical-reference`，以 `--suite mixed-deadlines` 搭配
`compat/host-registry-consumer/mixed_deadlines.rs` 可重放时限相关的混合方法。
只有通过审查的通用观察才会计入 Rust 混合测试覆盖。

可信会话的测试可从解包 SDK 运行 `run_registry_executor_review.py --historical-reference --suite trusted_session`，
用 `--candidate` 指定解包目录。执行器成功、语言错误、注册工厂回滚、重复绑定及致命错误
使用 `run_managed_consumer_review.py --historical-reference --suite mixed-execution` 和
`compat/host-registry-consumer/mixed_execution.rs`。测试保留实际绑定句柄，确认其原先存在的
定时票据已经清除，并在适用的路径检查后续提交与错误对象身份。

使用 `tools/run_sdk_host_matrix.py --historical-reference --sdk <SDK批次> --batch <新批次>` 汇总，
每个通用子批次传入一个 `--part`，每个混合子批次传入一个 `--mixed`。
工具从两份独立范围清单读取通用方法和原登记点，核对 SDK 摘要与子批次实际使用的
crate，在隔离的 class 目录重新编译并运行所有通用 JVM 原方法。报告中的
`generic_points`、`mixed_points`、`mixed_remaining` 保存去重后的原始标识，
`parts` 可追溯每个输入报告及其 SHA-256。历史范围清单中的初审决定继续保留。
## 八、离线 SDK 的共享示例复验

在指定远端的项目根目录操作。JVM 参考来自 `compat/current-jvm-source.json` 指定的快照。首次验证新快照时执行下列命令。若同一快照已经通过，可复用对应的 JUnit 报告和 JAR。

```sh
bash tools/env-run.sh python3 tools/run_jvm_review.py --deterministic-reference
```

选择与待打包 Rust 源码摘要一致的许可和双配置回归批次。将对应编号分别赋给 `SCHEME_LICENSE_BATCH`、`SCHEME_REGRESSION_BATCH`，将新的 SDK 批次名赋给 `SCHEME_SDK_BATCH`，然后执行下列命令。

```sh
bash tools/env-run.sh python3 tools/run_source_sdk_review.py \
  --license "${SCHEME_LICENSE_BATCH:?请填写许可批次}" \
  --regression "${SCHEME_REGRESSION_BATCH:?请填写双配置回归批次}" \
  --batch "${SCHEME_SDK_BATCH:?请填写新 SDK 批次名}"
```

验收工具从当前快照选取共享示例，核对参考源码、JUnit 报告、JAR 及依赖摘要。它对两次生成的归档逐字节比较，在空 Cargo 缓存中重建，并从解包目录运行示例。报告 `shared_examples.cases` 保存命令参数、REPL 输入、两端输出和退出状态。工作区测试按两种配置核对测试名称和执行次数。

## 九、历史提交 b6aed90 的语言测试清点

提交 `b6aed900c0e5ee1ca5f5ee3bfbd7f72272ff048e` 的 core 和 cli 共有 1,307 个 JUnit 方法。原 1,297 个方法中的 4,236 个登记点逐条沿用已核验的实现。新增十个方法共 26 个登记点，其中续延六个、assert 十个、立即完成与资源退役七个、Reader 三个。一个登记点可以是断言、辅助调用或覆盖多值的循环；详细报告给出方法、源文件行号、操作和 Rust 测试名。通用 host-api 的方法和混合场景有单独的范围清单。

在指定远端的项目根目录运行下列命令。上游输入为 Git 导出的只读语言归档，原版 JUnit 报告和修正版差分报告各有独立身份。复验时使用新的报告名。

```sh
bash tools/env-run.sh python3 tools/run_jvm_review.py \
  --historical-reference --upstream-archive .env/b6aed90-language-junit.tar \
  --report docs/evidence/jvm-original-b6aed90-repeat.json
bash tools/env-run.sh python3 tools/audit_current_jvm_migration.py --historical-reference \
  --junit docs/evidence/jvm-original-b6aed90-repeat.json \
  --migration docs/evidence/migration-realm-records-20261127-r02.json \
  --sdk docs/evidence/sdk-realm-records-20261127-r02.json \
  --report docs/evidence/current-migration-b6aed90-repeat.json
```

验收工具先比对 Javac AST 与 JUnit XML 的方法名，再检查基线迁移报告及空缓存 SDK 的 Cargo 日志。上游方法正文或调用点变化、映射重复、缺少实际通过记录、候选摘要不同，均会留下失败报告。[原版回归](evidence/jvm-original-b6aed90-20261127-r02.json) · [逐登记点对账](evidence/current-migration-b6aed90-20261127-r02.json)

## 十、复验包外宿主与随机 Reader

在指定远端的项目根目录运行。将 `SCHEME_SDK_BATCH` 设为当前源码已验收的 SDK 批次，`SCHEME_HOST_BATCH` 设为新的报告名。第一条命令从当前 JVM 快照取包外示例，逐字节核对 Java 和 Rust 的输出，并执行 Rust 宿主合同及编译期生存期反例。

```sh
bash tools/env-run.sh python3 tools/run_sdk_host_suite.py \
  --sdk "${SCHEME_SDK_BATCH:?请填写当前 SDK 批次}" --batch "${SCHEME_HOST_BATCH:?请填写新批次}"
bash tools/env-run.sh python3 tools/run_property_stress.py \
  --reader-only --cases 1000000 --seed 20261127 \
  --report docs/evidence/reader-million-repeat-01.json
```

Reader 专项只选择随机 Unicode 输入属性，报告单列样本数、种子、运行配置、超时、回归语料与源码摘要。完整六属性测试省略 `--reader-only`。资源恢复探针在同一 VM 上先求值算术和列表，再注入故障，核对具体额度的错误信息，最后再次求值相同表达式。[Reader 百万输入](evidence/reader-million-collect-bindings-20261128-r01.json) · [五种资源故障与同 VM 恢复](evidence/recovery-collect-bindings-20261128-r01.json)

## 历史符号打印补丁参考

在指定远端的项目根目录运行以下命令。报告名需使用新的批次。命令应用经过摘要校验的独立 JVM 补丁，并保留旧参考供历史批次重放。

```sh
bash tools/env-run.sh python3 tools/run_jvm_review.py --sparse-symbols --report docs/evidence/新批次-junit.json
bash tools/env-run.sh python3 tools/compat.py --frozen --java-home "$PWD/.env/jdk" --sparse-symbols --full --report docs/evidence/新批次-differential.json
```

Rust 的 `sparse_symbols` 集成测试直接迁移上游两个方法，检查 65,536 个 UTF-16 单位边界、超限错误和普通及自定义端口往返。差分集还逐字核对特殊符号、首字符转义和词内转义。上游文件和方法对应关系见[补丁清单](../compat/jvm-sparse-symbol-20261202.json)。

## 标准库导出与求值阶段

在远端独立环境运行 `cargo test --offline --locked -p parrot-scheme-rust --test r6rs_exports`，追加 `--no-default-features` 可覆盖无默认特性配置。测试从 Chez 版本 6 环境枚举的 1,466 项绑定构造 54 个程序，检查 26 个库中同一标识符两次前缀导入的身份，并在运行期、展开期和 `eval` 环境确认过程绑定。三端的逐程序输出和输入摘要见[导出验收](progress/evidence/jvm-exports-eb2c918-r01-exports/report.json)。

## 未捕获异常的宿主和 CLI 验收

Rust 宿主可从 `Error` 读取消息、原始条件和源位置。批处理 CLI 遇到显式未捕获异常时，在诊断首行显示 `[uncaught] Unhandled Scheme exception`。两种 Rust 配置覆盖消息分片期间的 GC、取消、真实分配拒绝和同一 VM 重试。四种抛出方式在 AArch64 仿真中与 JVM 逐字节比较 stderr，在 Cortex-M7 内外堆核对异常类别。[跨端原件摘要](progress/evidence/jvm-macro-doc-187bd80-r01-host-targets/report.json)
