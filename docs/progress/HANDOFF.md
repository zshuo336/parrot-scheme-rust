# JVM 对标与 Rust 验收交接

## 2026-12-10 发行证据收尾、远端误删与分配审计

0.3.0 字符读取、转码及端口输入输出版已完成 19/19 道软件发行检查。两小时长稳实际执行 7,200.0 秒、64,859 轮、1,182,257 次求值，完成时活跃堆 1,756 字节，延迟最大值 122.08 毫秒。两种真机、板上性能与发布方生产签名仍待外部条件。[发行检查](evidence/power-strict-e97107c-r01-linekit-gates-19/report.json) · [长稳](evidence/power-strict-e97107c-r01-linekit-soak/report.json)

远端 `.runtime` 曾被带 `--delete` 的同步误删，从约 2,109 个目录降到 84 个。根分区当前可用 117 GiB。`icu4j-74.2.jar` 与 `commons-numbers-complex-1.2.jar` 已恢复并通过来源摘要核对。`.runtime/power-strict-e97107c-r01/` 只剩 `offline-sdk`，SDK 与 RK3576 包已从 `.env` 中按原摘要恢复到 `dist`。Linux CLI、Cortex-M7 固件、四份校验清单、历史发布输入和 `accepted-reviews.json` 尚未找回。后续同步禁止使用 `--delete`。

分配入口审计工具原先按旧的 `Box::new` 写法定位，当前实现已改用 `FallibleBox::try_new`。工具已改为匹配当前构造、待处理结果收集和清理表的写法及适用配置；当前同版 SDK 的 MIR 索引为 std 37,960 条、no_std 34,901 条，10 项定位检查通过。整数列表转字节向量在循环前按完整长度预留，逐字段扩容不会再次分配，一次性拒绝回归通过。

本轮新证据的构建主机名与项目根目录已统一脱敏为 `<remote-build-host>` 和 `<remote-build-root>`。解码缓冲修复的七个批次与分配审计工具批次均已同步更新摘要，完整身份扫描零命中。

## 2026-12-10 解码缓冲低内存修复

`%transcoded-byte` 原先直接 `Vec::push` 解码缓冲。基线副本允许首次 16 字节扩容、拒绝第二次，std 与 no_std 都以退出码 134 中止并输出 `memory allocation of 16 bytes failed`。现在 `%transcoded-need` 在消费底层字节前检查端口版本、容量和堆上限。失败时底层端口与解码端口都不改变。

本轮最终源码 std 42 个目标 3,615 项、no_std 36 个目标 3,035 项全通过。分配故障组 std 133、no_std 127 项通过，1,380 个共享程序与 JVM `be9e30c` 逐项一致，源码不变性为真。`cargo fmt --check`、Clippy 与 Cortex-M7 交叉检查通过。[失败原件](evidence/power-strict-be9e30c-r01-transcoded-need-before/report.json) · [修复](evidence/power-strict-be9e30c-r01-transcoded-need-recovered/report.json) · [共享程序](evidence/power-strict-be9e30c-r01-transcoded-need-differential/report.json)

下一动作：按分配入口清单继续处理其余恢复点。MCU、RK3576 真机与发布方签名仍等待外部条件。

## 2026-12-10 指定来源切换与远端缓存清理

本轮已确认当前仓库就是 Rust 项目，真实 JVM 实现在 `../languages/parrot-scheme-jvm`，当前提交 `be9e30c`、602 个文件、归档 `33f82e7b…`。相对 `e97107c` 只有 `cli/pom.xml`、`LanguageServer.java`、`LanguageToolsIT.java` 和 `docs/JAVA-SDK.md` 4 个变化，核心语法、语义、R7RS/R6RS 语料不变，Rust 语言实现无需新增迁移。[逐文件证据](evidence/jvm-current-be9e30c-r01-inventory/report.json)

最新原版 JUnit 执行 1,450 项，1,449 项通过、0 失败、1 错误。唯一失败为 `LanguageToolsIT` 读取 shaded CLI 中不存在的 `pom.properties`，上游修复前保留为外部等待项；Rust std 与 no_std 各 3,614 项、失败与过滤均为 0。[原版结果](evidence/jvm-current-be9e30c-r01-original/report.json) · [std](evidence/jvm-current-be9e30c-r01-workspace-std/report.json) · [no_std](evidence/jvm-current-be9e30c-r01-workspace-core/report.json)

远端清理 2,542 个闲置 Cargo `incremental` 目录，释放约 9.15 GiB，根分区可用 56.19 → 65.32 GiB。`.runtime` 输入、源码、`dist` 发行包、证据日志及已校验归档保留。三份历史报告中残留的本机绝对路径和 7 处文档路径已统一为仓库相对路径，三份受影响报告及其两张引用报告的摘要已递推更新；追踪 check 无告警。进度页为 `http://127.0.0.1:8783/PROJECT_TODO.html`。

下一动作：提交推送后，继续 T04-04 的分配入口恢复，按批积累下一轮工作区、迁移、共享程序和发行证据；两种真机与发布方签名保持外部阻塞。


## 2026-12-10 JVM 来源、发行和内存复验续接

Rust 从项目根目录按 `../languages/parrot-scheme-jvm` 解析唯一 JVM 工作区。其 `main`、上游 `main` 和远端使用的清单对应最新提交 `be9e30cb6215fd127c0574f809f44c35e2348ec9`。602 个文件的归档 SHA-256 为 `33f82e7b112288ecffa2f0d0a14239d9ae4644c3a2e3903d682e67751da71d3b`。[来源配置](../../compat/current-jvm-source.json) · [逐文件证据](evidence/power-strict-e97107c-r01-designated-language-source-confirmed/report.json)

流式读取版已经完成 19/19 项软件验收。两小时长稳共执行 1,082,941 次求值，完成时活跃堆为 1,756 字节。端口和字符串行读取合批的发行作业已接入新源码，其四份归档和长稳使用各自的发行记录。[流式版发行证据](evidence/power-strict-e97107c-r01-streamslice-gates-19/report.json) · [端口版源码接入](evidence/power-strict-e97107c-r01-memory-line-active/report.json)

在远端构建目录执行以下只读命令，可查看当前端口版的最新验收数、发行日志以及长稳最近的观测值。长稳开始采样后会生成 `events.out`。

```sh
cd ~/parrot/lang/scheme
tail -n 1 .runtime/power-strict-e97107c-r01/release-linekit-gates-run.log
tail -n 5 .runtime/memory-line-e97107c-r03/kit.log
tail -n 1 .env/power-strict-e97107c-r01-linekit-soak/events.out
```

内存清单中的 38 处旧调用已逐一在新 SDK 的编译结果中定位。余下 108 处本版调用中，42 处已关联到双配置分配器观测，66 处继续核对。在含 4,099 字节名称的样本中，语法计划深复制请求 3 次分配，记录作用域向量请求 1 次，分页名称表请求 3 次。这三类操作的实际调用路径与失败恢复仍需分别验证。远端 `.runtime/copy-cost-streamslice-r01/observations.json` 保存全部 38 个进程的结果。[调用位置复核](evidence/power-strict-e97107c-r01-streamslice-copy-reviewed-pairs/report.json) · [实际分配](evidence/power-strict-e97107c-r01-streamslice-copy-allocator-observed/report.json)

## 2026-12-10 宿主输入与发行续接

从 Rust 仓库根目录解析 `../languages/parrot-scheme-jvm`，重新采集的 602 个文件对应最新提交 `be9e30cb`，归档 SHA-256 为 `33f82e7b112288ecffa2f0d0a14239d9ae4644c3a2e3903d682e67751da71d3b`。下一次上游更新仍由 `tools/current_jvm.py` 从该工作区采集。语言运行入口位于上游 `core/src/main/java/parrot/lang/scheme/Engine.java`。[当前来源](../../compat/current-jvm-source.json)

宿主输入修订在远端工作区通过 std 的 3,610 项和无默认特性的 3,030 项。文本与字节端口发生分配错误后，原 VM 能重读完整的 4,099 字节前缀和最后 4 字节。宿主在读到 UTF-8 多字节字符中间或 EOF 时取消，本轮 96 次观测均在重试时完整恢复。归档、长稳及板测各自按原任务验收。[候选验收](evidence/power-strict-e97107c-r01-host-input-accepted/report.json) · [取消复验](evidence/power-strict-e97107c-r01-host-input-cancel-boundaries/report.json)

宿主输入、端口输出和字符串端口按行读取并入 T06-04.1507 制包。T06-04.1486 的单独排期已移除。远端隔离目录 `.runtime/memory-line-e97107c-r03/` 的 `kit.log` 保存制包记录，最终 19 项结果归入 `linekit-gates-19`。在 1 步预算和 32,768 字符输入下，两颗 CPU 上每次运行的最长片耗时中位数由 599.6–624.7 微秒降到 35.2–54.6 微秒。MCU、RK3576 和正式签名分别等待设备与发布方。[行读取验收](evidence/power-strict-e97107c-r01-memory-line-accepted/report.json) · [合批排期](evidence/power-strict-e97107c-r01-memory-line-kit-queue/report.json) · [移除记录](evidence/power-strict-e97107c-r01-memory-line-queue-replacement/report.json)

## 当前 JVM 来源与差分复验

当前上游目录为 `../languages/parrot-scheme-jvm`，本次历史验收使用提交 `e97107c7` 的全部 602 个文件。普通 JUnit 构建会按顺序应用确定性数学和交互记录补丁。原版和修正版分别通过 1,450 个同名测试，修正后的 JAR 通过 9 组交互会话的 34 次求值。[构建说明](../REMOTE_BUILD.md) · [JAR 复验](evidence/power-strict-e97107c-r01-reference-record-consumer/report.json)

基础差分首次通过 247/250。三个记录字段操作的旧预期仍为 `range`，当前 JVM 和 Rust 均为 `assertion`。修订后的基础与全量入口从快照绑定的语料读取程序及预期，分别通过 250/250 和 1,380/1,380。初次失败与复验分别保留。[首次结果](evidence/power-strict-e97107c-r01-reference-foundation-before/report.json) · [基础复验](evidence/power-strict-e97107c-r01-reference-foundation-aligned/report.json) · [全量复验](evidence/power-strict-e97107c-r01-reference-record-full/report.json)

在 32,768 项未知长度的输入流上，远端主机的 48 次大块扩容取消均返回 `Cancelled` 并释放本次读取的堆。第九次大块扩容时触发取消，从发出信号到公开接口返回的线程 CPU 中位数为 0.233 ms，全部 48 次中的最大值为 0.381 ms。MCU 与 RK3576 的实测值待有设备后补录。[逐次数据](evidence/power-strict-e97107c-r01-stream-growth-cancel/report.json)

## 同一会话内的记录类型和构造描述符

旧版交互会话连续定义父类型和两个子类型时，后声明的类型可能覆盖父类型的隐藏描述符。Rust 现在把生成标识符的位置保存到会话快照，并共享只读记录表。指定 JVM 的独立修正为每个顶层记录声明保留两个私有绑定。补丁适用于提交 `e97107c7`，与数学参考补丁分别保存。[JVM 补丁](../../patches/jvm/interaction-record-descriptors-e97107c.patch) · [JVM 复验](evidence/power-strict-e97107c-r01-record-session-java-junit-retry/report.json)

远端 std 和 no_std 工作区分别通过 3,596 和 3,016 项。1,450 项 JUnit、4,637 个迁移断言及 493 项 R6RS 义务通过。带补丁的 JVM 重新执行全部 1,380 个共享程序，与本次 Rust 逐项一致。在两种宿主配置下，40 次真实分配拒绝均可在原会话重试。1 MiB 与 16 MiB 的 Cortex-M7 仿真各通过 10 项。[共享程序](evidence/power-strict-e97107c-r01-record-session-patched-corpus-confirmed/report.json) · [候选验收](evidence/power-strict-e97107c-r01-record-session-candidate/report.json) · [构建根接入](evidence/power-strict-e97107c-r01-record-session-integration-queue/report.json)

## 分页导入表的低内存恢复

`only`、`prefix` 和 `rename` 在 std 和 no_std 下经真实分配调用栈逐次核对，分页存储的 336 次单次或持续拒绝全部返回资源错误。原会话继续读取旧绑定并成功重试。旧实现中已确认有 24 次导入表复制和 24 次库绑定插入在拒绝分配时中止。会话元数据复制另有 24 次中止，继续在 T04-04 跟踪。[故障基线](evidence/power-strict-e97107c-r01-import-tree-node-before/report.json) · [分页存储验收](evidence/power-strict-e97107c-r01-import-paged-copy-recovery/report.json)

在两颗逻辑 CPU 共 180 次测量中，同一交互 VM 完整导入 `(rnrs)` 的峰值新增内存中位数由 231,346 降到 143,474 字节，累计请求由 384,782 降至 341,846 字节。指定 JVM、旧版和修订版 Rust 逐项对照 172 个程序。远端 std 与 no_std 分别通过 3,594 与 3,014 项，1 MiB 和 16 MiB 的 Cortex-M7 仿真各通过 9 项。当前构建根按源码摘要依次接入导入相位和分页导入表。[成本测量](evidence/power-strict-e97107c-r01-import-paged-copy-cost/report.json) · [候选验收](evidence/power-strict-e97107c-r01-import-paged-copy-candidate/report.json) · [接入排程](evidence/power-strict-e97107c-r01-import-paged-copy-integration-queue/report.json)

## 库的导入相位与低内存恢复

指定 JVM 的实现目录由 Rust 根目录下的 `compat/current-jvm-source.json` 解析为 `../languages/parrot-scheme-jvm`。本轮使用该仓库的 `e97107c7`。在交互式 VM 已保留 53,953 位相位整数的条件下，再导入一个普通过程时，修订前每次都要复制这个整数。修订后常用相位使用静态值，自定义相位共享不可变存储。新增相位确实需要分配时，内存不足会返回资源错误，原 VM 可以重试。30 个故障与对照场景全部通过，旧版在相同场景中有 16 次进程中止。[宿主验证](evidence/power-strict-e97107c-r01-import-phase-recovery/report.json)

在两颗逻辑 CPU 的 180 个样本中，上述 VM 只导入加法时，每次提交的分配次数中位数由 3,341 降至 2,255，累计申请字节中位数由 573,899 降至 219,163。75 个程序逐个对照 JVM、旧 Rust、新 Rust。Cortex-M7 的 1 MiB 与 16 MiB 堆各通过 15 个仿真场景。两种工作区、4,637 项 JVM 迁移断言、493 项 R6RS 义务和 1,380 个共享程序都已绑定到这份源码。构建根的接入在导入名称版发行作业释放锁后进行。[成本测量](evidence/power-strict-e97107c-r01-import-phase-cost/report.json) · [候选验收](evidence/power-strict-e97107c-r01-import-phase-candidate/report.json) · [接入排程](evidence/power-strict-e97107c-r01-import-phase-integration-queue/report.json)

## 12 月 10 日远端制品验收

上一版语法异常 SDK 已取得全部 19 项软件发行证据，包括四份归档与两小时长稳。随后，构建机按源码摘要依次接入了条件列表、记录类型名、动态求值异常、共享导入表和导入名称恢复修订。新一轮发行使用这份已通过 std、no_std、JVM 对照和两种 M7 堆仿真的源码。新制品的 19 项结果在进度页单独登记。[前版完整验收](evidence/power-strict-e97107c-r01-syntaxconditionkit-gates-19/report.json) · [当前源码接入](evidence/power-strict-e97107c-r01-import-name-integrated/report.json) · [当前发行](evidence/power-strict-e97107c-r01-import-name-release/report.json)

## 未知长度的流式读取

通过 `DatumInput` 逐字生成列表和向量，比较 4,096 项与 32,768 项，涵盖普通输入和 datum 注释。两颗逻辑 CPU 上共采集 192 个样本。32,768 项普通向量在流式入口均发生 9 次申请至少 256 KiB 的重分配，文本入口为 0 次。两种入口均逐一核对值、子节点位置、下一 datum 和释放后的活跃堆。此批测量整个 `read_next` 的 CPU 时间。未知长度扩容及物理板时延继续跟踪。[流式测量](evidence/power-strict-e97107c-r01-stream-input-growth-baseline/report.json)

## 交互导入和缓存库的低内存恢复

用交互模式保留一个长别名后，再导入另一个绑定时需要复制已有名称。通过标准 VM 接口拒绝这次分配，修订前的进程会中止。修订后返回资源错误，仍可在原 VM 调用旧别名或再次提交导入。缓存库使用 `only` 筛选时，未选中导出的外部名字和内部规范名也覆盖了相同的故障场景。[交互回归](evidence/power-strict-e97107c-r01-interaction-import-key-recovered/report.json) · [缓存库回归](evidence/power-strict-e97107c-r01-cached-import-names-recovered/report.json)

指定 JVM 提交为 `e97107c7`。宿主两种配置共有 20 次实际名称分配拒绝，1 MiB 与 16 MiB 堆的 M7 仿真各通过 12 项。树节点及相位集合的物理分配仍列在 T04-04。共享导入表和本次修订共用一轮发行验收。[候选验收](evidence/power-strict-e97107c-r01-import-name-candidate/report.json) · [合批记录](evidence/power-strict-e97107c-r01-import-name-merged-queue/report.json)

## 复用动态环境的导入表

多次在同一个环境里调用 `eval` 时，编译器、语法上下文和环境共同持有导入表。已初始化的用户库也可复用导出表。交互环境添加绑定时按需复制。在前缀、改名、遮蔽、闭包、宏与错误恢复等 34 个程序上，指定 JVM 与两版 Rust 的结果一致。[语言对照](evidence/power-strict-e97107c-r01-eval-imports-edges/report.json)

构建机上同一 VM 复用完整 `(rnrs)` 环境，求值 `(+ 20 22)` 的单条 `eval` 指令实际分配次数中位数由 2,330 降至 153，累计请求字节由 390,602 降至 15,556。测量包括三种导入范围、三种输入，每个组合每版 15 次，按各组后 12 次计算中位数。Cortex-M7 仿真的 1 MiB 精简库配置通过 29 个程序，16 MiB 完整库配置通过 34 个，每项都在同一 VM 重试并验证销毁后活跃堆归零。[分配测量](evidence/power-strict-e97107c-r01-eval-imports-cost-final/report.json) · [1 MiB 仿真](evidence/power-strict-e97107c-r01-eval-imports-m7-small-r01/report.json) · [16 MiB 仿真](evidence/power-strict-e97107c-r01-eval-imports-m7-full-r01/report.json)

## 动态求值的条件对象

`eval` 在编译输入或转换循环输入时遇到语法错误，会按顺序提供 `&syntax` 和 `&message` 两个简单条件。`syntax-violation-form` 返回原始输入对象。宿主可以用 `syntax` 错误码识别未捕获的条件。无效环境和不可作为 datum 的过程返回 `assertion`。[修复前的 21 项差异](evidence/power-strict-e97107c-r01-eval-syntax-before/report.json) · [36 个程序的修复复验](evidence/power-strict-e97107c-r01-eval-syntax-after/report.json)

本轮在指定 JVM 的同一快照上核对了 4,637 个迁移断言和 493 条规范义务。Cortex-M7 仿真的 1 MiB 与 16 MiB 两种堆配置各通过 36 个程序，每项均在原 VM 重试并检查销毁后的活跃堆。[候选验收](evidence/power-strict-e97107c-r01-eval-syntax-candidate/report.json) · [1 MiB 堆](evidence/power-strict-e97107c-r01-eval-syntax-m7-small-r01/report.json) · [16 MiB 堆](evidence/power-strict-e97107c-r01-eval-syntax-m7-full-r01/report.json)

## 记录类型名与条件访问器

类型名 `&warning` 用于记录语法。以普通表达式求值会产生编译错误，读取描述符应写 `(record-type-descriptor &warning)`。词法变量可以遮蔽同名类型。指定 JVM 与 Rust 的 53 个比较程序中，旧 Rust 的 16 个差异已修复。向 `condition-accessor` 传入非法过程时，现在直接检查类型并借用刺激物。双配置在前置运行时修订上完成 72 次内存拒绝。合并候选另在 Cortex-M7 的 1 MiB 与 16 MiB 堆上逐分配点验证资源错误、原 VM 重试与释放。[编译与语义](evidence/power-strict-e97107c-r01-record-name-language-edges/report.json) · [内存恢复](evidence/power-strict-e97107c-r01-record-accessor-focused/report.json)

std 工作区通过 3,586 项，no_std 通过 3,006 项。同源复核 4,637 个 JVM 迁移断言、493 条规范义务和 1,380 个共享程序。条件列表和记录名修订共用一次制品回归。[合批验收](evidence/power-strict-e97107c-r01-record-name-candidate/report.json) · [发行队列](evidence/power-strict-e97107c-r01-record-name-release-merged/report.json)

## 复合条件分量列表的分片

对标上游为 `../languages/parrot-scheme-jvm`，提交 `e97107c7`。`simple-conditions` 在分量超过 256 项时分片构造不可变列表。在 32,768 个交替分量的热 VM 样本中，最长片 CPU 时间中位数从 1.885 降至 0.568 毫秒。一次给足预算时，CPU 总时间从 3.355 增至 5.774 毫秒。四个版本在同一 CPU 交错运行，记录 1,536 次冷热测量。[成本对照](evidence/power-strict-e97107c-r01-condition-list-cost/report.json)

43 个边界程序在 JVM 与前后两版 Rust 上逐项一致。std 与 no_std 工作区分别通过 3,584 和 3,004 项，逐名核对了新增的三项测试。4,637 项迁移断言、493 条标准义务及 1,380 个共享程序均已在当前源码核对。Cortex-M7 的两种堆配置分别通过 8 和 10 个宽度、取消或恢复场景。两套真机的时延仍待实测。[候选验收](evidence/power-strict-e97107c-r01-condition-list-candidate/report.json) · [发行队列](evidence/power-strict-e97107c-r01-condition-list-release-queue/report.json)

## 语法异常的构造与内存恢复

原先在构造 `syntax-violation` 条件时，48 字节的分配失败会终止宿主进程。异常的表单、子表单、消息和可选过程名现在通过可报告资源错误的值数组构造。显式、推断及匿名过程名三种情况下，std 和 no_std 共通过 84 次分配拒绝，每次均验证已有绑定和同一 VM 的重试。指定 JVM 与前后两版 Rust 的 24 个程序逐项一致。[故障记录](evidence/power-strict-e97107c-r01-syntax-condition-before/report.json) · [构造及语义验证](evidence/power-strict-e97107c-r01-syntax-condition-focused/report.json)

Cortex-M7 仿真的 1 MiB 堆与 16 MiB 堆各通过 42 次分配故障，栈保护完好，销毁 VM 后活跃堆为零。工作区 std 3,581 项、no_std 3,001 项通过，同一源码关联 4,637 项迁移断言、493 条规范义务和 1,380 个共享程序。[同源验收](evidence/power-strict-e97107c-r01-syntax-condition-candidate/report.json) · [小堆仿真](evidence/power-strict-e97107c-r01-syntax-condition-m7-small/report.json) · [完整库仿真](evidence/power-strict-e97107c-r01-syntax-condition-m7-full/report.json)

捕获存储与异常构造修订共用一轮制品回归。远端队列记录位于 `.runtime/syntax-conditions-e97107c-r01/release-queue.log`，各项发行检查单独登记。[合并打包记录](evidence/power-strict-e97107c-r01-syntax-condition-release-merged/report.json)

## 语法捕获与模板渲染

普通捕获、带后缀的重复模式和模板渲染在旧实现各配置的 43 个实际分配点中有 7 处可导致进程终止。运行时现在按模式遍历顺序存储捕获，再按已编译的变量名取出绑定。模板缓存先校验完整列表并取得存储空间，再登记其对象 ID。std 和 no_std 分别通过 86 次单次或持续拒绝，原 VM 均保留旧绑定并能重试。Cortex‑M7 的 1 MiB 与 16 MiB 两种配置也各通过 86 次故障，栈保护完好，VM 销毁后活跃堆为零。[原始故障](evidence/power-strict-e97107c-r01-capture-storage-before/report.json) · [主机复验](evidence/power-strict-e97107c-r01-capture-storage-focused/report.json) · [小堆仿真](evidence/power-strict-e97107c-r01-capture-storage-m7-small/report.json) · [完整库仿真](evidence/power-strict-e97107c-r01-capture-storage-m7-full/report.json)

按指定 JVM 仓库 `../languages/parrot-scheme-jvm` 的 `e97107c7` 核对。104 个变量重排、空维度和嵌套重复边界程序在 JVM 与两版 Rust 上得到预期结果。工作区 std/no_std 分别通过 3,580/3,000 项，4,637 个迁移断言、493 条 R6RS 义务、1,380 个共享程序全部通过。[同源验收](evidence/power-strict-e97107c-r01-capture-storage-candidate/report.json) · [共享程序](evidence/power-strict-e97107c-r01-capture-storage-replay/report.json)

固定 CPU 上，512 次重复匹配的单指令累计申请从 490,736 降至 309,864 字节，8 个变量的短模式从 1,108 增至 1,140 字节。板上时延仍待实测。制品与已验向量游标修订合批，远端作业日志位于 `.runtime/syntax-capture-storage-e97107c-r01/release-queue.log`。[主机计时](evidence/power-strict-e97107c-r01-capture-storage-cost/report.json) · [发行队列](evidence/power-strict-e97107c-r01-capture-storage-release-queue/report.json)

## 向量模式匹配的内存拒绝恢复

`syntax-case` 的向量游标借用本次匹配创建的快照。修订前，空向量、单元素语法向量和普通向量在 std 与 no_std 各触发 6 次进程终止。修订后，每个入口少一次分配。两种主机配置各有 6 次拒绝正常返回资源错误，原绑定保留，原 VM 重试得到 42。Cortex-M7 的 1 MiB 语法库和 16 MiB 完整库也各完成三次正常对照与六次故障恢复。[原始故障](evidence/power-strict-e97107c-r01-vector-cursor-before/report.json) · [主机回归](evidence/power-strict-e97107c-r01-vector-cursor-focused/report.json) · [小堆仿真](evidence/power-strict-e97107c-r01-vector-cursor-m7-small/report.json) · [完整库仿真](evidence/power-strict-e97107c-r01-vector-cursor-m7-full/report.json)

唯一 JVM 上游为 `../languages/parrot-scheme-jvm`。当前对标提交 `e97107c7`，远端 std 与 no_std 工作区逐名通过 3,579 和 2,999 项。4,637 个迁移断言、493 条 R6RS 义务和 1,380 个共享程序均已核对。列表与向量修订合并执行制品回归，续接日志为远端构建根下的 `.runtime/syntax-vector-workspace-e97107c-r01/release-queue.log`。[合批验收](evidence/power-strict-e97107c-r01-vector-cursor-candidate/report.json) · [发行排程](evidence/power-strict-e97107c-r01-vector-cursor-release-queue/report.json)

## 运行时列表匹配与分配恢复

当前唯一 JVM 上游为 `../languages/parrot-scheme-jvm`，本轮快照为 `e97107c7`。列表模式沿 cdr 检查环，捕获元素时才复制 car。在远端 Linux 上交错测量每组八次，512 项剩余列表的最长单片中位数从 572.0 降至 209.5 微秒，嵌套列表从 566.8 降至 198.0 微秒。112 个边界程序在 JVM 与修订前后的 Rust 上逐项一致。此前的时延回退保留在同一任务的证据历史中。[遍历与计时](evidence/power-strict-e97107c-r01-syntax-spine-candidate/report.json)

std 与 no_std 工作区分别通过 3,578 和 2,998 项。4,637 项迁移断言、493 条 R6RS 义务、1,380 个共享程序均核对通过。两种宿主配置和两种 Cortex-M7 仿真配置各执行 24 次单次或持续内存拒绝，原 VM 均可重试。板上时延待设备实测。接续制品验收可读取指定构建根的 `.runtime/syntax-spine-e97107c-r01/release-queue.log`。[共享程序](evidence/power-strict-e97107c-r01-syntax-spine-replay/report.json) · [小堆仿真](evidence/power-strict-e97107c-r01-syntax-spine-m7-small/report.json) · [完整库仿真](evidence/power-strict-e97107c-r01-syntax-spine-m7-full/report.json) · [发行排程](evidence/power-strict-e97107c-r01-syntax-spine-release-queue/report.json)

## 运行时语法匹配的内存恢复

以指定 JVM 仓库 `../languages/parrot-scheme-jvm` 的 `e97107c7` 为参考。运行 `syntax-case` 时，列表、向量及剩余列表中的长标识符原先在双配置各 48 次内存拒绝下导致进程终止。修订在复制子标识符和剩余列表时检查分配结果，编译器合成的不可变记录、模式体与语法计划可共享。相同 96 次拒绝全部返回资源错误，同一 VM 的旧绑定及原程序重试均得到 42。[修复复验](evidence/power-strict-e97107c-r01-syntax-subtree-candidate/report.json) · [原始故障](evidence/power-strict-e97107c-r01-syntax-subtree-before/report.json)

远端 std、no_std 工作区逐名通过 3,577 和 2,997 项，4,637 项 JVM 断言、493 条规范义务和 1,380 个共享程序均已核对。Cortex-M7 的 1 MiB 语法库和 16 MiB 完整库各完成 48 次单次或持续拒绝，栈保护完好，销毁后的活跃堆均为零。制品发行已将编译模板和运行时匹配合批。续接时查看远端构建根的 `.runtime/syntax-subtree-e97107c-r01/release-queue.log`。[小堆仿真](evidence/power-strict-e97107c-r01-syntax-subtree-m7-small/report.json) · [完整库仿真](evidence/power-strict-e97107c-r01-syntax-subtree-m7-full/report.json) · [发行排程](evidence/power-strict-e97107c-r01-syntax-subtree-release-queue/report.json)

## 语法模板、局部宏与内存拒绝恢复

当前 JVM 取自 `../languages/parrot-scheme-jvm` 的 `e97107c7`。Rust 语法对象共享不可变 datum，局部宏借用编译输入。对需要保留的列表、点对和向量模板，编译器使用显式栈并检查分配结果。在 4,099 字节标识符上，std 和 no_std 各完成 78 次编译期分配拒绝，全部返回资源错误。每次都在原 VM 中核对旧绑定并重试。原先每种配置有 38 次进程终止。[修复复验](evidence/power-strict-e97107c-r01-syntax-clone-candidate/report.json) · [原始失败](evidence/power-strict-e97107c-r01-identifier-binding-pending/report.json)

两个工作区配置逐名通过 3,576 和 2,996 项测试，4,637 项 JVM 迁移断言、493 项 R6RS 义务以及 1,380 个共享程序均已核对。远端主机对 512 项语法向量的交错测量中，执行阶段累计申请从 977,804 字节降到 274,108 字节，高于入口的峰值从 475,624 字节降到 50,979 字节。其余内存入口、板上性能和制品发行按各自任务验收。[规范索引](../reference/R6RS-RUST-TRACEABILITY.md) · [主机测量](evidence/power-strict-e97107c-r01-syntax-clone-cost/report.json)

本次修订还在 Cortex-M7 仿真中以 1 MiB 精简库、16 MiB 完整库各重放 78 次分配拒绝，包含 VM 的回收、原绑定核对及相同源码重试。远端构建根接入由 `.runtime/syntax-clone-recovery-e97107c-r01/queue.py` 等待前序源码，合并发行由同一目录的 `release.py --queue` 接续。运行日志分别为 `queue.log` 和 `release-queue.log`。[端侧配置及结果](../MCU-EMULATION.md) · [合批排程](evidence/power-strict-e97107c-r01-syntax-clone-release-queue/report.json)

## 长标识符的编译期内存恢复

从 Rust 根目录解析 `../languages/parrot-scheme-jvm`，当前固定提交为 `e97107c7`。4,099 字节的 lambda 形参在 std 和 no_std 中各通过 18 次故障注入。两种工作区配置分别通过 3,576 项和 2,996 项，逐项核对了 4,637 个 JVM 迁移断言、493 项 R6RS 义务和 1,380 个共享程序。[合批证据](evidence/power-strict-e97107c-r01-identifier-binding-candidate/report.json)

两种配置各剩 38 次编译期内存故障导致进程终止。标识符模板和点对模板各占 8 次，局部宏占 22 次。远端 `.runtime/identifier-binding-sweep-e97107c/retained-std.json` 和 `retained-core.json` 保留用例、分配序号及进程退出码。后续复验先处理编译器发射语法模板时复制整份模板的路径，再处理宏展开。设备验收与发行仍按各自任务跟踪。[故障记录](evidence/power-strict-e97107c-r01-identifier-binding-pending/report.json)

## 当前 JVM 基线与远端续接

以 Rust 仓库根目录为起点，唯一 JVM 上游为 `../languages/parrot-scheme-jvm`。VM 入口为其中的 `core/src/main/java/parrot/lang/scheme/Engine.java`。工作区与上游 main 均为 `e97107c78f59285b4a52203c0f0a0d76e7c369b3`。已将工作区逐文件清单与远端实际归档比对，602 个文件的名称、内容及执行权限全部一致。归档 SHA-256 为 `865816071bda33acc2c4ca99e86cd8ff198eed9950edba9485598537db4f646d`。[来源配置](../../compat/current-jvm-source.json) · [本次核对](evidence/power-strict-e97107c-r01-canonical-checkout-confirmed/report.json)

库版本约束的诊断修订已合入。使用 `environment` 查询非法版本时，标准库与用户库都保留实际错误、调用位置及可捕获条件的类型。按相同方式查询不存在的库时返回缺失的库名，合法多版本查询仍选择最高匹配版本。原先 27 个程序有 25 个差异。修订后以指定 JVM 和 Rust 分别执行 171 个程序，结果逐项相同。双配置工作区通过 3,561/2,981 项，逐项核对 4,637 个迁移断言、493 条规范义务及 1,380 个共享程序重放。该源码的发行验收按新批次跟踪。[原始差异](evidence/power-strict-e97107c-r01-version-message-before/report.json) · [双端实测](evidence/power-strict-e97107c-r01-version-message-focused/report.json) · [合入记录](evidence/power-strict-e97107c-r01-version-message-integrated/report.json)

前一份嵌套块注释 SDK 的四份发行包已完成摘要回读，18/19 道软件检查已通过。两小时压力作业的进度可在构建机 `~/parrot/lang/scheme/.env/power-strict-e97107c-r01-nestedkit-soak/events.out` 查看。[发行检查](evidence/power-strict-e97107c-r01-nestedkit-gates-18/report.json)

Rust 的 256 字节块注释预读已合入，默认配置与核心配置通过 3,560 和 2,980 项，4,637 项迁移断言与 493 条规范义务均通过。1,380 个共享程序在合入的 Rust 代码上重放，对照本快照已验的 JVM 输出。两颗 CPU 上，块注释宽向量的最长分片 CPU 中位数降低 71.1% 至 73.9%，整次读取 CPU 增加 1.6% 至 6.1%，宿主峰值从 8.22 升至 9.09 MiB。M7 的 1 MiB 堆仿真中，可读输入从 42/48 增至 46/48。[合入证据](evidence/power-strict-e97107c-r01-block256-integrated/report.json) · [候选实测](evidence/power-strict-e97107c-r01-block256-candidate/report.json)

前一份库导出修订 SDK 已通过 18/19 道发行检查，四份归档均通过 SHA-256 回读。该 SDK 的最后一项为两小时长稳。续接时在构建机的 `~/parrot/lang/scheme` 查看 `.env/power-strict-e97107c-r01-exportkit-soak/events.out` 和 `.runtime/library-exports-e97107c-r01/package-release.log`。新的 Reader 制品、两类真机和生产签名按各自任务验收。[发行检查](evidence/power-strict-e97107c-r01-exportkit-gates-18/report.json)

## 当前 SDK 与 Reader 隔离候选

库导出名称修订使用指定 JVM 的 `e97107c` 和 Rust 语言提交 `7fa8617a`。源码 SDK 两次制包的 SHA-256 均为 `84962371fdb92506e87f7e8c295323de020932ba523b995ded938bb8784a4112`。空缓存重建逐名通过 std 3,559 项和 no_std 2,979 项。包外宿主的 41 项检查已通过。远端的 `.runtime/library-exports-e97107c-r01/package-release.log` 记录各发行作业退出结果，`.env/power-strict-e97107c-r01-exportkit-soak/events.out` 记录这份归档的长稳样本。发行检查按收据陆续登记。[SDK 重建](evidence/power-strict-e97107c-r01-exportkit-sdk/report.json) · [包外宿主](evidence/power-strict-e97107c-r01-exportkit-host/report.json)

块注释预读的两个候选分别保存在远端 `.env/reader-block-hint-e97107c-r01` 和 `.env/reader-block-hint-e97107c-r02`。两者均在 std 和 no_std 各通过 57 个 Reader 用例。两颗逻辑 CPU 上的 240 次交错测量使用同一个基线可执行文件。32,768 项块注释向量的峰值内存，基线为 8.22 MiB，256 字节窗口为 9.09 MiB，较大窗口为 8.66 MiB。两种窗口的 Cortex-M7 堆容量已完成仿真核验，256 字节窗口的错误位置、取消行为和源码跨度已与基线逐项比较。[对比记录](evidence/power-strict-e97107c-r01-block-hint-window-comparison/report.json)

## 库导出名的内存恢复

JVM 参考为 `../languages/parrot-scheme-jvm` 的 `e97107c`。普通导出保留一份拼写，重命名时保存独立的公开名。双配置的 20 次名字分配故障全部恢复，同一 VM 重试得到 42。工作区 3,559/2,979 项、4,637 个迁移断言和 493 项规范义务通过，1,380 个程序在 Rust 重放后与已验 JVM 结果一致。新版 SDK 与设备包待下一批制包验收。[源码与证据](evidence/power-strict-e97107c-r01-export-names-integrated/report.json)

## 编译器对库名称和宏捕获名称的处理

当前 JVM 来源仍为 `../languages/parrot-scheme-jvm` 的 `e97107c`。库查询与宏匹配借用输入名称。库声明保留独立名称，分配失败时可用同一 VM 重试。双配置工作区通过 3,558/2,978 项，1,380 个共享程序已用最终 Rust 执行并核对固定 JVM 的结果。设备包及新 SDK 的长期压力测试按下一批次跟踪。 [名称复制与故障恢复](evidence/power-strict-e97107c-r01-identifier-final-candidate/report.json) · [合入记录](evidence/power-strict-e97107c-r01-identifier-final-integrated/report.json)

## 含行注释的宽列表和向量

行注释预读及取消令牌初始化修订在 std 3,558 项、no_std 2,978 项、1,380 个双 VM 程序、4,637 项迁移断言和 493 项规范义务上通过。Cortex-M7 的 1 MiB 堆仿真新增 8 组可读输入。两颗逻辑 CPU 上交错测量 280 次。含注释输入的最长片线程 CPU 中位数变化 -74.3% 至 -27.1%，整次读取 CPU 用时变化 +3.3% 至 +7.2%。无注释对照最长片变化 -12.1% 至 +10.3%。 单片和总耗时来自两颗逻辑 CPU 的交错测量，板上时延仍待实测。 [合批验收](evidence/power-strict-e97107c-r01-linecomments-clean-accepted/report.json) · [逐片计时](evidence/power-strict-e97107c-r01-linecomments-clean-timing/report.json) · [M7 容量](evidence/power-strict-e97107c-r01-linecomments-clean-m7/report.json)

## 0.3.0 源码修订的内存拒绝恢复

JVM 参考为 `../languages/parrot-scheme-jvm` 的 `e97107c`。0.3.0 的字节 Reader 和 VM 提交在源码身份分配失败后返回资源错误。两个入口、两种拒绝方式和两种配置共八次均能重试。std 3,556 项、no_std 2,976 项、1,380 个共享程序、4,637 项迁移断言和 493 项 R6RS 义务通过。[原始反例](evidence/power-strict-e97107c-r01-source-revision-before/report.json) · [合批证据](evidence/power-strict-e97107c-r01-source-revision-accepted/report.json) · [宿主迁移](../SOURCE-SDK.md)

## 谓词遍历与 JVM 专项入口

从 `../languages/parrot-scheme-jvm` 采集的 `e97107c` 包含 602 个文件。专项回放发现 `for-all` 和 `exists` 的条件消息带有内部源码位置。修正后两种谓词、两种列表顺序均与 JVM 相符。谓词遍历修正版在 std 与 no_std 逐名通过 3,555/2,975 项，完整双 VM 差分通过 1,380 个共享程序。4,637 项 JVM 迁移断言和 493 项规范义务均已按修正版复核。该修订的设备与发行证据单列。 [语言验收](evidence/power-strict-e97107c-r01-current-traversal-accepted/report.json) · [专项回放](evidence/power-strict-e97107c-r01-current-probes-accepted/report.json)

## 复数幂的逐位回归

独立指数投影修订通过 216 组逐位对照、1,450 个参考 JVM 方法、4,637 个迁移断言、493 项规范义务和 1,380 个共享程序。保留原版 JVM 的 6 个末位差异。采用已验证的相同 Rust 源码，std/no_std 为 3,554/2,974 项。 [合批证据](evidence/jvm-complex-power-e97107c-r01-strict-accepted/report.json)

## VM 初始化的内存拒绝恢复

取消令牌、VM 创建和默认命令行的内存拒绝通过 12 个子进程验证。标准及核心工作区 3,554/2,974 项、迁移断言 4,637 项、规范义务 493 项及共享程序 1,374 个全部通过。 平台持有原子标志时可调用 Cancellation::try_with_shared_flag，分配失败会返回资源错误。Cancellation::default() 和已传入标志的令牌导出同一标准 Arc 时只增加引用计数。Cancellation::try_new() 首次调用 shared_flag() 时会为标准 Arc 申请内存。 [验收](evidence/jvm-complex-power-e97107c-r01-cancel-storage-accepted/report.json)

## 复数幂极端指数与相位验收

e97107c 的四个复数幂回归从全部失败修复至全部通过。原版和确定性 JVM 各 1,450 个方法、Rust std 3,551 项、no_std 2,972 项、迁移断言 4,637 项、规范义务 493 项和共享程序 1,374 个全部通过。 [合批验收](evidence/jvm-complex-power-e97107c-r01-accepted/report.json)

## 库登记取消、交互重试和宿主参数边界

当前候选对齐外部取消信号、库登记重试和 UTF-8 程序参数上限。std 3,547 项、no_std 2,968 项、迁移断言 4,633 项、规范义务 493 项和共享程序 1,374 个均通过。 [合批验收](evidence/jvm-model-all-4944df6-r01-library-input-accepted/report.json) · [故障复现](evidence/jvm-model-all-4944df6-r01-library-input-before/report.json) · [修复验证](evidence/jvm-model-all-4944df6-r01-library-input-focused/report.json)

## 长端口输入取消与内存申请恢复

长端口输入可在编码及解析中取消。缓冲端口取消或 UTF-8 内存申请失败后可在同一 VM 重读。std 3,541 项、no_std 2,964 项、迁移断言 4,633 项、规范义务 493 项和双 VM 共享程序 1,374 个全部通过。 [合批验收](evidence/jvm-model-all-4944df6-r01-port-cancel-accepted/report.json) · [故障复现](evidence/jvm-model-all-4944df6-r01-port-cancel-before/report.json) · [修复验证](evidence/jvm-model-all-4944df6-r01-port-cancel-fixed/report.json)

## 输入状态检查遇到内存不足时的恢复

Vm::inspect_input 的输入名称分配失败可以返回资源条件并重用同一 VM。两种故障模式在 std、no_std 均通过，完整工作区分别通过 3,537 和 2,960 项。4,633 个迁移断言、493 项规范义务和 1,374 个共享程序均已核验。 [合批验收](evidence/jvm-model-all-4944df6-r01-inspect-name-accepted/report.json) · [故障复现](evidence/jvm-model-all-4944df6-r01-inspect-name-before/report.json) · [修复验证](evidence/jvm-model-all-4944df6-r01-inspect-name-fixed/report.json)

## JVM 0.2.7 与完整附录 A 模型

按指定 JVM 上游 4944df6 的 602 个文件核对语言基线。两版 JVM 各通过 1,446 个 JUnit 方法，Rust 核验 4,633 个迁移断言、493 条规范义务和 1,374 个双 VM 共享程序。官方模型的 338 个源行中，315 个指定终态全部通过 Rust 与 JVM 核对，22 个未指定，1 个发散。 [合批验收](evidence/jvm-model-all-4944df6-r01-accepted/report.json)

## 长 UTF-8 输入的错误位置与取消

长 UTF-8 错误前缀的单次编码验证上限从 262,144 降为 4,096 字节。工作区两种配置分别通过 3,537 和 2,960 项，另有 4,633 个迁移断言、493 条规范义务、1,374 个双 VM 共享程序及 32 个 Cortex-M7 仿真场景通过。 [合批验收](evidence/jvm-log-f9c4ca8-r01-utf8-prefix-accepted/report.json) · [原始窗口测量](evidence/jvm-log-f9c4ca8-r01-utf8-prefix-before/report.json) · [Cortex-M7 字节输入与回收](evidence/jvm-log-f9c4ca8-r01-utf8-prefix-m7-checked/report.json)

## 语言错误消息的内存恢复

错误正文的内存拒绝恢复通过 std 和 no_std 各 24 个故障子场景。两种配置的 MIR 均未发现语言核心直接调用旧的错误构造器。完整工作区 3,535 与 2,958 项、4,633 个迁移断言、493 项规范义务、1,374 个共享程序及 Cortex-M7 仿真 29 项均通过。 [合批验收](evidence/jvm-log-f9c4ca8-r01-clean-text-accepted/report.json) · [原始故障](evidence/jvm-log-f9c4ca8-r01-diagnostic-text-before/report.json) · [Clippy 复验](evidence/jvm-log-f9c4ca8-r01-diagnostic-clippy-retested/report.json)

## 宿主类型令牌与引用恢复

宿主引用修订在 std 与 no_std 各通过 12 个内存拒绝场景。同一源码通过工作区 3,533 与 2,956 项、4,633 个迁移断言、493 项 R6RS 义务、1,374 个共享程序及 Cortex-M7 仿真 29 项。 [合批验收](evidence/jvm-log-f9c4ca8-r01-hostref-accepted/report.json) · [原始故障](evidence/jvm-log-f9c4ca8-r01-hostref-type-before/report.json) · [恢复验证](evidence/jvm-log-f9c4ca8-r01-hostref-recovery/report.json)

## 嵌套列表组成的宽向量

嵌套向量预读修订通过 std 3,532 项、no_std 2,955 项、4,633 个迁移断言、493 项 R6RS 义务和 1,374 个共享程序。1 MiB Cortex-M7 仿真 20 组输入的容量与回收复验一致。32,768 项嵌套向量消除了五次大块扩容，两个 CPU 上最长片 CPU 用时中位数均降低。平坦字符串的部分样本用时增加，主机时延和仿真容量分别记录。 [合批验收](evidence/jvm-log-f9c4ca8-r01-nested-window-accepted/report.json) · [逐片线程计时](evidence/jvm-log-f9c4ca8-r01-nested-window-thread-clock/report.json) · [仿真内存复验](evidence/jvm-log-f9c4ca8-r01-nested-window-m7/report.json)

## 宿主入口来源名的内存恢复

同一候选合并修复库注册、VM 提交、主程序检查与库检查的来源名。四个入口的定向故障测试和双配置工作区均已通过，std 3,531 项、无默认特性 2,954 项，另有 1,374 个共享程序、4,633 个迁移断言及 493 项规范义务通过。 Cortex-M7 仿真通过同源码的 29 项固件检查。[同源码验收](evidence/jvm-log-f9c4ca8-r01-names-accepted/report.json) · [仿真固件](evidence/jvm-log-f9c4ca8-r01-names-m7/report.json)

## f9c4ca8 的语言基线

f9c4ca8 的两个新断言与既有断言一起迁移验证，共 1,446 个 JVM 方法和 4,633 个 Rust 断言。双配置 3,529 与 2,952 项、1,374 个共享程序、493 项 R6RS 义务、四组模型、156 个换底位型对照及 Cortex-M7 定向仿真均通过。 [验收原件](evidence/jvm-log-f9c4ca8-r01-accepted/report.json)

## 81b58b4 的语言基线

599 份文件已核对。两个 JVM 版本各通过 1,444 个方法。Rust 的 4,631 项迁移断言和 493 条规范义务均有当前快照证据。四组模型共执行 276 项，按源行去重为 249 项，Rust 与 JVM 输出全部一致。1,372 个共享程序使用 5d2845d 的实际记录，已核对两种 JVM 全部 JAR 条目、语言源码和差分输入。[远端验收](evidence/jvm-model-81b58b4-r01-accepted/report.json)

## 来源元数据的分配恢复

四处来源存储在两种配置的 16 次真实分配拒绝后恢复。std 3,527 项、no_std 2,950 项、迁移断言 4,631 项、差分程序 1,372 项、R6RS 义务 493 项与五组 M7 仿真通过。 [远端验收](evidence/jvm-model-5d2845d-r01-source-metadata-verified/report.json)

## 5d2845d 的语言基线

5d2845d 的 598 个文件与已测工作区快照逐字节一致。两种 JVM 各通过 1,444 个方法。正式提交重验 4,631 条迁移断言及 493 条规范义务。Rust 与 JVM 的三组模型共 236 个可判定结果一致，另有 2 个未规定终态。1,372 项共享程序沿用前一批执行，已核对程序输入、全部 JVM JAR 条目和 Rust 源码。[远端验收](evidence/jvm-model-5d2845d-r01-accepted/report.json)

## e1548c3 的语言验收

e1548c3 的 597 个源码文件与检测制品已绑定。std 3,526 项、no_std 2,949 项、4,631 条迁移断言、1,372 个共享程序、493 条标准义务、212 个模型输入、五组 M7 仿真及 JVM SDK 的三个升级回退阶段均已通过。 官方模型第 434 行在 Chez 返回过程，Rust 和 JVM 均得到模型预期的 assertion。[合批证据](evidence/jvm-model-e1548c3-r01-certified/report.json)

## 宏输出复制和编译输入的分片预检

宏输出标识符在分配失败时保留原绑定。编译器在登记轮次前按宿主步数预检输入，4,096 项向量可中途取消并重试。合批源码的内存拒绝 176/176 项、std 3,524 项、no_std 2,947 项、迁移断言 4,614 项、差分 1,372 项、R6RS 义务 493 项及五组 Cortex-M7 仿真通过。 [验收原件](evidence/jvm-library-phases-worktree-r01-input-preflight-verified-source/report.json)

## 宏卫生标记的内存不足恢复

卫生标记在发布编号前准备三个表节点。在双配置的 140 次实际内存拒绝后，同一编译器均成功重试。工作区 std 3,523 项、no_std 2,946 项、迁移断言 4,614 项、跨 VM 差分 1,372 项、R6RS 义务 493 项及五组 Cortex-M7 仿真通过。 [验收原件](evidence/jvm-library-phases-worktree-r01-mark-nodes-verified-source/report.json)

## 分片验证与字节码安装

字节码验证和安装支持在提交所属线程按步轮询。取消或主动释放可以撤回已写入的代码槽和库入口。双配置 3,523 / 2,946 项逐名通过，迁移断言 4,614 项、跨 VM 程序 1,372 项、标准义务 493 条、五组 M7 仿真及最低 Rust 版本验收通过。4,096 项 begin 的最长轮询中位值从 0.954 变为 0.609 ms。 [验收原件](evidence/jvm-library-phases-worktree-r01-install-sliced-verified-source/report.json)

## 在宿主线程分片编译

新提交接口支持在所属线程分片读取、编译输入遍历、顶层 body 展开和代码生成。双配置 3,520 / 2,943 项逐名通过，迁移断言 4,614 项、共享程序 1,372 项、规范义务 493 条、M7 五组会话及最低 Rust 版本检查通过。主机上 4,096 个宏调用的同步 / 分片最长轮询中位值为 13.400 / 2.211 ms。 `Submission::start_cooperatively` 接收每轮步骤数，允许宿主按需轮询或释放 future。独立程序会在中途释放时关闭展开阶段占用的端口，交互会话可继续使用。整段同步启动继续使用 `Submission::start`。单个宏转换、嵌套表达式、字节码验证和安装仍有同步区段。[远端验收](evidence/jvm-library-phases-worktree-r01-compiler-body-fixed-verified-source/report.json)

## VM 执行身份与异步宿主等待

旧执行身份或已退役 token 仍由宿主持有时，VM 为新提交申请独立代号。申请失败会返回资源错误，宿主可在同一 VM 重试。独占代号在下一次提交中可复用，实测少一次堆申请。注册异步等待时，身份、槽容量和关闭回调的申请失败均可在原回调内重试。10 个故障组合、双配置 3,517 / 2,941 项、4,614 项迁移断言、1,372 个共享程序和 5 个 M7 仿真会话已通过。[远端验收](evidence/jvm-library-phases-worktree-r01-execution-wait-verified-source/report.json)

## 编译器宏槽和库表的内存恢复

共享宏槽、转换器及库表使用可失败的分配接口。在 std 与 no_std 下，分别测试首次建表、共享表写入、局部与递归宏、枚举、Scheme 库及原生库。48 个分配拒绝组合均可在原 VM 重试。库场景的首次探针准备失败和补测原件可分别查阅。工作区 3,514 / 2,941 项、迁移断言 4,614 项、共享程序 1,372 项均通过。1 MiB 堆的 Cortex-M7 仿真通过五种宏与库会话，销毁后的活跃堆均为零。[远端验收](evidence/jvm-library-phases-worktree-r01-compiler-shared-verified-source/report.json)

## 已计数序列的分片搬移

文本 Reader 支持跨 256 字节扫描边界的转义字符串。宽序列预留成功后每步搬移至多八个元素和关联位置。远端主机对 四类向量共 240 次交错试验中，32,768 项转义字符串向量的最长分片中位数由 103.56 降至 48.50 微秒，嵌套向量为 56.29 对 59.28 微秒。1 MiB 的 Cortex-M7 仿真堆新增 6 组可读输入。双配置中三处申请的单次与持续拒绝全部完成原 VM 重试。std 3,514 项、no_std 2,941 项、迁移断言 4,614 项及共享程序 1,372 项通过。[远端验收](evidence/jvm-library-phases-worktree-r01-reader-counted-verified-source/report.json)

## 6cfad4a 的语言验收

唯一上游为 `../languages/parrot-scheme-jvm`。std 与 no_std 分别通过 3,511 和 2,938 项测试，迁移断言 4,614 项、差分程序 1,372 个均通过。两个语法转换在内存申请被拒后保留原绑定，可在原 VM 重试。Cortex-M7 仿真同样通过，两组执行均在销毁 VM 后释放全部堆分配。[验收记录](evidence/jvm-library-phases-worktree-r01-certified/report.json)

## 当前 JVM ac0d489

唯一 JVM 上游为 `../languages/parrot-scheme-jvm`。已冻结 588 个文件，归档 SHA-256 为 `fdc0960ebee723bad2530515678b833266d1b9754c898ad5a5603b3173518190`。本次文档更新与宽序列 Reader 的语言验收已逐项关联。[正式来源](evidence/jvm-verification-ac0d489-r01-source/report.json)

## 宽列表与向量的读取

文本 Reader 装配每个元素时最多向前扫描 256 字节。在固定 1 MiB 的 Cortex-M7 仿真堆上，4,097 和 8,193 项列表与向量均可读完，释放后活跃堆归零。流式输入继续按需取字符。原有分片和装配失败回收用例通过。std 3,509 项、no_std 2,936 项、迁移断言 4,614 项、共享程序 1,372 项通过。[远端验收](evidence/jvm-overview-b147fad-r01-reader-interleaved-verified-source/report.json)

## 当前 JVM b147fad

使用 `../languages/parrot-scheme-jvm`，冻结归档 SHA-256 为 `f08b4adce34c1141467ecebb015f78c4803d1a740b82f661006d5d71ba82a9c4`，共 588 个文件。新增的普通宿主示例在同线程运行两个引擎，又让 8 个工作线程在各自引擎里同时进入本地回调。Java、Rust 的 Scheme 值、标准输出、每线程相对文件和取消行为一致。Rust 的错误线程访问另经两个编译失败用例核验。[当前基线](evidence/jvm-overview-b147fad-r01-source/report.json)

宽序列预留原型在 Cortex-M7 的固定 1 MiB 堆上完成 32 组验证。4,097 项和 8,193 项的列表和向量由资源错误变为成功，退出后活跃堆归零。原型仍在隔离候选中。[小堆结果](evidence/jvm-release-025-7efc097-r01-reader-capacity-m7/report.json)

## 2026-12-09 · JVM 8968ea3

从 Rust 仓库根目录解析 `../languages/parrot-scheme-jvm`。本批工作树与 JVM 的 `main` 提交 `8968ea38434bd50e84cfef4965bc55618976a1d6` 一致。已逐个核对 586 个文件的内容和模式，快照归档 SHA-256 为 `a6d2ea14378db3987c47e38caad13baccfad533ba214c706beba1f4f9361a6c8`。[来源配置](../../compat/current-jvm-source.json) · [审查清单](../JVM-FILE-REVIEW.md)

**宏展开历史修订**修复了读取错误来源时的宿主中止。32 层宏在两种配置、两种拒绝分配模式下共接受 84 次故障注入。恢复分配后，读到的事件身份和顺序与原错误一致，同一 VM 可以继续求值。远端的 std 3,506 项、no_std 2,933 项、1,372 个共享程序、4,614 项迁移断言和 Cortex-M7 内部堆仿真 30 项均通过。指定 JVM 目录的 586 个文件已重新采集，归档和清单的 SHA-256 与来源配置相符。[原始失败](evidence/jvm-reader-lexical-8968ea3-r01-expansion-trace-baseline/report.json) · [七份验收报告](evidence/jvm-reader-lexical-8968ea3-r01-expansion-trace-verified-source/report.json)

**过程断点修订**修复了两种可复现差异。300 个别名指向同一过程时，Rust 按注册顺序命中断点。通过重命名导入该过程时，另一个别名发起的调用也能触发断点。两种程序都在恢复后返回 42。5 个 Rust 文件有变更，381 个源码摘要绑定七份远端报告。std 通过 3,504 项，no_std 通过 2,932 项，1,372 个共享程序与 JVM 一致，4,614 项迁移断言通过。调试器专项通过 51 项，内部堆 Cortex-M7 仿真通过 29 项。原始失败、修复后的用例和源码清单可分别追溯。[旧版失败](evidence/jvm-reader-lexical-8968ea3-r01-debug-alias-baseline/report.json) · [同源码验收](evidence/jvm-reader-lexical-8968ea3-r01-debug-storage-verified-source/report.json)

**临时标识符修订**涉及 12 个 Rust 文件。在指定远端用同一份源码运行，std 3,499 项、no_std 2,931 项、共享程序 1,372 项、迁移断言 4,614 项、分配拒绝 112 项及 M7 仿真 34 项均已通过。规范索引关联 748 个声明、473 条义务和 1,204 个 Rust 测试入口。七份原始报告和 381 个源码摘要已绑定至同一保存记录。[源码与证据](evidence/jvm-reader-lexical-8968ea3-r01-temporary-storage-verified-source/report.json) · [规范索引](../reference/r6rs-current-index.json)

**复制分配审查**在上一版已制包的 SDK 上，对两种配置各测 34 个样本。标量规则复制在 std 实测申请两次，共 592 字节。每种配置新归类 26 个调用位置，尚有 std 63、no_std 68 个位置待分类。已测量分配的位置还需分别验证调用时的拒绝与恢复。[审查记录](evidence/jvm-reader-lexical-8968ea3-r01-clone-rules-and-cursors/report.json)

调试器、来源对象与求值结果又在两种配置各完成 26 项复制探针，各归类 11 个调用位置。该 SDK 的待分类数现为 std 52、no_std 57。临时标识符修订的 381 个源码摘要已与指定远端构建根目录逐项核对。[复制清单](evidence/jvm-reader-lexical-8968ea3-r01-clone-debug-and-source/report.json) · [构建目录保存点](evidence/jvm-reader-lexical-8968ea3-r01-temporary-storage-promoted/report.json)

**续接顺序**

1. 检查指定 JVM 工作树、提交和已冻结清单。变化时先生成新快照并记录增删，再按差异选择专项。
2. 逐项核对上一版判环修复的发行归档。查看 `T06-04.649` 的最新记录，使用对应源码的 ARM、M7、摘要和两小时长稳结果。[总任务清单](../TASKS.md)
3. 宏展开历史修订的远端源码在 `.env/expansion-trace-8968ea3-r01`，双配置、JVM 差分和 Cortex-M7 仿真报告在 `.runtime/expansion-trace-8968ea3-r01`。发行验收按源码摘要跟踪。
4. 继续核验长循环的可暂停性及低内存失败恢复。MCU、RK3576 真机、板上性能及生产签名分别等待设备和发布方材料。[执行计划](../EXECUTION-PLAN.md)
