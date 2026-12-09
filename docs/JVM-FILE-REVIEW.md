# JVM 实现文件逐项审查

## 当前 JVM 对标目录

Rust 从 `../languages/parrot-scheme-jvm` 采集源码，VM 实现在该仓库的 `core/src/main/java/parrot/lang/scheme/` 下。对提交 `e97107c7` 重新采集后，远端使用公开仓库的来源配置解包，逐项核对了 602 个文件的内容和可执行位。此次归档与迁移断言、R6RS 和发行验收引用的归档具有相同的 SHA-256。[来源配置](../compat/current-jvm-source.json) · [逐文件复核记录](progress/evidence/power-strict-e97107c-r01-designated-language-source-confirmed/report.json)

## 复数幂的确定性指数投影

独立指数投影修订通过 216 组逐位对照、1,450 个参考 JVM 方法、4,637 个迁移断言、493 项规范义务和 1,380 个共享程序。保留原版 JVM 的 6 个末位差异。采用已验证的相同 Rust 源码，std/no_std 为 3,554/2,974 项。 [合批证据](progress/evidence/jvm-complex-power-e97107c-r01-strict-accepted/report.json)

## e97107c 的语言与测试复核

e97107c 的四个复数幂回归从全部失败修复至全部通过。原版和确定性 JVM 各 1,450 个方法、Rust std 3,551 项、no_std 2,972 项、迁移断言 4,637 项、规范义务 493 项和共享程序 1,374 个全部通过。 [合批验收](progress/evidence/jvm-complex-power-e97107c-r01-accepted/report.json)

## 4944df6 的语言与 SDK 复核

按指定 JVM 上游 4944df6 的 602 个文件核对语言基线。两版 JVM 各通过 1,446 个 JUnit 方法，Rust 核验 4,633 个迁移断言、493 条规范义务和 1,374 个双 VM 共享程序。官方模型的 338 个源行中，315 个指定终态全部通过 Rust 与 JVM 核对，22 个未指定，1 个发散。 [合批验收](progress/evidence/jvm-model-all-4944df6-r01-accepted/report.json)

## f9c4ca8 的复数换底对数

f9c4ca8 的两个新断言与既有断言一起迁移验证，共 1,446 个 JVM 方法和 4,633 个 Rust 断言。双配置 3,529 与 2,952 项、1,374 个共享程序、493 项 R6RS 义务、四组模型、156 个换底位型对照及 Cortex-M7 定向仿真均通过。 [验收原件](progress/evidence/jvm-log-f9c4ca8-r01-accepted/report.json)

## 81b58b4 的异常处理模型

599 份文件已核对。两个 JVM 版本各通过 1,444 个方法。Rust 的 4,631 项迁移断言和 493 条规范义务均有当前快照证据。四组模型共执行 276 项，按源行去重为 249 项，Rust 与 JVM 输出全部一致。1,372 个共享程序使用 5d2845d 的实际记录，已核对两种 JVM 全部 JAR 条目、语言源码和差分输入。[远端验收](progress/evidence/jvm-model-81b58b4-r01-accepted/report.json)

## 5d2845d 的递归绑定模型

5d2845d 的 598 个文件与已测工作区快照逐字节一致。两种 JVM 各通过 1,444 个方法。正式提交重验 4,631 条迁移断言及 493 条规范义务。Rust 与 JVM 的三组模型共 236 个可判定结果一致，另有 2 个未规定终态。1,372 项共享程序沿用前一批执行，已核对程序输入、全部 JVM JAR 条目和 Rust 源码。[远端验收](progress/evidence/jvm-model-5d2845d-r01-accepted/report.json)

## e1548c3 的 Reader、模型与 SDK

从指定 JVM 工作区冻结 597 个文件，相对 6cfad4a 修改 12 个、新增 2 个、删除 0 个。Reader 报告首个被拒绝的 Unicode 标量及其字节和行列。原版与确定性 JVM 各通过 1,444 个方法。同一个 Java 客户端通过 0.2.5、0.2.6 和回退的三个阶段。[逐文件变化](progress/evidence/jvm-model-e1548c3-r01-snapshot/report.json) · [SDK 验收](progress/evidence/jvm-model-e1548c3-r01-sdk-upgrade-replay/report.json)

## 6cfad4a 的六库示例

从指定 JVM 工作区采集 595 个文件。与 ac0d489 比较，示例文档和驱动有修改，新增六个 Scheme 库与一个主程序。两个 CLI 的 13 个示例场景逐字节相同。六库场景验证运行期导入、展开期宏、私有绑定及调用者作用域。[逐文件审查](progress/evidence/jvm-library-phases-worktree-r01-review/report.json) · [运行记录](progress/evidence/jvm-library-phases-worktree-r01-examples/report.json)

## ac0d489 发行验收说明

逐文件核对全部 588 个文件。README.md 和 docs/VERIFICATION.md 增补 0.2.5 的独立验证结果及标签与主线的义务数量，其余 586 个文件摘要一致。该版本的 JVM 原版与确定性参考各通过 1,442 项测试。[文件差异](progress/evidence/jvm-verification-ac0d489-r01-review/report.json) · [测试原件](progress/evidence/jvm-verification-ac0d489-r01-junit-pair/report.json)

## b147fad 与 0.2.5 发行

从 8968ea3 到 7efc097，10 个文件更新了正式版本、启动器和离线校验清单。远端离线重建的两个 JAR 和 SDK ZIP 与发布包逐字节一致。从 7efc097 到 b147fad，新增独立多实例 Java 示例与 20 条第一章义务，更新 SDK 说明。共 588 个文件，删除 0 个。[离线复建](progress/evidence/jvm-release-025-7efc097-r01-distribution/report.json) · [源码审查](progress/evidence/jvm-overview-b147fad-r01-review/report.json) · [多实例对照](progress/evidence/jvm-overview-b147fad-r01-embedded-isolation/report.json)

## 8968ea3 词法和程序入口

相对 30f0904 核对全部 586 个文件及模式。新增逐标量 Reader 探针，更新 6 份规范义务、2 份核验工具和 1 份验证说明。Rust 使用相同官方数据逐标量检查四类规则，在 ASCII 和 Unicode 属性变化两侧实际解析源码，覆盖 6,366 个边界标量。[逐文件复核](progress/evidence/jvm-reader-lexical-8968ea3-r01-review/report.json) · [Rust 迁移](progress/evidence/jvm-reader-lexical-8968ea3-r01-rust-ucd/report.json)

## 虚轴原点的算术和读写

快照 1c99966 含 585 个文件。Rust 在正负非精确零与精确零组成的虚轴原点保留方向，双参数 atan 与 angle 采用相同的象限规则。二、八、十和十六进制的 number->string 均可往返。原版 JVM 和确定性修正版各通过 1,442 项。Rust 两种配置各通过 3,495 和 2,927 项，迁移断言通过 4,614 项。Chez 在虚轴原点程序上输出不同，见逐项原件。[算术对照](progress/evidence/jvm-signed-origins-1c99966-r01-arithmetic/report.json) · [迁移断言](progress/evidence/jvm-signed-origins-1c99966-r01-migration/report.json)

## 基础表达式与精确角度恢复点

快照 5fc2a22 含 584 个文件。条件语法在未调用的过程体中也要求 cond 和 case 各有至少一个子句。带合法子句的 case 继续要求键返回单个值。原版和确定性 JVM 各通过 1,440 个方法。Rust 工作区分别通过 3,491 和 2,924 项，4,611 个迁移断言逐项核对。5 个基础表达式程序同样纳入 CLI 测试。[完整程序](progress/evidence/jvm-base-forms-5fc2a22-r01-forms/report.json) · [迁移断言](progress/evidence/jvm-base-forms-5fc2a22-r01-migration/report.json)

## 2026-12-08 超大精确角度

快照 625bafa 含 583 个文件。Rust 对超出内置表的精确角用 Chudnovsky 级数的相邻部分和确定 π/2 的上下界，约去分母中的二进制公因子。极点两侧、工作预算拒绝后的 VM 重用以及取消均有执行记录。双 JVM 各通过 1,437 个方法，Rust 双配置工作区分别通过 3,483 和 2,917 项。4,605 个迁移断言逐项核对。[专项验收](progress/evidence/jvm-wide-angle-625bafa-r01-angle-focus/report.json) · [共享程序](progress/evidence/jvm-wide-angle-625bafa-r01-final-differential/report.json)

## 2026-12-08 宽精确数与宿主预算

基线 c19aecc 的完整快照含 581 个文件。两个 JVM 各通过 1,433 个 JUnit 方法。Rust 工作区默认配置通过 3,479 项，无默认特性通过 2,913 项。两端重放 1,364 个共享程序并核验 4,596 项迁移断言。数值塔另以 Chez 核对 7 个程序。[迁移原件](progress/evidence/jvm-exact-range-c19aecc-r01-migration/report.json) · [共享程序](progress/evidence/jvm-exact-range-c19aecc-r01-final-differential/report.json)

## 2026-12-08 逐个执行 R6RS 标准库导出过程

指定 JVM 上游的提交 `754b2132` 包含 578 个文件。与前版比较，新增调用用例和运行工具，更新验证文档。按原版 JVM、确定性 JVM、冻结 Chez 和 Rust 分别执行 264 个程序。每端都通过 614 个过程对应的 3,801 个标准调用和 6 个异常退出检查。[上游清单](progress/evidence/jvm-procedure-calls-754b213-r01-call-inventory/report.json) · [四端实测](progress/evidence/jvm-procedure-calls-754b213-r01-calls-four-runtimes/report.json)

三个原生 Cargo 用例覆盖普通导入、前缀导入及显式环境中的 eval。每组都在独立目录中用真实 CLI 执行，运行前核对上游程序源码摘要，运行后检查输出、错误流和退出状态。[迁移证据](progress/evidence/jvm-procedure-calls-754b213-r01-native-rust-calls/report.json)

宿主调试器在源行断点与过程断点的注册过程中可以报告名称或列表的分配失败。两种配置均验证已有条目、编号和同一调试器重试。[故障恢复](progress/evidence/jvm-procedure-calls-754b213-r01-breakpoint-registration/report.json) · [完整源码验收](progress/evidence/jvm-procedure-calls-754b213-r01-source/report.json)

## 2026-12-08 核对附录 D 的惰性流

从唯一上游 `../languages/parrot-scheme-jvm` 采集 `3304fc5a`。与发行验收使用的 `222a6579` 比较，576 个文件中只有规范审计脚本改了一行。新版用基础库的点对和零参数过程解释流的求值。远端用原版与确定性 JVM 已通过的 1,430 个方法的 XML 原件分别重跑审计。两份结果各覆盖 748 个声明和 433 项义务，逐节比较仅附录 D 的说明发生变化。

上游提供的振荡器示例以及重复求同一流尾部的用例分别经原版 JVM、确定性 JVM 和归档对应的 Rust CLI 运行。六次输出逐字节核对通过。第二个用例中，创建流时导数调用次数为 0，第一次求尾后为 4，再求同一尾部后为 8。[附录 D 验收](progress/evidence/jvm-appendixd-3304fc5-r01-appendix-review/report.json)


哈希表的 `hashtable-keys` 和 `hashtable-entries` 现在能向宿主返回结果列的分配错误。远端用 37 个条目分别注入单次和持续失败，旧实现 8 次均中止进程。修正版在两种配置下通过全部 16 次验证，覆盖原表内容、返回向量隔离、垃圾回收和同一 VM 重试。[专项故障注入](progress/evidence/jvm-appendixd-3304fc5-r01-hashtable-enumeration/report.json)

同一份源码在默认配置通过 3,469 项，无默认特性配置通过 2,907 项。当前 JVM 的两个版本各通过 1,430 个方法，另核对 4,591 个迁移断言、1,357 个共享程序和 433 项规范义务。[源码验收](progress/evidence/jvm-appendixd-3304fc5-r01-source/report.json)

## 2026-12-08 基本语法和宏结果的不可变性

指定上游的提交 `222a6579eae6fb56e56ef05d71f2d691e725dbe4` 包含 576 个文件。相对上一快照新增 3 个文件、修改 10 个文件。39034ce 的规范审计保留了一个已被逐条证据取代的旧条目，修订版移除该条目。Rust 工作区测试复用了同源码的原始执行报告，原版和确定性 JVM、迁移、标准审计与双 VM 差分按当前快照重新核对。宏输出的字符串和字节向量在常量化时与宏持有的可变对象脱离。新迁移的 6 个 Java 断言还覆盖变量位置、调用顺序、基本形式、字面量和错误类型，11 个共享程序在两端逐项回放。[上游审查](progress/evidence/jvm-primitive-review-222a657-r01-review/report.json) · [迁移报告](progress/evidence/jvm-primitive-review-222a657-r01-migration/report.json)

文件系统调用在准备 UTF-8 文件名和条件消息时可以报告资源不足。两种配置各通过四种分配故障情形，核对驱动调用次数、条件字段、赋值的原子性及同一 VM 的后续求值。[故障注入](progress/evidence/jvm-primitive-review-222a657-r01-lookup-recovery/report.json)

远端默认配置通过 3,468 项，无默认特性通过 2,906 项，4,591 个迁移断言、1,357 个共享程序和 433 项规范义务均有对应报告。[双 VM 差分](progress/evidence/jvm-primitive-review-222a657-r01-final-differential/report.json) · [源码验收](progress/evidence/jvm-primitive-review-222a657-r01-source/report.json)


## 2026-12-08 eval 展开保留原语法条件

从指定上游 `../languages/parrot-scheme-jvm` 采集提交 `2cc8f37f76720de4864625bc2d2d6204db3fdc1b`。对比前一快照，573 个文件中有 14 个更新。两种 JVM 各通过 1,424 个方法。上游现在让宏主动抛出的语法条件穿过 eval 边界，Rust 原实现已经保留 who、message、宏调用与出错的标识符。新迁移的断言还验证处理器返回后能够复用同一个环境。[来源审查](progress/evidence/jvm-eval-condition-2cc8f37-r01-review/report.json) · [迁移报告](progress/evidence/jvm-eval-condition-2cc8f37-r01-migration/report.json)

同批修订文件端口。写操作直接借用请求的字节范围，读操作暂存请求范围，驱动成功后只提交其报告的字节数。两种配置均经过短读、意外计数、驱动错误和内存不足的回归，并实际在同一 VM 重试。[故障验证](progress/evidence/jvm-syntax-suffix-0b2b0af-r02-file-slice-recovery/report.json)

默认工作区 3,461 项、无默认特性 2,899 项，4,585 个迁移断言、1,346 个共享程序及 420 项规范义务全部通过。[源码验收](progress/evidence/jvm-eval-condition-2cc8f37-r01-source/report.json)


## 2026-12-08 语法模板的常量列表尾部

从指定上游 `../languages/parrot-scheme-jvm` 采集提交 `0b2b0af7388cf98111e877b96068fd4a237cc532` 的 573 个文件。相对 `b75462f`，12 个文件改动集中在语法模板、上游测试、规范义务和发行版本。原版、确定性参考各通过 1,423 个方法。首次后台执行的 REPL 中断测试暴露了继承忽略 SIGINT 的影响，使用默认信号处理后复验通过。[来源审查](progress/evidence/jvm-syntax-suffix-0b2b0af-r02-review/report.json) · [原版](progress/evidence/jvm-syntax-suffix-0b2b0af-r02-original/report.json)

混合语法列表把最长的常量尾部按定义处上下文包装。展开时，捕获的普通列表和点尾保留身份，空列表以及向量沿用各自的语义。首轮实现通过四个新断言，但旧的绑定身份和应用用例暴露了宏结果转换的问题。修订后，编译器先转换有词法上下文的尾部，再接合列表。38 项定向回归覆盖了新旧行为。[定向复验](progress/evidence/jvm-syntax-suffix-0b2b0af-r02-focus/report.json)

远端默认配置逐名通过 3,457 项，无默认特性通过 2,895 项。4,584 个迁移断言、1,345 个共享程序和 414 项规范义务通过。[迁移断言](progress/evidence/jvm-syntax-suffix-0b2b0af-r02-migration/report.json) · [软件验收](progress/evidence/jvm-syntax-suffix-0b2b0af-r02-source/report.json)

## 2026-12-08 归档文件端口与组合库导出

从唯一上游 `../languages/parrot-scheme-jvm` 采集提交 `b75462f55c5cfbae6f48ed6eaa11a8be6c137175` 的 573 个文件。相对正式基线 `28602cd`，15 个文件有变更，生产 Java 改动集中在 `FilePorts.java`。原版与确定性参考各通过 1,421 个 JUnit 方法。[逐文件审查](progress/evidence/jvm-archive-b75462f-r01-review/report.json)

专项用例使用独立 ZIP 文件验证展开期读取、运行期写入、eval 与缺失文件名，并复核输出与双向端口的局部写入。两个端口都将 `file` 改为 `fAle`，关闭归档后由 Python 标准库重新打开并逐字节读取。Rust 还验证了组合库在运行与展开阶段导出的绑定身份、21 个组成库的并集及 4 个排除名。首轮无默认特性构建暴露了测试对 std 宿主入口的依赖，改用 Vm 后两个配置分别通过 6/6 和 5/5 项专项。[原始失败](progress/evidence/jvm-archive-b75462f-r01-portability-failure/report.json) · [复验](progress/evidence/jvm-archive-b75462f-r01-focus/report.json)

远端默认配置逐名通过 3,453 项，无默认特性通过 2,891 项。4,580 个迁移断言、1,344 个共享程序和 412 项规范义务均通过。[迁移](progress/evidence/jvm-archive-b75462f-r01-migration/report.json) · [软件验收](progress/evidence/jvm-archive-b75462f-r01-source/report.json)

## 2026-12-08 记录实例身份与固定宽度字节序

从指定目录 `../languages/parrot-scheme-jvm` 采集提交 `28602cd1829da8b610adddf04298bf1c6c122377` 的 573 个文件。相对 `05952c0`，变更涉及记录测试、中文语言手册、两份规范义务清单及验证脚本。全部生产 Java 文件的摘要相同。原版与确定性 JVM 各通过 1,418 个 JUnit 方法。[逐文件审查](progress/evidence/jvm-record-identity-28602cd-r01-review/report.json)

继承可变字段时，分别构造的两个实例各有独立存储。同一实例的别名可以观察到修改。对于不可变记录，比较还要考虑记录类型和对应字段是否等价。新增的 Rust 测试保留了这两份 Scheme 输入及上游允许的返回值。新索引增加两项记录义务和三项字节序义务。[迁移断言](progress/evidence/jvm-record-identity-28602cd-r01-migration/report.json) · [规范索引](progress/evidence/jvm-record-identity-28602cd-r01-index/report.json)

本次默认配置逐名通过 3,447 项，无默认特性逐名通过 2,886 项。4,569 个迁移断言、1,344 个共享程序和 409 项规范义务均已完成远端复验。[软件验收](progress/evidence/jvm-record-identity-28602cd-r01-source/report.json)

## 2026-12-08 记录类型修订版 0.2.5-rc.1

指定上游 `../languages/parrot-scheme-jvm` 的提交 `05952c02ffa4699ff260bf6d57a3b3586f92fcea` 含 573 个文件。与 `773bb52` 相比有 12 个文件修改，文件清单和权限相同。运行时、JUnit 用例和共享程序的改动均涉及非生成式记录 UID 的容量限制。[逐文件审查](progress/evidence/jvm-record-05952c0-r01-review/report.json)

一个会话可以登记 4,096 个非生成式记录 UID。登记满后，使用新的 UID 会引发 `&implementation-restriction`。重复使用兼容的 UID 返回同一描述符。传入 `#f` 仍可创建具有独立身份的新类型，局部 `define-record-type` 也可继续构造和读取记录。上游原版和确定性 JVM 各通过 1,416 个 JUnit 方法。[原版](progress/evidence/jvm-record-05952c0-r01-original/report.json) · [确定性参考](progress/evidence/jvm-record-05952c0-r01-reference/report.json)

Rust 默认配置逐名通过 3,444 项，无默认特性逐名通过 2,883 项。来自上游的 4,567 个断言全部迁移，1,344 个共享程序在两个 VM 上逐项比对通过。重新生成的规范索引覆盖 748 个声明和 404 项义务。[迁移断言](progress/evidence/jvm-record-05952c0-r01-migration/report.json) · [共享程序](progress/evidence/jvm-record-05952c0-r01-final-differential/report.json) · [规范索引](progress/evidence/jvm-record-05952c0-r01-index/report.json)

## 2026-12-08 正式版 0.2.4

Rust 从 `../languages/parrot-scheme-jvm` 采集工作树提交 `773bb52878d372200dbef8c5f25378e8a992cdb2`。标签 `v0.2.4` 对应 `d55920c`，随后的提交更新了源码接入说明和复建清单。工作树和远端归档的 573 个文件逐项匹配。与 `10a338d` 比较，9 个版本、启动器及文档文件有变化，语言实现、测试源码及 Scheme 语料的内容和权限一致。[逐文件审查](progress/evidence/jvm-release-024-773bb52-r02-review/report.json)

原版与确定性参考各通过 1,415 个 JUnit 方法。两种构建均通过正式版启动器按默认 JAR 名称执行 `examples/tail-sum-display.ss`，结果为 `5000050000`。首次后台运行的两份失败报告保留在进度页。在同一原版 CLI 上先使用默认 SIGINT 处理，再忽略信号，再恢复默认处理，REPL 中断测试依次通过、失败、通过。[原版](progress/evidence/jvm-release-024-773bb52-r02-original/report.json) · [确定性参考](progress/evidence/jvm-release-024-773bb52-r02-reference/report.json) · [首次失败](progress/evidence/jvm-release-024-773bb52-r02-first-original/report.json)

远端按内容核对同一份 Rust 源码的两套工作区日志，默认配置 3,443 项，无默认特性 2,883 项。本批重新从新 JVM 提取并匹配全部 4,565 个断言，重跑 1,343 个共享程序，重新生成覆盖 404 项规范义务的索引。[迁移断言](progress/evidence/jvm-release-024-773bb52-r02-migration/report.json) · [双 VM 差分](progress/evidence/jvm-release-024-773bb52-r02-final-differential/report.json) · [规范索引](progress/evidence/jvm-release-024-773bb52-r02-index/report.json)

## 2026-12-08 精确整数退出与宿主状态

本轮从指定的 `../languages/parrot-scheme-jvm` 读取提交 `10a338d48cb58c0449762b6e7e2e818a51466daf`，逐文件比对 573 份输入。12 个文件变化涉及退出原语及测试、构建入口及版本号、SDK 和语言手册、R6RS 义务说明。原版及确定性 JVM 各通过 1,415 个测试方法。[上游审查](progress/evidence/jvm-exit-10a338d-r01-review/report.json)

Rust 现在直接读取精确整数的低 32 位作为有符号退出状态。扩展后的迁移测试在 `guard` 内调用 `exit`，逐例核对退出码、被跳过的输出及同一宿主再次求值。109 个输入在两份 JVM、AArch64 和 Cortex-M7 的两种堆配置上共执行 545 次，包含 4,096 位整数。[跨端测试](progress/evidence/jvm-exit-10a338d-r01-exit-targets/report.json)

同一候选合入原生函数分派的只读快照，可在注册新库时进行可恢复的复制。宿主启动测试记录了减少的内存申请和实测耗时。默认及无默认特性工作区分别通过 3,432 和 2,875 项，另核对 4,565 个迁移断言及 1,343 个共享程序。[宿主开销](progress/evidence/jvm-errata-49959c4-r01-native-start-cost/report.json) · [工作区](progress/evidence/jvm-exit-10a338d-r01-workspace/report.json) · [迁移](progress/evidence/jvm-exit-10a338d-r01-migration/report.json) · [差分](progress/evidence/jvm-exit-10a338d-r01-final-differential/report.json)

## 2026-12-08 R6RS 勘误与离线手册

从指定的 `../languages/parrot-scheme-jvm` 采集提交 `49959c4562984aa33921af693cf37c1a6cd131e9` 的 573 个文件。相对 `187bd808`，变动涉及八个文件，包括中文勘误、官方 HTML、手册和离线打包工具。运行时和测试源码逐文件相同。Rust SDK 加入随包 HTML 后，主报告 33 条、库报告 49 条勘误可离线查阅。五组关联语料的 35 个程序在 Rust 与 JVM 上共执行 70 次，输出均符合预期。[勘误审查与离线链接](progress/evidence/jvm-errata-49959c4-r01-errata-docs/report.json)

原版和确定性参考各通过 1,415 个 JVM 测试方法。Rust 的长非精确十进制读取在 740 个正常和错误输入上与 JVM 一致。新版本通过 3,431 项默认配置测试、2,874 项无默认特性测试、4,565 个迁移断言和 1,343 个共享程序。[长十进制对照](progress/evidence/jvm-errata-49959c4-r01-inexact-decimal/report.json) · [工作区](progress/evidence/jvm-errata-49959c4-r01-workspace/report.json) · [断言迁移](progress/evidence/jvm-errata-49959c4-r01-migration/report.json) · [行为差分](progress/evidence/jvm-errata-49959c4-r01-final-differential/report.json)

## 2026-12-08 卫生宏与版本库手册

从 Rust 仓库根目录解析，JVM 的唯一上游为 `../languages/parrot-scheme-jvm`。核心源码位于该仓库的 `core/src/main/java/parrot/lang/scheme/`，其中 `Engine.java` 管理求值与调度，`Reader.java` 读取语法，`Compiler.java` 编译程序。每次采集新快照时先核对来源目录，再用归档 SHA-256 关联测试和发行记录。[当前来源配置](../compat/current-jvm-source.json)

本批核对提交 `187bd808d8af1ac1cb83211561e24299bd7e262f` 的 571 个文件。与 `eb2c9185` 相比，仅语言手册有变。手册的三个 Scheme 代码块在 Rust 和 JVM 上执行，卫生宏均输出 `(20 10)`，版本库导入均输出 `27`。归档 SHA-256 为 `c6009ce8f7b21e2260ea4c26f2fe4f7efdab109f2bfe9dbb2541cffe6bcf7917`。[手册与源码审查](progress/evidence/jvm-macro-doc-187bd80-r01-manual/report.json)

原版和确定性参考 JVM 各通过 1,415 个测试方法。Rust 通过 4,565 个迁移断言，1,343 个共享程序与确定性参考的行为一致。每个发行包另行绑定其源码和验收报告。[原版 JVM](progress/evidence/jvm-macro-doc-187bd80-r01-original/report.json) · [确定性参考](progress/evidence/jvm-macro-doc-187bd80-r01-reference/report.json) · [断言迁移](progress/evidence/jvm-macro-doc-187bd80-r01-migration/report.json) · [行为差分](progress/evidence/jvm-macro-doc-187bd80-r01-final-differential/report.json)

## 2026-12-08 RC5 复建清单与 SDK 验证说明

本次审查从唯一上游 `../languages/parrot-scheme-jvm` 采集提交 `1dedf37`。569 个文件中，567 个内容相同。变动的两个文件是 `.github/rebuild.json` 和 `docs/VERIFICATION.md`。归档 SHA-256 为 `b111f481f46a4239eeb3f797835440cd7dcde774b639ebf9ffc2dd74366eab8c`。[逐文件审查](progress/evidence/jvm-rc5-1dedf37-r01-scope/report.json)

RC5 清单指定 `b71efb8` 为发行源码，增加候选版复建标记，并记录 1,413 个测试及两个 JAR 的 SHA-256。验证文档补充从仓外 SDK 执行两小时长稳的命令。JVM 语言实现、标准库、测试和共享语料均与该发行源码逐文件一致。独立构建机对 `1dedf37` 原版和确定性参考各执行 1,413 个测试，均无失败、错误或跳过。[原版 JVM](progress/evidence/jvm-rc5-1dedf37-r01-original/report.json) · [确定性 JVM](progress/evidence/jvm-rc5-1dedf37-r01-reference/report.json)

## 2026-12-08 数值精度和精确复数整数幂

本批从配置的唯一 JVM 目录读取提交 `b71efb8` 的 569 个文件。`8de72ef` 修改了数值精度的读写，`b71efb8` 进一步修改精确整数幂。两次更新各涉及 16 个文件。原版和确定性参考 JVM 在后一快照各通过 1,413 个方法。[上游文件审查](progress/evidence/jvm-complex-power-b71efb8-r01-scope/report.json)

正精确整数可以作为十进制输出精度。有限实数和复数分量保留可读回的精度后缀。精确十进制字面量表示可容纳的二进制分数时，即使请求位数超过机器整数，也能直接返回该分数。精确整数幂以约分后的分子、分母限制对外结果，负指数先取倒数。JVM、x86_64 与 AArch64 均重放精度、复数整数幂与两个发行探针，12 次输出全部相同。[三平台专项](progress/evidence/jvm-complex-power-b71efb8-r01-numeric-targets/report.json)

远端 std 工作区 3,402 项、无默认特性工作区 2,846 项及 4,560 个迁移断言全部通过。1,341 个共享程序的输出、返回值、错误和退出状态一致。进度系统保留原测试启动方式与旧精度预期造成的失败，并绑定后继源码的复验结果。[迁移与工作区](progress/evidence/jvm-complex-power-b71efb8-r01-power-language/report.json) · [双运行时差分](progress/evidence/jvm-complex-power-b71efb8-r01-power-differential/report.json)

## 2026-12-08 长链表查找

当前 JVM 上游提交为 `3a6923d`。本版改动 13 个文件。原始 JVM 和确定性参考分别通过全部 1,411 个具名方法。新方法中的四个断言位置展开为十二组调用，覆盖 `memq`、`memv`、`member`、`assq`、`assv` 和 `assoc`。Rust 已为四个位置分别登记并运行测试。[上游范围](progress/evidence/jvm-search-3a6923d-r01-scope/report.json)

旧 Rust 在环中查找缺失键时会耗尽指令预算。新版沿已访问节点判环，命中时直接返回原始尾部或键值对。长链表在第 1,048,577 个节点命中。JVM、x86_64 与 AArch64 的六项返回身份检查全部通过。宽向量比较和长符号比较可分片，运行中 GC、取消及同 VM 恢复均已复验。[Rust 专项](progress/evidence/jvm-search-3a6923d-r01-search-review/report.json)

Cortex-M7 在两种堆配置下分别执行百万节点查找和宽结构键程序，四项通过。两份固件的释放后活跃堆均为 0 字节。全量工作区、其他共享程序与发行归档按同版本另行验收。[M7 专项](progress/evidence/jvm-search-3a6923d-r01-search-m7/report.json)

## 2026-12-08 循环链表的精确下标

来自同一 JVM 上游的 `083cc3d` 修改了 13 个文件。新增的 `list-ref`、`list-tail` 合同覆盖循环中的超大精确整数下标、修改后的周期和不正规尾部。原 JVM 与确定性参考各通过 1,410 项 JUnit。[范围与执行原件](progress/evidence/jvm-update-083cc3d-r01-scope/report.json)

Rust 用固定数量的链表指针识别周期，在独立时间片中计算大整数余数。4,096 位下标已验证跨片 GC、取消和原链表结点身份。宽向量的逆序比较保留相同的资源计费，每层用一个位置记录待比较的同层元素。修复前，M7 重放 1,337 个共享程序时有一项因 GC 追踪空间不足而失败。相同的固件测试源码和原两种堆配置现已分别通过宽键和循环链表两项回归。完整语料和发行制品按本版本单独验收。[Rust 和 M7 专项](progress/evidence/jvm-update-083cc3d-r01-cycle-review/report.json)

## 2026-12-08 宽结构哈希键

唯一 JVM 来源为 Rust 仓库旁的 `../languages/parrot-scheme-jvm`。提交 `577bb6f4e08578182307752bc2dfaa95cbfe3ef9` 包含 569 个文件，比 `e49b54a` 修改了 15 个。新增两个哈希表测试方法，并从原有的限制测试中删除宽字节向量应报错的预期。原 JVM 与确定性参考各通过 1,409 个 JUnit 方法，当前迁移清单覆盖 4,552 个断言。[来源和变更清单](progress/evidence/jvm-wide-577bb6f-r01-scope/report.json)

Rust 按上游的深度 32 和访问预算 4,096 计算结构哈希。长向量、字节向量和字符串均匀取样，字符串按 Unicode 标量取样、按 UTF-16 编码单元累计。分别构造的宽键能交叉更新和查询，循环键的共享方式不影响结果。39 个边界程序的 78 个确定性哈希值在 JVM、x86_64 和 AArch64 仿真均与整数模型一致。[哈希表合同](progress/evidence/jvm-wide-577bb6f-r01-wide-review/report.json) · [跨架构数值对照](progress/evidence/jvm-wide-577bb6f-r01-hash-matrix/report.json)

## 2026-12-08 上游提交 ccae001，NaN 外部表示与标准库导入

本批冻结唯一来源 `../languages/parrot-scheme-jvm` 的 568 个文件及权限。源码归档 SHA-256 为 `1b8f6b4b04a22ef065f4c836ed6435c03653ecb7bb299480d35a4760dc54de9e`。JVM 原版与沿用的独立数学修订参考各通过 1,407 个 JUnit 方法。新增断言覆盖标准正负 NaN、不可往返的载荷及复数分量。上游将零除零、负数平方根的两个断言改为 `flnan?`，早期快照的失败原件和固定算术 NaN 符号的实验已归档。

Rust 的 Reader 保留显式负 NaN 的符号。`number->string` 在校验进制和精度后检查实部和虚部，对带不可表示载荷的数引发实现限制条件。远端核对了 4,550 个 JVM 断言与 Rust 执行入口的对应关系。候选的双配置库测试分别通过 814 和 747 项，JVM、x86_64 和 AArch64 分别核对 178 个结果，含 26 个标准库的 52 个运行期、展开期、环境和错误版本程序。全量差分与制品各使用自己的证据批次。[逐文件审查](progress/evidence/jvm-nan-ccae001-r01-snapshot/report.json) · [逐项核验](progress/evidence/jvm-nan-ccae001-r01-external-nan/report.json)

## 2026-12-08 上游提交 e18e338，正式版 0.2.3

上游为 `../languages/parrot-scheme-jvm`。对 567 个文件及权限逐项核验，归档 SHA-256 为 `3ef480906c103ba344f033f4db38d71ecaceaf9ed8c0972aab585ab0e23bb687`。相较 `6439c68`，九个文件更新 Maven 版本、启动脚本、复建清单与使用文档。语言源码、测试和依赖相同。

正式版原版及确定性参考分别通过 1,406 个具名 JUnit 方法。独立构建的两套 CLI 与候选版对应 CLI 各有 264 个 JAR 条目的内容完全相同，三个运行依赖的摘要一致。此前执行的 Rust 差分与迁移保留其实际使用的快照摘要。[逐文件与 CLI 核验](progress/evidence/jvm-release-023-e18e338-r01-scope/report.json) · [原版 JUnit](progress/evidence/jvm-release-023-e18e338-r01-original/report.json) · [确定性参考 JUnit](progress/evidence/jvm-release-023-e18e338-r01-reference/report.json)

## 2026-12-08 上游提交 6439c68，精确复数反三角函数

从指定的 `../languages/parrot-scheme-jvm` 采集 567 个文件。归档 SHA-256 为 `275d3662e0f03f48b5ab395e99c40903a10a7a4f0c6a2e5bc8b3377a5c495201`。与 `63d8808` 相比，`ComplexNumbers.java` 和 `ExactComplexRangeTest.java` 分别修改数值行为和测试，另有九个文件更新 0.2.3-rc.1 的构建、文档及发行信息。原版和独立确定性参考各通过全部 1,406 项 JUnit。[逐文件审查](progress/evidence/jvm-inverse-circular-6439c68-r01-scope/report.json) · [确定性参考](progress/evidence/jvm-inverse-circular-6439c68-r01-reference/report.json)

Rust 在对精确复数求 `asin` 和 `acos` 时保留两个平方根分量的指数，直到计算出象限和虚部的幅值。新增的两条 JVM 方法含七处断言，覆盖四个象限和极接近实轴分支点的输入。独立差分另覆盖 380 组输入，逐位比较反正弦、反余弦及平方根的六个分量。初版有 13 个反余弦实部相差一个 ULP，修复了负横坐标的大纵横比舍入后，2,280 项全部一致。[首版差异](progress/evidence/jvm-inverse-circular-6439c68-r01-inverse-bits/report.json) · [逐位复验](progress/evidence/jvm-inverse-circular-6439c68-r01-inverse-bits-r02/report.json)

## 2026-12-08 上游提交 63d8808，Unicode 15.1 字符折叠

从指定的 `../languages/parrot-scheme-jvm` 采集 567 个文件。完整快照 SHA-256 为 `2df1adaf1cf41ad5f19c9080cc94681c9271550dc16b24bab40fb93c07492917`。与 `b25c9e2` 比较，语言手册增加两行，其余 566 个文件的内容及全部 567 项权限一致。原版和确定性参考各运行 1,404 个 JUnit 方法，各自 CLI 的 263 个归档条目逐字节相同。[原版](progress/evidence/jvm-unicode-manual-63d8808-r01-original/report.json) · [确定性参考](progress/evidence/jvm-unicode-manual-63d8808-r01-reference/report.json)

ICU4J 74.2 的 Unicode 15.1 数据覆盖所有 Unicode 标量。对 175 个差异字符及两个土耳其语特例，分别在新 JVM 和 Rust 求值四种字符运算，核对了切罗基字符的比较次序。[语言行为与示例](LANGUAGE.md#unicode-151-的字符折叠) · [远端实测](progress/evidence/jvm-unicode-manual-63d8808-r01-manual/report.json)

## 2026-12-08 上游提交 b25c9e2，核验正式标签 v0.2.2

当前 JVM 实现由 Rust 项目根目录的 `../languages/parrot-scheme-jvm` 定位。引擎入口为 `core/src/main/java/parrot/lang/scheme/Engine.java`。本次审查了工作区提交 `b25c9e2b04e85a5949fb1cd5ed677af4eed6e816` 的 567 个文件，归档 SHA-256 为 `cf81600ce93a0d96d4219cfb46a095fbc50907578f9e9fc27a64cfe0436fd87c`。与上次的 `a3ff159` 相比，565 个文件内容相同，567 个文件权限全部相同。修改的两处分别是 README 的发行坐标和 GitHub 复建清单的标签检查。生产语言源码、标准库资源、测试及共享程序内容一致。[逐文件与归档条目对照](progress/evidence/jvm-release-tag-b25c9e2-r01-scope/report.json)

工作树提交和发行标签分别固定。正式标签 `v0.2.2` 指向 `12bb17c14f9bd03326b49f14a824448aa4ee2e24`。远端对照正式标签重建清单核实了此前从该提交构建的 core、CLI 两件 Maven JAR。新工作树原版和确定性修正版各重新通过 1,404 个 JUnit 方法。两份 CLI 各自的 263 个归档条目与前一工作树逐字节一致。[原版 JUnit](progress/evidence/jvm-release-tag-b25c9e2-r01-original/report.json) · [确定性参考 JUnit](progress/evidence/jvm-release-tag-b25c9e2-r01-reference/report.json)

## 2026-12-08 上游提交 a3ff159，发行版 0.2.2

Rust 项目根目录的 `../languages/parrot-scheme-jvm` 是当前 JVM 实现。引擎入口为 `core/src/main/java/parrot/lang/scheme/Engine.java`，编译器和指令集在同包的 `Compiler.java` 和 `InstructionSet.java`。远端核对了本机实际读取的 567 个文件的 SHA-256 和权限。公开来源配置和远端冻结包对应同一份源码，归档 SHA-256 为 `e6777cf9aee5756b09a0acdbf48b9fab464c23682d291508df0f9dec7f158a2f`。[来源核对](progress/evidence/jvm-release-022-a3ff159-r01-upstream-confirmation/report.json)

从上次记录的 `eaec4c7` 到本次版本，数值原语修正了负浮点零的绝对值，对应的 JUnit、共享程序和 R6RS 义务也有更新。从 `dcf10ec` 到 `a3ff159` 的 10 个文件变更涉及 Maven 版本、CLI 启动脚本、文档和发行工作流。该段的 Java 语言实现和测试源码逐字节相同。[逐文件审查](progress/evidence/jvm-release-022-a3ff159-r01-scope/report.json)

本次原版 JVM 和带确定性数学补丁的参考 JVM 各通过 1,404 个 JUnit 方法。Rust 逐项通过对应的 4,542 个迁移断言，1,284 个共享程序也通过了双 VM 对照。[原版 JUnit](progress/evidence/jvm-release-022-a3ff159-r01-original/report.json) · [修正版 JUnit](progress/evidence/jvm-release-022-a3ff159-r01-reference/report.json) · [迁移断言](progress/evidence/jvm-release-022-a3ff159-r01-precision-migration/report.json) · [共享程序](progress/evidence/jvm-release-022-a3ff159-r01-precision-differential/report.json)

## 2026-12-07 上游提交 eaec4c7，固定版本复建清单

这次提交将 README 的依赖坐标和检出标签改为 0.2.1，并在复建清单中固定标签所指的提交、1,403 个测试和两个 Maven JAR 的 SHA-256。新旧快照各有 566 个文件，564 个内容相同，全部文件权限相同。语言实现、测试方法和 Scheme 共享程序的内容逐字节一致。远端重新运行了新快照的原版 JUnit，1,403 项全部通过。按新清单核对了先前从标签提交实际构建的 core 与 CLI 归档，两件摘要均匹配。[逐文件核验](progress/evidence/jvm-rebuild-eaec4c7-r01-snapshot/report.json) · [原版 JUnit](progress/evidence/jvm-rebuild-eaec4c7-r01-original/report.json)

## 2026-12-07 上游提交 c1eed15，发行版 0.2.1

本次从 `../languages/parrot-scheme-jvm` 采集 566 个文件，核对内容与权限。相对 `4f32b89` 有 11 个文件变更。根项目、核心库、CLI 和嵌入示例四份 POM 改用 0.2.1，启动器与三份文档同步更新。其余三处分别涉及复数除法、JUnit 数值合同和 R6RS 的共享程序。语言执行入口位于 `core/src/main/java/parrot/lang/scheme/Engine.java`。[源码清单核验](progress/evidence/jvm-quotient-c1eed15-r01-snapshot/report.json)

旧 Rust 在除数实部与虚部的指数相差很大时会丢失较小的商分量。已复现预期值为 `-2.0215873059760975e-174`、实际为 `0.0` 的输入。新实现按上游的指数范围决定何时使用精确中间量，在最终分量转换为 binary64 时处理舍入和零的符号。36 组商涵盖两个非精确操作数、精确分子和精确分母，并逐位核对实部和虚部。独立的 Scheme 用例检查负零、无穷和 NaN。两种 Rust 特性配置均通过具名测试。[迁移用例证据](progress/evidence/jvm-quotient-c1eed15-r01-focused/report.json)

JVM 原版和应用已批准数学补丁的独立副本各通过 1,403 个 JUnit 方法。原件同时核对了方法清单、执行记录和文件摘要。[原版](progress/evidence/jvm-quotient-c1eed15-r01-original/report.json) · [确定性参考](progress/evidence/jvm-quotient-c1eed15-r01-reference/report.json)

当前 Rust 已执行全部 4,541 个迁移断言，并逐项核对 1,283 个共享程序的值、输出和异常观测。[迁移报告](progress/evidence/jvm-quotient-c1eed15-r01-migration/report.json) · [双 VM 差分](progress/evidence/jvm-quotient-c1eed15-r01-differential/report.json)

首次从内容快照进行 Maven 离线打包时，快照文件的时间戳为 Unix 纪元零点。Maven 输出目录缺少 `bootstrap.scm`，运行时报告 `Missing Scheme bootstrap resource`。在新解包副本中把源文件时间固定到 2000-01-01 UTC 后，隔离缓存的 `clean verify` 通过全部 1,403 个方法。使用生成的 0.2.1 启动器重放尾递归示例和不对称复数除法共享程序也通过。该提交内的 `.github/rebuild.json` 仍引用 0.2.0，两份新 JAR 的实际摘要记录在 0.2.1 构建原件中。[首次打包记录](progress/evidence/jvm-quotient-c1eed15-r01-maven-before/report.json) · [离线打包复验](progress/evidence/jvm-quotient-c1eed15-r01-maven/report.json)

同版 Rust 的 23 项工程检查通过。稳定版工具链与最低版本 1.85 分别执行 3,344 项默认配置测试及 2,788 项无默认特性测试。Cortex-M7 两种完整库堆配置各通过 1,310 项，离线固件包中的三个 ELF 已在 QEMU 重放。AArch64 模拟环境通过 6,948 项，RK3576 离线包解包后重放了 1,283 个共享程序。MCU 与 RK3576 的实体设备验收继续等待硬件。[工程验收](progress/evidence/jvm-quotient-c1eed15-r01-engineering-exit/report.json) · [Cortex-M7](progress/evidence/jvm-quotient-c1eed15-r01-cortex-m7-qemu/report.json) · [RK3576](progress/evidence/jvm-quotient-c1eed15-r01-rk3576/report.json)

## 2026-12-07 上游提交 4f32b89，发行版 0.2.0

当前参考目录是 `../languages/parrot-scheme-jvm`，语言实现位于 `core/src/main/java/parrot/lang/scheme`。逐文件核对了 566 个文件及其模式。与上一轮 `81ebf8c` 相比，共有 9 个文件改变。根项目、core、cli 和嵌入示例的四份 POM 切换到正式版本。启动器选取正式 CLI JAR，复建清单更新了发行提交与摘要，README、Java SDK 和验证文档同步了使用方式。语言源码、原始测试及规范语料的文件摘要均与上轮相同。[来源配置](../compat/current-jvm-source.json) · [逐文件对照](progress/evidence/jvm-release-4f32b89-r01-snapshot/report.json)

远端使用 Maven 3.9.9 和 JDK 21.0.13 离线复建 v0.2.0，核心 JAR 和 CLI JAR 均匹配发行方记录的 SHA-256。原版和独立数学参考各通过 1,401 个具名 JUnit 方法，当前 Rust 迁移覆盖了 4,538 个断言。首轮差分运行期间修改了工具，第二轮固定工具重跑 1,282 个共享程序，全部通过。[离线复建](progress/evidence/jvm-release-4f32b89-r01-release-review/report.json) · [迁移断言](progress/evidence/jvm-release-4f32b89-r01-migration/report.json) · [固定工具差分](progress/evidence/jvm-release-4f32b89-r01-diff-r02/report.json)

## 2026-12-07 上游提交 81ebf8c

本次从 `../languages/parrot-scheme-jvm` 采集 566 个文件。相对 `99e1664` 共 11 个路径变动。73 个生产 Java 文件中有 70 个摘要相同。其余三个是 `ComplexNumbers.java`、`Engine.java` 和 `SchemeExecutor.java`。两个测试文件和一份公开语料分别覆盖复数乘法和执行器暂停。其余五个路径涉及仓外重建流程、仓库说明、语言手册和验收说明。[当前来源与归档摘要](../compat/current-jvm-source.json)

复数乘法在有限输入的非零分量乘积接近 binary64 上下界时，先精确合并实部和虚部，再分别舍入。精确相消以及两个带符号零相加减时，按相应分量的乘积符号确定零的符号。两个新增公开程序在旧 Rust CLI 分别得到 `(#f #t #t #f)` 和 `(#f #f #t #t)`。修正后的两个结果均为 `(#t #t #t #t)`。另一个失败揭示，Rust 的 Scheme 多参数乘法会在首个参数前额外乘一次整数 1，从而改变带符号零或无穷值的复数分量。现已从首个实参开始归约，空积仍为精确整数 1。30 组独立有理数预期经过两种精度和两种操作数次序，组成 120 个组合。

另以正负无穷、正负零、正负一和 NaN 构造了全部 2,401 种实虚分量组合。初次补查时，`(+inf.0+inf.0i) × (1.0+0.0i)` 的两个分量在 Rust 上均为 NaN，在 JVM 上均为正无穷。Rust 现按 JVM 使用的 Apache Commons Numbers 1.2 规则，在普通乘法两个分量均为 NaN 时恢复可确定的无穷分量。修正后逐行核对两端的 Scheme 程序输出，2,401 项全部一致。

JVM 执行器在宿主回调返回已完成的令牌后，先在所有者线程退休该令牌，再回到调度器处理并发暂停。Rust 执行器已有该指令边界。远端测试让回调在发布令牌后等待，再由另一线程请求暂停并完成令牌，验证暂停期间计算仍然挂起，恢复后得到 42。两个 JVM 构建分别执行 1,401 个 JUnit 方法，均为零失败、零跳过。

## 2026-12-07 上游提交 99e1664

Rust 的 JVM 对标工作区位于 `../languages/parrot-scheme-jvm`。本次冻结 564 个文件，归档 SHA-256 为 `c100be3b6d2e9800b3eee836c335952863bd0e437fe113da6b4ea1402598e0dc`。与 06d0422 归档比较有 15 个路径发生变化，73 个生产 Java 源文件逐字节相同。运行时行为变化来自标准库声明资源。原版及施加已批准数学补丁的参考版各通过 1,399 个 JUnit 方法。[逐文件清单](evidence/jvm-source-99e1664-r01-audit.json) · [原版](evidence/jvm-source-99e1664-r01-original.json) · [确定性参考](evidence/jvm-source-99e1664-r01-reference.json)

`(rnrs files)` 和 `(rnrs io simple)` 均导出 R6RS 库报告第 8.1 节的 33 个 I/O 条件绑定。Rust 使用同一个底层绑定，保留原有语法类别和阶段。另有 7 个编解码专属名称只由 `(rnrs io ports)` 提供。配套的 JVM 变动涉及库目录生成器、使用手册、JUnit 和一份可直接运行的 Scheme 程序。该程序同时使用 `only`、`rename`、`prefix` 和 `environment`。06d0422 发行 SDK 报告导入名不存在，当前 Rust 和原版 JVM 均以状态 0 退出，标准输出均为 `(#t "settings.scm" 42)` 加换行。[三端原始输出](evidence/jvm-source-99e1664-r01-io.json)

另外 5 个 JUnit 源文件和 4 个独立探针只将局部变量 `error` 更名为 `caughtProblem`。逐文件还原这个名称后两份源码相同，AST 中的方法标识、断言操作和顺序也逐项吻合。当前迁移登记包括 1,399 个方法的 4,534 个断言。README 的独立业务候选构建说明属于上游文档变更。[迁移登记与文件摘要](evidence/jvm-source-99e1664-r01-audit.json)

## 2026-12-07 上游提交 06d0422

归档包含指定 JVM 仓库的 563 个文件。与 1e784d8 相比，修改了 `SyntaxRules.java`、`MacroTemplateValidationTest.java`、`testkit/r6rs/macro-sequence-shapes.json` 和 `testkit/standard/r6rs-template-obligations.json`。原版与独立确定性参考各通过 1,398 个 JUnit 方法。[来源与改动清单](evidence/jvm-dotted-prefix-06d0422-r01-snapshot.json) · [原版 JUnit](evidence/jvm-dotted-prefix-06d0422-r01-original.json) · [确定性参考](evidence/jvm-dotted-prefix-06d0422-r01-reference.json)

`(x ... . tail)` 的重复前缀可以产生零个元素。此时整个展开结果就是展开后的 `tail`，包括它的词法绑定和源位置。旧 Rust 在 `(x ... . +)` 的前缀为空时报告无效调用。现在构造列表之前直接返回这个尾部，非空前缀继续沿用点尾拼接，向量仍按向量展开。新增的 Rust 测试对直接的 `syntax-rules` 与放进 `let` 的转换器使用相同输入和期望值。公开程序还覆盖局部遮蔽、嵌套省略号、下一次宏匹配和向量常量。[修复前](evidence/jvm-dotted-prefix-06d0422-r01-before.json) · [修复后](evidence/jvm-dotted-prefix-06d0422-r01-after.json) · [正式源码](evidence/jvm-dotted-prefix-06d0422-r01-promoted.json)

## 2026-12-07 上游提交 1e784d8

当前选定快照含 563 个文件。相对 `65500ab`，上游修改了两个生产文件、两个测试文件、语言手册和公开宏用例。原版及独立确定性参考各通过 1,397 个方法。模式变量使用最内层的模板重复坐标，多余的外层省略号重复整组捕获。每一层都要有驱动变量，处在同一维度的捕获须有一致长度。`quasisyntax` 中的拼接表达式在外侧求值一次，结果能在每行复用。[JVM 原版](evidence/jvm-template-dimensions-1e784d8-r01-original.json) · [确定性参考](evidence/jvm-template-dimensions-1e784d8-r01-reference.json)

旧 Rust SDK 在三个新增公开程序中通过 0 个。首次调整坐标后通过 2 个，剩余程序把向量内的拼接当成了字面量。修订后的三个程序均与 JVM 的标准输出、错误流及退出码一致。隔离候选的 1,531 个语言测试和 578 个运行时测试通过后，已将相同源码同步至正式 Rust 工作区。[首次对照](evidence/jvm-template-dimensions-1e784d8-r01-before.json) · [拼接修订](evidence/jvm-template-dimensions-1e784d8-r01-splices.json) · [正式源码](evidence/jvm-template-dimensions-1e784d8-r01-promoted.json)

## 2026-12-07 上游提交 65500ab

本次从唯一上游 `../languages/parrot-scheme-jvm` 采集了 563 个文件。相对 `dca800f`，仅 Java SDK 组包脚本和两份文档有修改，SDK 增加了可离线查阅的中文手册、声明索引和配套程序。两个提交的 263 个 JVM CLI 条目逐项相同。新提交原版 JUnit 通过 1,395/1,395。多库版本选择及端口大计数示例在该 JVM 和当前发行 SDK 构建的 Rust CLI 上各运行一次，输出、错误流和退出码均一致。现有发行批次的证据继续绑定其实际使用的 `4812cb1` 源码。[逐文件与运行对照](evidence/jvm-decimal-exponent-4812cb1-r01-latest-manual.json) · [65500ab 原版 JUnit](evidence/jvm-sdk-manual-65500ab-r01-original.json)

## 2026-12-07 上游提交 dca800f

该提交从 Racket R6RS 清单中删除了两个采集机绝对路径。在 563 个文件中只有这份清单发生变化。远端核验了 64 个套件文件、29 个程序入口以及原版 CLI 归档中的 263 个条目，原版 JUnit 的 1,395 个方法全部通过。当前发行验收沿用已经开跑的 `4812cb1` 快照，两次采集均来自同一上游目录。[清单比对](evidence/jvm-decimal-exponent-4812cb1-r01-upstream-manifest.json) · [dca800f 原版 JUnit](evidence/jvm-r6rs-manifest-dca800f-r01-original.json)

## 2026-12-07 发行候选的 JVM 提交 4812cb1

对标源码来自 `../languages/parrot-scheme-jvm`。原版与确定性数学参考均通过 1,395 个 JUnit 方法。与 35bcabb 相比，563 个文件中有 4 个修改，分别为 `NumberSyntax.java`、`IntrinsicLimitTest.java`、语言参考和 R6RS 容量义务清单。[快照清单](evidence/jvm-decimal-exponent-4812cb1-r01-snapshot.json) · [原版结果](evidence/jvm-decimal-exponent-4812cb1-r01-original.json) · [参考版结果](evidence/jvm-decimal-exponent-4812cb1-r01-reference.json)

合法的精确十进制数在指数使小数位数超出可表示范围时，端口读取报告实现限制，`string->number` 返回 `#f`。精确零可以带超大指数，缺少数字的指数仍是词法错误。首轮扩大边界后发现 22 个端口诊断的位置指向调用脚本。修复后，普通端口报告实际消费位置，回调端口保留输入端口和内部词元两层位置，捕获异常后仍可读到下一个数。四种入口的 68 个场景及当前 4,524 个迁移断言已全部通过。[首轮失败记录](evidence/jvm-decimal-exponent-4812cb1-r01-exponent-edges.json) · [诊断复验](evidence/jvm-decimal-exponent-4812cb1-r01-exponent-edges-r02.json) · [修复版迁移记录](evidence/jvm-decimal-exponent-4812cb1-r01-checked-migration.json)

## 2026-12-07 JVM 提交 35bcabb

Rust 项目以 `../languages/parrot-scheme-jvm` 为唯一上游。本次采集该目录干净工作树的 563 个文件。共审查 73 个生产 Java 文件，其中 69 个与上一轮已审查文件逐字节一致，3 个修改了数值处理，新增 1 个公开嵌入示例。[冻结配置](../compat/current-jvm-source.json) · [逐文件审查及证据](evidence/jvm-numeric-conversion-35bcabb-r01-review-exit.json)

`NumberSyntax` 按有效数字和小数点位置检查精确数的数量级。精确零可以带超长指数，非精确小数的超大尾数位宽按 binary64 处理。`ComplexNumbers` 中的 `string->number` 对无法表示的数返回 `#f`，Reader 继续报告词法错误或实现限制。Rust 已迁移新增的 6 个断言，包括 4 个循环输入。正负非零数在显式舍入时仍受资源预算约束。[迁移原件](evidence/jvm-numeric-conversion-35bcabb-r01-migration.json)

版本 1 的 `(shop catalog)` 示例通过宿主函数查询商品价格。Java 和 Rust 的包外程序对已知商品、缺失商品、错误参数类型给出相同的报价。当前工程的 `std` 和 `no_std` 测试分别通过 3,309 和 2,749 项。原样外部 R6RS 套件中，端口与异常的合计 7 条内部断言在两端均失败；可移植配置的两个聚合入口均通过。[宿主示例](evidence/jvm-numeric-conversion-35bcabb-r01-catalog.json) · [标准库回归](evidence/jvm-numeric-conversion-35bcabb-r01-final-std.json) · [无标准库回归](evidence/jvm-numeric-conversion-35bcabb-r01-final-nostd.json) · [外部套件原件](evidence/jvm-numeric-conversion-35bcabb-r01-upstream.json)

## 2026-12-07 7467a7f 的 JVM 来源与发行变更

当前上游是 `../languages/parrot-scheme-jvm`。VM 核心位于 `core/src/main/java/parrot/lang/scheme/`。远端用此仓库的 562 个文件构建原版与确定性参考，两版各通过 1,393 个 JUnit 方法。从 `4b39888` 到 `7467a7f`，七个 Java 文件各改一处文档注释。两个提交的原版 CLI JAR 各有 263 个非目录条目，全部逐字节相同。确定性参考 JAR 的 263 个条目和三个运行依赖也逐项相同。[原版审查](evidence/jvm-forge-license-7467a7f-r01-source.json) · [确定性参考比对](evidence/jvm-forge-license-7467a7f-r01-reference-entries.json)

离线 JVM 构建工具在实际解析到 Maven 坐标 `org.sonatype.forge:forge-parent:5` 时，才把原始 POM、Apache License 2.0 全文和来源说明加入构建包。远端从快照提取带 Sonatype 版权声明的 8,978 字节原件，与固定上游提交逐字节比对。从 `<project` 起的 8,363 字节与 Maven Central 发布的 POM 完全相同，许可文件的 11,358 字节与 Apache 发布正文相同。Rust 语言发行包另按自己的锁文件核对了 56 份依赖材料。[Forge 来源和摘要](evidence/jvm-forge-license-7467a7f-r01-forge-notices.json) · [Rust 许可清单](evidence/jvm-forge-license-7467a7f-r01-license.json)

### 旧审查清单以外的四个 Java 文件

`ReducedAngle.java` 对精确有理数先用 π/2 定点表约化象限，再把余数转成 binary64。余数接近零时保留有理数，以便后续乘以大半径。Rust 的 `reduced_angle.rs` 逐步增加精度，使用同一份 16,641 字节的常量表，在超过 133,120 位上限时返回实现限制。`ExactComplexTrig.java` 和 Rust 的 `exact_complex_trig.rs` 分别缩放结果的实部和虚部。两者都使用 128 位的 ln(2) 有理近似保留指数余量，在大虚部和靠近正切极点时分别计算分子与分母。此次审查核对了相位、符号、比例因子和精度上限，1,900 组 `exp`、`sin`、`cos`、`tan` 的实部与虚部逐位一致。[复数函数原件](evidence/jvm-forge-license-7467a7f-r01-numeric-bits.json)

`EmbeddingExample.java` 在一个引擎里求值整数加法、Unicode 折叠和复数正弦。Rust 的 `compat/embedding-examples/basic.rs` 使用相同的 Scheme 源码并核对单值返回。`EmbeddingContracts.java` 以命名来源加载规则库，分别检查输出与两个返回值，然后触发断言异常，检查来源文件并复用原引擎求值。Rust 的 `contracts.rs` 对输出、结果顺序、条件、来源和恢复值逐项断言。两个 Java 原样程序与包外 Rust 消费者的退出码、标准输出和标准错误全部一致。[包外嵌入原件](evidence/jvm-forge-license-7467a7f-r01-embedding.json)

### 同路径生产文件的增量审查

以 11 月 27 日逐文件审查所绑定的 `b6aed90` 原始 Java 归档为起点，逐文件读取变更行，并把本版 Java 方法的断言映射到实际通过的 Rust 测试。首批 8 个文件覆盖内置条件类型、记录声明、标准库启动、枚举、定宽整数和宿主 I/O。第二批 6 个文件覆盖编译期与运行期宏匹配、模板索引、精确数写入 binary32、列表物化及端口读写边界。报告记录了每个文件的前后摘要、对应 Rust 源码、差异摘要和关联的方法、断言。[8 个文件的逐项记录](evidence/jvm-forge-license-7467a7f-r01-eight-source-files.json) · [6 个文件的逐项记录](evidence/jvm-forge-license-7467a7f-r01-six-source-files.json)

## 2026-12-07 四次单位根的整数幂与正实轴虚部

指定上游提交 `4b39888` 将精确整数次幂归入 `NumericLibrary.exactIntegerPower`，并在 `ComplexNumbers` 中处理正实轴上带符号零虚部的非精确复数。精确底数属于 `1`、`-1`、`+i`、`-i` 时，整数指数的绝对值可按模 4 约简，负指数仍取倒数。其他精确复数仍适用指数容量限制，例如模长为一的 `3/5+4/5i`。有限正实部配非精确零虚部时，JVM 按实数规则计算实部，正指数保留虚部零的符号，负指数翻转符号，零指数产生正零。[原版 JVM 与测试目录](evidence/jvm-axis-powers-4b39888-r01-original.json)

旧 Rust 在 `2^1100` 量级指数的四次单位根测试中返回实现限制，在正实轴测试中丢失虚部的符号约定。修正后的两个原样程序均输出 `#t`。本轮将 86 个新增文件与 9 个修改文件一并冻结，保留上游的 R6RS 正文和插图。原版与应用既有数学补丁的 JVM 各通过 1,393 项。两端所有比较均以这份快照为输入。[修复前的双端记录](evidence/jvm-axis-powers-4b39888-r01-before.json) · [修复后的双端记录](evidence/jvm-axis-powers-4b39888-r01-candidate.json) · [确定性参考](evidence/jvm-axis-powers-4b39888-r01-reference.json)

## 2026-12-07 端口打印及正规表物化

指定上游从 `bf105e1` 更新到干净提交 `7edc610`。472 个文件中有 13 个发生变化，无文件增删。九个实现文件是 `Printer.java`、`PortOperations.java`、`Value.java`、`Primitives.java`、`Engine.java`、`Compiler.java`、`Enumerations.java`、`BytevectorLibrary.java` 和 `Records.java`。另四个文件分别是 `IntrinsicLimitTest.java`、语言手册、公开程序集和标准义务清单。[上游冻结与 JUnit 结果](evidence/jvm-intrinsic-limits-7edc610-r01-original.json)

打印器单独报告输出长度或遍历步数超限。端口在写出文本之前，把这类错误转换为有源位置的 `&implementation-restriction`。公开用例在异常处理器里向同一端口写入 42，取回的字符串恰好是 `"42"`。列表物化路径给 `Value.properList` 传递调用位置，达到 1,048,577 个元素时优先报告实现限制。Rust 的列表遍历与分片转换采用相同分类。两个公开程序修复前均不匹配，调整分类和默认堆容量后均与 JVM 一致。[修复前](evidence/jvm-intrinsic-limits-7edc610-r01-before.json) · [修复后](evidence/jvm-intrinsic-limits-7edc610-r01-after.json)

用同一份长正规表分别调用 `apply`、`make-enumeration`、`enum-set-constructor` 返回的构造器、`u8-list->bytevector`、`uint-list->bytevector`、`make-record-type-descriptor` 和 `list->string`。七个原样程序在两端均捕获了预期条件，退出码、标准输出和错误输出逐项一致。Rust 内部的 `%custom-join` 合并端口读取分块，JVM 的对应实现是 `PortOperations.read` 和 `readToEof`，按读取单元数限制容量。这个内部过程未计入七个公开调用。[七项双端原件](evidence/jvm-intrinsic-limits-7edc610-r01-consumers-r01.json)

## 2026-12-05 省略号模式的最终 cdr

指定上游的 `bf105e1` 修改了 `SyntaxRules.java`、`SyntaxPattern.java` 和 `SyntaxTemplate.java`。按 R6RS Libraries 12.4，带重复子模式和固定后缀的点对模式，尾部匹配最后一个点对的 cdr。例如，`(x ... mark . tail)` 能匹配 `(1 mark . 2)`，此时 `tail` 是 `2`。`(1 mark 2)` 的最后一个元素是 `2`，不能匹配固定后缀 `mark`。旧 Rust 在后者上缩短重复段并把 `(2)` 绑定给 `tail`。编译期和运行期两条匹配路径都复现了这个问题。[修复前双端原件](evidence/jvm-ellipsis-bf105e1-r01-before.json)

Rust 现在用剩余元素数减去固定后缀长度确定重复次数，在 `syntax-rules` 和 `syntax-case` 中各匹配一次。编译器也移除了为回溯复制已有捕获的操作，原资源测试改为在同样的紧配额下核对保留的 128 项捕获及其身份。过程模板本来就按列表身份缓存维度索引，600 项嵌套重复在修改前后均通过。候选对三份公开程序逐项核对了退出码、输出和错误输出。[修复后双端原件](evidence/jvm-ellipsis-bf105e1-r01-candidate.json)

## 2026-12-05 异常变量遮蔽与 case 子句

在指定上游的 `8d64f22` 中，`Compiler.java` 将 `guard` 子句的分类移入绑定异常变量的 lambda。如果异常变量也叫 `else`，子句开头的 `else` 是变量表达式。异常值为假且没有其他子句匹配时，处理器要在原异常处理环境中重新抛出；外部处理器可以恢复可继续异常并返回多个值。此前 Rust 会在建立该绑定之前决定是否生成兜底代码，两个假值场景均返回了未指定值。[修复前的双端输出](evidence/jvm-guard-case-8d64f22-r01-before.json)

Rust 编译器现在把重抛表达式传给子句编译过程，在异常变量生效后识别辅助关键字。普通 `cond` 保留原有默认返回。上游还修正了 `case` 子句的正文处理，Rust 已按表达式序列编译。原样程序核验了未选中子句里的非法语法、局部绑定的 `=>` 和普通 `cond` 的接收过程。两个公开程序的输出、错误输出和退出码均与 JVM 一致。[修复后双端输出](evidence/jvm-guard-case-8d64f22-r01-after.json) · [全部公开程序](evidence/jvm-guard-case-8d64f22-r01-public.json)

## 2026-12-05 标准条件记录的公开 UID

在指定上游的提交 `162e76f` 中，`Conditions.java` 为 28 个标准条件记录描述符建立了 UID 索引，`Records.java` 在声明非生成记录时也查找这些描述符。上游新增的 Scheme 程序以 `&message` 的公开 UID 和字段重新声明记录，要求两次取得同一描述符，其谓词与构造器可互用。旧 Rust 发行 CLI 在原样程序上输出 `#f`。

Rust 现在在当前 VM 的用户 UID 表及内建条件类型表中查找描述符。内建类型保存在原有表中，用户描述符配额仍为 4,096。声明兼容时复用原对象，字段名冲突、字段可变性或数量冲突分别返回与 JVM 相同的诊断。复验包括原样程序、28 个类型的逐项重建，以及冲突时程序可观察到的完整条件消息。三个程序均核对标准输出、错误输出和退出状态。[双端原始记录](evidence/jvm-languages-offline-kit-r01-uid.json)

干净提交 `e4be573` 收录了离线复建脚本及说明。与前述 463 文件工作区快照比较，只有根 README 的内容摘要改变，所有语言源码、JUnit、公开 Scheme 输入和文件模式一致。[快照差异](evidence/jvm-languages-e4be573-r01-delta.json)

## 2026-12-05 外部 R6RS 入口的源码诊断

冻结提交 `ad56dc5` 中，`Compiler.java` 的严格引用解析报告未绑定标识符的名字，`Libraries.java` 的引用查询在具体库名 datum 处报告错误，`Main.java` 输出首行位置、错误类别及正文，随后给出源码修订摘要。旧 Rust 在两个无效上游入口上都返回退出码 1，但遗漏变量名，将缺库错误定位到了文件开头。该差异影响脚本定位和消费 CLI 错误的工具，严重性为中。可用 `(import (rnrs))` 后引用未声明过程，或导入不存在的库复现。[修正前的原始报告](evidence/jvm-languages-ad56dc5-r02-upstream.json)

Rust 的显式导入程序保留原引用名。导入器沿包装器找到实际库名的源码位置，递归实例化另一个库时优先保留该库内层错误的位置。批处理和 REPL 共用的位置诊断现在输出 JVM 格式的首行，宿主 Rust Error 的 Display 接口维持原合同。回归覆盖变量引用、only、显式 library 加版本约束和传递依赖。修正后的原样与可移植两种套件分别执行全部 29 个入口，每个入口的 stdout、stderr、退出码及内部断言计数均与 JVM 一致。[原样套件](evidence/jvm-languages-ad56dc5-r04-upstream.json) · [可移植 I/O 套件](evidence/jvm-languages-ad56dc5-r04-portable.json)

原样异常入口的 12 项中，1 项要求特定实现的错误文本。端口入口的 397 项中，4 项把文本端口位置与整数比较，2 项将回调数量当作结束下标。直接聚合与 eval 聚合分别重跑相同套件，各自报告 7 个失败。可移植版将这两个测试库换成上游已冻结的断言后，两种聚合分别通过 8,901 和 8,926 项。两个缺少依赖的入口在两种套件中仍然退出 1。

## 2026-12-05 标准语法、记录协议、复数幂与位运算

在固定的 `561764f` 快照上复核 12 个公开程序。R6RS §11.17 把准引用中无需重建的部分规定为字面量，§5.10 建议对修改不可变对象报告断言。第 10 章限制重定义展开已经用到的绑定。§11.15 明确仅在实际调用时检查 `dynamic-wind` 的 `thunk` 和 `after`。§7.1 要求重命名后的名字互异，允许同一原始名字对应两个不同的新名字。Rust 和 JVM 的结果分别与这些条文一致。11 个补充控制程序均在三端通过，原始差异及对应条文逐案保存在报告中。[语法审查](evidence/jvm-languages-561764f-r03-syntax.json)

记录类型另有 5 项。Parrot 区分语法子句的显式 `(protocol #f)` 和过程式构造描述符接受的默认协议 `#f`。创建同一 UID 的记录类型时，Parrot 会比较两次实际传入的不透明性。使用返回整数的协议时，Rust 和 JVM 在取得构造器时报告断言；Chez v10.4.1 直接返回整数 42。7 个补充程序检查了有效构造、父子类型、UID 身份和非法返回的具体阶段。[记录类型审查](evidence/jvm-languages-561764f-r03-records.json)

复数幂复核保留原程序的底数与指数组合，另外输出实部、虚部。9 个程序包括 8 个严格比较差异及 1 个匹配对照。独立的 mpmath 1.3.0 按主值 `exp(w·Log(z))` 分别用 1200 和 1800 位十进制精度计算，两次转为 binary64 的结果一致。Rust 和 JVM 的实虚分量逐位相同，且每个有限分量与参考值的相对误差均在 `1e-12` 内；无穷值核对了符号。报告记录了依赖摘要、每个原程序标识、三端分量和数值容差。[高精度数值报告](evidence/jvm-languages-561764f-r03-axis.json)

另有 4 个程序使用 `2^100` 作为位索引。依据 R6RS 算术库的半开位段、补码符号扩展和算术右移定义，可以在不展开长位串的情况下确定结果。Rust 和 JVM 的原始输出符合推导。Chez 原始观测有 2 项超时、2 项被信号终止。将索引改为 64、129、1024 后，4 类各 3 个程序在三端全部通过。原始严格匹配仍为 755/835，已归因 44 项，剩余 36 项由报告中的 `unreviewed_ids` 列出。[位运算审查与剩余清单](evidence/jvm-languages-561764f-r03-bits.json)

## 2026-12-05 公开 CLI 程序与 Chez v10.4.1

在指定远端针对 JVM 快照 `561764f` 运行 835 个公开程序。Rust 与 JVM 发布 CLI 的退出码、标准输出、错误输出均逐项一致。Chez 采用正式标签 `v10.4.1`，源码提交 `e95a7efbafa2cf3bd5343ea542e6bc909a7ab2c4`，在项目私有目录从源码构建并冻结可执行文件、两个启动堆及许可文件。先前开发版本未能生成启动堆，日志独立留存。[Rust/JVM 对照](evidence/jvm-languages-561764f-r02-public.json) · [Chez 构建](evidence/jvm-languages-561764f-r02-chez.json) · [开发版失败](evidence/jvm-languages-561764f-r02-chez-build-before.json)

同一批程序与 Chez 严格匹配 755/835。80 个差异中，60 个仅标准输出不同，3 个只有额外的编译诊断，3 个的标准输出和诊断均不同，9 个非零退出，3 个超时，2 个被信号终止。原始报告中保留进程状态和输出。[严格比较](evidence/jvm-languages-561764f-r02-comparison.json)

第 3 章要求 `for-all`、`exists` 检查决定返回值所需的列表前缀。6 个点对列表、循环列表和未访问长度差异程序中，Parrot 能在前缀返回，Chez 提前报告断言。使用标准中的点对列表示例以及 8 个三端控制程序核对了空列表、返回谓词值、调用次数、确实访问非法尾部的情况。另 3 个程序只有 Chez 编译警告，输出和退出状态相同。[R6RS 列表条款](https://www.r6rs.org/final/html/r6rs-lib/r6rs-lib-Z-H-4.html) · [逐案记录](evidence/jvm-languages-561764f-r02-list-review.json)

6 个配额程序的保护分支实际捕获 Parrot 的实现限制条件，Chez 能完成同一大输入。缩小相应输入后，三端均给出预期值。已归因 15 项，剩余 65 项的标识在 `unreviewed_ids` 中，等待进一步裁定。[资源配额对照及剩余清单](evidence/jvm-languages-561764f-r02-quota-review.json)

## 2026-12-05 文件选项矩阵与公开程序参考工具

提交 `561764f6e758016566810b8a26ca8b0b591f14c4` 的工作树包含 457 个文件。当中 4 个文件新增，5 个文件修改。与 `3e3e5af` 逐项核对后，Java 实现、JUnit 代码、公开 R6RS JSON 程序和 Rust 源码的摘要一致。当前快照的确定性参考重新运行了 1,371 个方法。之前 4,447 个断言的执行记录、Rust 两种配置的全量回归以及 1,248 项双端差分均可沿原始报告追溯。[快照与前次报告索引](evidence/jvm-languages-561764f-r01-inventory.json) · [本次 JUnit](evidence/jvm-languages-561764f-r01-reference.json)

原样运行新增的 `testkit/io/file-options.sps` 和 `tools/verify_file_options.py`，覆盖只读、只写、双向端口各 8 种选项，以及文件初始存在和缺失两种状态。两端各通过 48/48，核对成功打开时的位置、原有内容、写后字节及失败时的文件名条件。发布脚本和示例 Maven 配置保留时间戳快照文件名。新增的 `compare_public_chez.py` 要求同一 JAR 的公开程序逐项报告和一份冻结 Chez 运行时，其执行单独跟踪。[文件选项矩阵](evidence/jvm-languages-561764f-r01-file-options.json) · [执行进度](progress/PROJECT_TODO.html)

## 2026-12-05 可定位双向文本端口在 EOF 后增长

唯一上游 `../languages/parrot-scheme-jvm` 在提交 `3e3e5afe1ebcd78b10c03d2f95a9ff8bcbc45fac` 的快照含 453 个文件。与 `eb32ecf7` 的完整快照逐项比较，变动的是 `CustomPorts.java` 和 `DuplexPortTest.java`，其余 451 个文件内容一致，路径和模式均一致。[逐文件清单](evidence/jvm-languages-3e3e5af-r01-inventory.json)

可定位的自定义文本双向端口在预读前向宿主取得位置标记。即使回调读到 0 个字符，JVM 也保留标记。消费 EOF 时移除该标记。切换到写入时，只要还有待读字符或位置标记，就通过宿主回调重新定位。这样，程序可以在空文件上预读 EOF，保存位置，追加字符，再回到原位置读到新增的文本。Rust 的位置标记队列、`port-position` 与写前定位现在遵循同一规则。[Rust 回调实现](../crates/scheme/src/custom_ports.rs) · [位置查询实现](../crates/scheme/src/ports.rs)

修正前，Rust 返回 `(#t #<eof> "ABC" #<eof>)`。迁移用例校验修正后返回 `(#t #\x41 "BC" "ABC")`，并独立检查底层文件为字节 65、66、67。std 配置使用内存文件系统和磁盘临时文件，no_std 核心配置使用内存文件系统。两种配置各通过 7 个双向端口用例。新 JUnit 含 1,371 个方法，原版和独立确定性参考均零失败、错误和跳过。[原失败](evidence/jvm-languages-3e3e5af-r01-ports-before.json) · [std](evidence/jvm-languages-3e3e5af-r01-ports-after.json) · [no_std](evidence/jvm-languages-3e3e5af-r01-ports-nostd.json) · [原版 JUnit](evidence/jvm-languages-3e3e5af-r01-original.json) · [确定性参考](evidence/jvm-languages-3e3e5af-r01-reference.json)

## 2026-12-05 从解包目录运行示例和升级调用方

提交 `eb32ecf7` 修改 SDK 说明、示例说明、示例检查器、制包脚本和发布校验，共 5 份文件。与 `b00b658d` 相比，新增示例检查覆盖尾调用求和，从解包目录读取输入，语言核心和 JUnit 方法未变。Rust 源码包随附 12 场景检查器。两种 JVM 构建各通过 1,370 项 JUnit。Rust 两次独立制包的归档逐字一致，空缓存解包的 std 3,269 项与 no_std 含宿主元数据 2,722 项逐名通过。[源码包回归](evidence/jvm-languages-eb32ecf-r01-sdk.json)

同一份使用旧 SDK 编译的 Java 客户端，依次加载旧版、新版、旧版 JAR。Rust 的 CLI 路径复用同一个旧宿主可执行文件，三次仅替换独立 CLI；静态嵌入路径用同一源码针对各版 SDK 分别链接。三个场景均核对运行制品摘要、退出码、输出和每阶段的全部历史文件。旧版回退后成功读取新版写入的状态。首次运行因相对路径处理错误在准备阶段退出。[首次报告](evidence/jvm-languages-eb32ecf-r01-upgrade.json) · [9 阶段复验](evidence/jvm-languages-eb32ecf-r01-upgrade-r02.json)

## 2026-12-05 聚合入口与仓外 SDK 升级

用提交 `e8a71a10` 对照两个原样聚合入口。默认 256 MiB 下，直接入口运行 8,901 项，eval 入口运行 8,926 项。两个入口的标准输出、错误输出和退出状态分别与 JVM 一致，各报告 7 项套件差异。修正前直接入口完整运行需要累计分配 279,402,746 字节，修正后的测量副本在默认配额下为 264,153,074 字节。正式 CLI 的双端报告保留上游失败全文。[双端原始输出](evidence/jvm-languages-e8a71a1-r03-external.json)

后续源码快照 `b00b658d` 包含 453 个文件。相对 `e8a71a10`，核心语言源码、JUnit 方法和外部 R6RS 输入逐文件相同。`docs/VERIFICATION.md` 增加 SDK 升级说明。新增的 `tools/verify_sdk_upgrade.sh` 用旧 SDK 编译一次 `SdkUpgradeClient.java`，让三个独立进程按旧版、新版、旧版加载 VM。调用方核对实际 JAR 身份，并通过 Scheme 文件端口读取前一阶段记录、写入累积历史。该验收需要单独运行，语言回归计数不含这个仓外调用方。[上游用例](https://github.com/zshuo336/parrot-scheme-jvm/blob/c1eed15be30b5da0ffdeab2c128f5baec6172d8f/testkit/java/parrot/lang/scheme/testkit/SdkUpgradeClient.java)

## 2026-12-05 精确实数换底对数

本次冻结指定上游的提交 `e8a71a10`。451 个文件中有两个文件相对 `8f583689` 改变，分别是 `NumericLibrary.java` 和 `LogarithmBaseTest.java`，无新增或移除文件。提交前工作区快照和提交后干净快照的源码归档 SHA-256 均为 `189205f1bf36a1b6058b2e5db725e2468b106519ac8fe4e5284d48055bcf2a5f`。

旧 Rust 会先把两个接近 1 的精确数的自然对数各自舍入成 binary64。用 `d=10^-400` 计算 `(log (+ 1 d) (+ 1 (* 2 d)))` 时，两个舍入产生的零使结果成为 NaN。新 JVM 的 `logForDivision` 在对数的绝对值小于最小正规数且输入不等于 1 时保留精确的有理偏移。Rust 的 `log_for_division` 使用相同条件，先求商再舍入。原有复数主值分支继续处理负数和显式复数。

新增的两条断言核对 12 个结果，覆盖正负偏移、相同参数、最小次正规数的舍入边界、负零、正负无穷和 NaN。原 Rust 两条均失败，修正后在 std 与 no_std 均通过。原版和应用独立数学补丁的 JVM 均通过该提交的全部 1,370 个 JUnit 方法。[修正前](evidence/jvm-languages-e8a71a1-r01-before.json) · [std](evidence/jvm-languages-e8a71a1-r01-fixed.json) · [no_std](evidence/jvm-languages-e8a71a1-r01-fixed-nostd.json)

## 2026-12-04 当前 JVM 来源与端口

当前对标目录为 `../languages/parrot-scheme-jvm`。本次工作区干净，提交 `8f583689`，451 个文件。源码根目录下的 `core/src/main/java/parrot/lang/scheme/` 包含 `Engine.java`、`Compiler.java`、`Reader.java`、`Ports.java` 和 `CallbackDatumReader.java`。原版及独立数学修正版各通过 1,369 项 JUnit。版本身份由[JVM 来源配置](../compat/current-jvm-source.json)固定。

文本和二进制自定义输出端口的回调可以观察缓冲区身份、起点和请求长度。用非零起点、部分写入、重复回调和非 BMP 字符检查两端行为。对字符串输入端口和逐字符回调输入端口，先读取一个合法 datum，再比较 16 种错误的条件类型、端口身份、完整消息及下一字符。两个入口的错误消费行为分别与 JVM 输出核对。[32 个实际预期](../crates/scheme/tests/fixtures/port_count/read-failure-cursor.expected)

原样 Racket 套件的两项独立入口仍报错。异常入口要求特定实现的消息拼写。端口入口有四次将文本端口位置与整数相比较，而 R6RS 允许其位置为非整数对象。另外两次源自测试回调把 `(substring str start count)` 的第三个实参作为长度使用。该例在 `start=2,count=1` 时向 `substring` 传入逆序边界。原套件和失败输出保留；两种 VM 的这些入口输出逐字相同。[R6RS 端口位置与自定义端口](https://www.r6rs.org/final/html/r6rs-lib/r6rs-lib-Z-H-9.html) · [R6RS 字符串](https://www.r6rs.org/final/html/r6rs/r6rs-Z-H-14.html)

## 2026-12-03 实数反三角函数的精确分支

对比两次工作区快照，372 个输入中只有 `NumericLibrary.java` 和 `ExactComplexRangeTest.java` 发生变化。原始 JVM 和保留确定性数学补丁的参考分别通过 1,344 个方法。两个新增方法已迁移到 Rust 的 `java_numeric_representation` 套件。[原始 JVM](evidence/inverse-circular-20261203-r01-junit.json) · [独立参考](evidence/inverse-circular-20261203-r01-reference.json)

旧 Rust 在两个新增用例上都失败。当前实现对接近 ±1 的精确输入先计算有理数偏移，再缩放求平方根，保留次正规结果。实数与显式虚部为 ±0.0 的复数分别沿各自的分支求值。280 个表达式在原始 JVM 和 Rust 上逐项比较数值类型及两个分量的 binary64 位，NaN 比较类别，全部一致。[修复前记录](evidence/inverse-circular-20261203-r01-before.json) · [双端输出](evidence/inverse-circular-20261203-r01-comparison.json)

## 2026-12-03 未提交工作区与离线 SDK

取样时上游位于 `b6aed900`，所选路径有 46 条工作区变更。372 个输入含未跟踪的双向端口测试。采集前后核对文件名及内容，远端解包后再次核对逐文件摘要。快照中的 core、cli 共 1,342 个方法全部通过，4,387 个断言登记点及测试方法正文与当前 SDK 的 JVM 参考一致。[工作区 JUnit](evidence/upstream-worktree-20261203-r01-junit.json)

两个数学实现文件包含既有策略差异。向工作区副本应用已批准补丁的对应部分后，两份文件的摘要均与参考一致。上游的六份示例与库文件也与 SDK 一致，两端 CLI 在解包的 SDK 上执行了全部示例场景。范围外的四份 业务探针已在报告中逐名登记。[源码与行为对照](evidence/upstream-worktree-20261203-r01-comparison.json)

通用宿主及混合方法共 74 个通过。暂停后取消的 14 处断言已与 Rust 源码逐行关联。Rust SDK 与工作区 JVM 通过公开授权对象对照了 266 组 trace ID，覆盖 C0、C1 控制字符、补充平面字符及 512 个 UTF-16 单元的边界。[宿主 JUnit](evidence/upstream-worktree-20261203-r01-host.json)

## 2026-12-02 标量与端口快照

本次活动工作树相对其提交有 34 个范围内文件变化。与精确除法参考相比，17 个文件的内容再次变化。审查以独立补丁叠加 12 个核心文件，并对宿主目录的 23 个 Java 文件核对摘要。各文件的前后 SHA-256 见[增量清单](../compat/jvm-scalar-ports-20261202.json)。

- `Value`、`Ports` 增加字符串标量快照的复制前预算，端口存储再单独登记。Rust 在复制前登记 `16 + 4 × 标量数` 字节，以可失败的容量预留创建一个标量缓冲区，再交给端口。变更前四个分配失败子进程全部终止，修复后主机和 AArch64 仿真的 16 次注入均能在原 VM 上继续求值。JVM 直接探针验证了 8 个预算边界。[故障及预算证据](evidence/input-snapshot-20261202-r01-injection.json)
- `Value.Int` 和 `Primitives` 集中检查 32 位有符号整数边界。`AsyncStreamPorts`、`CallbackDatumReader`、`CallbackTranscoded`、`PortOperations` 改用相同的精确转换。`Primitives` 同时改为按 Unicode 标量比较字符串。`BytevectorLibrary`、`Printer`、`TextCodecs` 和 `Ports` 改用标量遍历，包含 UTF-32 端序、Latin-1 错误模式与 CRLF、CRNEL 的输出。`HostIO` 保留空输入流，`Bootstrap` 分块读取同一启动资源。[原始 JVM 方法](evidence/scalar-ports-20261202-r01-junit.json) · [共享程序](evidence/scalar-ports-20261202-r01-shared.json)
- `HostRegistry` 的跟踪标识、`UiLeaseCoordinator.Identity` 的任务与重试标识共用 `PlatformText` 的控制字符判断。最新源码与 Rust 公开宿主入口分别核对 49 组标识和代数输入。`UiQueryDriver` 的设备节点句柄及 `UiQueryLibrary` 的 UI 超时、坐标和设备动作属于既定设备扩展范围。[宿主身份实测](evidence/input-snapshot-20261202-r01-host-identity.json)

## 当前提交的实现范围

本节历史审查的原版提交为 `b6aed900c0e5ee1ca5f5ee3bfbd7f72272ff048e`。以该提交的 Git 归档和原版 JUnit 来源清单为输入。历史逐文件记录只有在当前文件摘要仍相等时才可沿用。五个变化的核心类、六个通用宿主类以及一个混合类分别记录当前摘要、方法、Rust 文件和执行依据。16 个设备专属类逐名登记。归档中出现新类或删除旧类，均需重新裁定。[当前实现清单](../compat/jvm-current-file-review.json)

混合类 `UiLeaseCoordinator.Identity` 是通用注册表的身份参数。核对任务标识、重试标识、代数和引擎绑定。设备读写租约、窗口状态及节点句柄在设备扩展范围。Java 用 UTF-16 表示任务、重试和跟踪标识，接受最多 512 个 UTF-16 单位并拒绝空串及 ISO 控制字符。Rust 的输入类型保证有效标量，通过 `encode_utf16` 计算长度。引擎身份来自实际 Engine。两端的构造器在 49 个边界输入上对照预期，含 256 和 257 个补充平面字符，以及代数的有符号整数边界。[身份对照](evidence/current-host-identity-20261127-r01.json)

复现该历史批次时，在指定远端用 `tools/audit_current_jvm_sources.py --historical-reference` 执行复核。`--junit` 指向原版报告，`--frozen-review` 指向按本文档生成的冻结审查报告，`--sdk` 和 `--identity` 指向同一 Rust 源码的 SDK 和身份对照，`--report` 必须使用新的输出路径。报告逐名列出沿用、增量和设备专属文件。预算与物理内存失败仍以各专项的正式证据裁定。

## 展开模板的定义来源表

在 `syntax-rules`、`identifier-syntax` 和过程变换器的编译入口，`template_references` 保存自由引用所属的定义区域。端侧复审发现两处累计预算遗漏。遍历宽模板没有登记工作量，复制长来源键及区域向量也没有登记字节数。一个键长 4,096 字节、含 2,048 个区域的来源与 512 个同键符号即可复现。旧实现归还含有正确来源的表，但两种累计开销都记录为零，优先级高。[旧版失败](evidence/template-tables-baseline-20261127-r01.json)

修复在复制前检查来源键及区域向量，并在遍历节点和查找键时检查取消与工作额度。找到同键已有来源后略过重复构造。若第一次出现的标识符没有有效来源，后续有定义的同名标识符仍可建立首条记录。低额度拒绝、用新额度重试和有序选取均有定向测试。该结论限于来源表；另一个函数 `collect_identifiers` 维护绑定和省略号表，绑定解析中的临时字符串、比较工作及物理分配失败仍归 T02-02、T04-04。[专项](evidence/template-tables-focused-20261127-r01.json) · [双配置候选](evidence/template-tables-merged-20261127-r01.json)

## 交互编译的宏槽表

复核的是与 JVM 展开器绑定身份对应的 Rust 存储行为。旧版 `Realm::clone` 和 `phase_call` 会克隆整个宏槽向量。元素中的变换器已经共享，但克隆向量仍会为每个槽复制一个句柄。长时间保留宏的会话会在下一次提交中承担与历史槽数成正比的开销。这是端侧累计资源合同中的高优先级问题。

在真实 `compile_interaction` 入口，夹具用正常语法定义第一个宏，再把表扩到 65,536 个槽以隔离会话绑定表的开销。旧版执行只读宏调用后存储地址改变。追加新宏时分别给 256 KiB 的分配额度和 32,768 单位工作额度，两个应拒绝的提交都成功。首次字节用例采用 32 KiB，普通编译开销过早触发拒绝，校准后保留了两次原始记录。[校准前](evidence/macro-slots-baseline-20261127-r01.json) · [校准后](evidence/macro-slots-baseline-calibrated-20261127-r01.json)

修复使空表按需分配，快照和展开器共享只读表。六处写入都在首次复制或扩容前检查累计字节与工作额度。共享表的复制每 64 个槽检查取消，复制完成才发布新表。测试验证旧宏身份、拒绝后的原会话及重试成功。向量容量申请失败时返回资源错误。稳定 Rust 的 `Arc::new` 控制块和错误本身仍可能需要分配，物理 OOM 终止与恢复继续由 T04-04 验收。模板绑定和来源表的收集另列在 T02-02。[修复专项](evidence/macro-slots-focused-20261127-r01.json) · [完整候选回归](evidence/macro-slots-merged-20261127-r01.json)

## 11 月 27 日工作树与 SDK 对照

本次读取上游提交 `b6aed900c0e5ee1ca5f5ee3bfbd7f72272ff048e`。在 core、cli、host-api、模块 POM、testkit/java 和 testkit/r6rs 范围，364 个既有输入的文件名和 SHA-256 与上一快照一致，其中有三个已登记排除的 业务图片探针。examples 中的五个程序和一个库另行固定摘要。先前的 SDK 只复制顶层 `.ss` 文件，遗漏了 `tail-sum.scm` 和示例库。新归档从空 Cargo 缓存构建，两端真实 CLI 在解包目录各执行七个场景。[核对报告](evidence/shared-examples-offline-20261127-r01.json)

资源复审区分了以下实现位置与可观察后果。

- `compiler/syntax_case.rs` 的 `with_syntax` 在复制模式、输入和正文前调用 `copy_work::forms`，并在向量增长前调用 `reserve_slots`。先前记录的六个包装开销反例已有固定修复证据。[专项对照](evidence/focused-syntax-wrapper-20261127-r01.json)
- `compiler/realm_bindings.rs` 的冻结名和词法区域使用共享快照。`compiler/user_libraries.rs` 在实际复制已缓存的导出项前，按名称长度及导入阶段整数的实际位宽计费。正式 SDK 通过了 4,236 个迁移登记点及 1,095 个双 VM 程序。[正式语言复验](evidence/realm-exports-language-20261127-r01.json)
- 同一正式 SDK 中，`compiler.rs` 的 `Realm.records` 仍在克隆会话时深拷贝记录描述符，导入别名也会复制类型及构造描述符。用两个 65,536 字节描述符复现了只读提交额外申请及低额度未拒绝。首次修复仍遗漏重复导出时的文本比较工作量。两次失败都已登记到 T02-02。[初始失败](evidence/realm-records-baseline-20261127-r01-failed.json) · [比较工作失败](evidence/realm-records-comparison-20261127-r02-failed.json)
- `compiler/syntax_rules.rs` 的 `collect_identifiers` 及 `template_references` 在遍历模板时构造绑定和来源表。`compiler/expansion.rs` 在展开器调用前后复制宏槽向量。它们位于本次记录表修复之外，T00-04 和 T02-02 仍须核对累计计费、取消与回滚。
- `resources.rs` 通过 `Arc::new` 创建账本，`error.rs` 通过 `Box::new` 和 `Arc::new` 附加位置或原因。Cortex-M7 分配器拒绝 1,024 字节请求，终止状态为 1，运行时诊断显示 0 字节。该批次覆盖终止路径，T04-04 仍需分别验证其他分配失败及恢复策略。[固件终止证据](evidence/mcu-oom-realm-exports-20261127-r01.json)

## 2026-11-27 的 Reader 与资源边界

前一轮读入树批次核对了 352 个工作树文件。11 月 27 日复核相同路径时，Reader.java、CallbackDatumReader.java 和 R6rsReaderGrammarTest.java 三个摘要变化。新补丁先验证三个父摘要，应用后再次核对全部参考文件。原始新增方法检查 6 个非法输入和 2 个合法输入。直接 Reader、字符串端口和回调端口均在范围内。远端新版 JUnit 执行了 1307 项，失败、错误、跳过均为零。

- **端口错误恢复，已复现。** Java 两个 Reader 在确认独立的点后、消费点之前拒绝向量。Rust 的直接 Reader 已在这一位置报错，原回调实现则继续读取尾部，导致捕获读取异常后观察到 EOF。修正触发顺序，检查端口身份、词法/读取条件和点仍可读取。正规列表中的点、十进制开头的点以及省略号保持原语义。[上游增量](../patches/jvm/reader-dot-20261127.patch)
- **读入树复制，已修复。** 库注册、程序提交及 Inspector 原先会复制整棵或部分带位置的数据树。50,297 字节载荷的分配计数在旧源双配置各复现四项，修改后读入树由编译器借用。该批次完整迁移 4236 项，双 VM 1081 项及工程 24 项通过。[修复报告](evidence/located-input-20261126-fixed-r02.json)
- **宏模板预算，已复现。** 空省略号匹配仍须扫描模式。旧实现扫描 128 个子模式可以绕过 12 单位工作限额，收集重复变量引用和输出空向量也能绕过 32 字节分配限额。修复将模式变量按借用传递，在模板与路径向量增长前预留额度。[宏规则实现](../crates/scheme/src/compiler/syntax_rules.rs)
- **仍需边界验证。** 模板生成标识符时构造名字与绑定，with-syntax 包装复制模式和输入，交互提交会复制 Realm 的其余映射。物理低内存另涉及创建账本的 Arc、错误文本和附加位置的 Box。分别归 T02-02、T04-03 和 T04-04。当前批次验证了指定容器和端口行为，这些路径的预算、暂停和物理拒绝仍需逐项实测。[语法包装](../crates/scheme/src/compiler/syntax_case.rs) · [账本](../crates/scheme/src/resources.rs) · [错误构造](../crates/scheme/src/error.rs)

使用 `--reader-update` 在 11 月 26 日运行时参考上追加此次 Reader 增量。`--runtime-update` 仍可重放前一版参考。

## 2026-11-26 复审进展

下列文件段落保留最初阅读时的发现与疑点，不表示这些缺陷今天仍开放。冻结348文件
及68个实现文件不变；当前唯一正式参考补丁为
`patches/jvm/assert-deterministic-math-20261124.patch`，不能叠加旧独立补丁。

后续已修复并重放Reader词法/位置、CLI转义hover/参数、格式化Unicode、普通数学确定性、
复数溢出、宏输出单次限额、局部语法128绑定、库解析累计额度、记录/条件身份及原生
回调执行入口等发现。宏预算父源403义务/748声明/39发现追踪零开放，4236迁移、
1071差分、24工程通过；这些数字属于固定父源，不继承为后续VM变化的完整验收。

最新控制快照修复已合并，独立std2524/no_std2076和双配置七回归成功，合并主源的
完整验收继续。检查器十组复审确认展开文本和绑定关系；`generate-temporaries`的新鲜
名字拼写未指定，JVM每次随机UUID，必须核对结构、绑定及互异，不能要求跨运行逐字
一样。过严夹具失败保留，未通过改语言名字或放宽普通展开文本掩盖差异。

仍需完成当前主源完整矩阵、最终平台、全部预算工作区及物理OOM和暂停边界收口。
已读文件数、测试迁移数和有限边界复验分别记录，不能单独证明工业交付。

## 口径

冻结基线有68个Java实现文件：core 60个、CLI 8个。348是全部冻结文件数，包含测试、资源及文档，不能代替实现文件数。本文记录文件级阅读与Rust对照；原始JUnit、迁移测试、748条标准声明的复审属于独立证据，均不能自动关闭文件审查。

本轮已通读CLI八个文件及核心六十个文件并对照下列Rust路径，共68/68。这里的“已阅读”不表示无缺陷、所有输入等价或任务已验证；已确认缺陷、待复现疑点和资源边界仍须按各自退出条件逐项验收。

## CLI 八文件

### ApiCatalog.java

冻结摘要：`f2ce2a0562ec412076697f9e852a6d50768cf0ac95f9b757e26bb15337ab3c64`。

对照`crates/cli/src/api_catalog.rs`。覆盖运行时导出按library/kind归并、四个非聚合库例外、冻结声明中的名称提取、原始UTF8摘要、748个声明计数、JSON及Markdown输出。JVM使用TreeMap/TreeSet，Rust使用BTreeMap/BTreeSet；声明文本和来源URL从冻结资源读取。构建时嵌入资源与运行时classpath资源的差别属于打包策略。资源损坏分支不等价于正常安装路径，继续由打包测试验证。

### Interrupts.java

冻结摘要：`5067f06b56395201e9c3c81cd5cc7d165d56ff97d918e3f462b0c1c1ab8f2e44`。

对照`crates/cli/src/repl.rs`。覆盖反射式安装、handler仅请求取消、对象代理方法、安装不可用时降级、close恢复原handler。Rust Unix使用signal-hook设置共享取消标志，reset后重新绑定，Drop注销。JVM非标准信号API可选，Rust非Unix没有相同终端信号后端；不把Linux四场景成功当跨平台终端保证。已有真实SIGINT专项覆盖首提示符、reset和首次宏展开。

### JsonIO.java

冻结摘要：`901284c8d62259aafd250f0a05199558d3c49f6a4baa87e246d6370d0ca8f6ee`。

对照`crates/cli/src/json_io.rs`。覆盖严格单JSON值、重复字段、深度128边界、BigDecimal与任意精度JSON number、8192字节ASCII头、Content-Length去重及1至4194304字节范围、截断与完整帧JSON错误的恢复区别、严格UTF8及写后flush。Rust只在完整帧后将编码或JSON错误分类为Parse，帧边界错误终止会话。既有测试和专项核对这些边界；对任意合法数字词形序列化的字节级等价仍不能由解析语义相同推导。

### LanguageDocument.java

冻结摘要：`3f52e851baec3c8c61ddc64b112fa6b39b5d616509783bb6be3f5cc1ef875441`。

对照`crates/cli/src/language_document.rs`。覆盖原文身份、UTF8到UTF16映射、CR/LF/CRLF、索引节点额度、来源化诊断、scope/reference/binding、定义预声明、lambda/case-lambda、各let形态、do、guard、模板深度及quote。两端静态索引均不执行宏，对syntax-case及生成的记录绑定采取保守跳过；这不是完整编译器索引。JVM offset的int加法可能溢出，Rust checked_add拒绝；非法位置属于工具输入边界，不能通过复制溢出来对齐。引用需要保留Reader解码的名称，Rust目前只保留span和target，见下述hover问题。

### LanguageServer.java

冻结摘要：`56e0e15875f5f6bd478c5d6b7e95ea9078ae550d252d22db017b455b8d69018e`。

对照`crates/cli/src/language_server.rs`。覆盖JSON-RPC类型/id校验、initialize/shutdown/exit状态、请求与通知区别、全量文本变更与过期版本、32文档/8Mi UTF16/100000节点工作区额度、拒绝更新后清理旧索引、completion/definition/hover/symbol/formatting、诊断版本及摘要。Rust解析协议integer明确限制i32。新增可疑差异：hover用原始源码子串查目录，而JVM用Datum.Symbol.name；含十六进制转义的合法标识符可能返回null或错误的本地名称，待双进程反例。

### Main.java

冻结摘要：`417b072bb20a33985a6794cdabb5a3ffbd79344b7d1c1dd94305d881a5af842b`。

对照`crates/cli/src/lib.rs`、`main.rs`及`diagnostics.rs`。覆盖特殊单选项、参数分界、tool冲突、指令/work额度、256库上限、规范路径去重、1MiB文件及16Mi UTF16总量、严格UTF8、批处理/REPL/工具分派、编译器副作用提示、退出状态、返回值打印、输出失败和来源诊断。发现待复现的选项差异：Rust未实现--help，拒绝JVM允许的单短横前缀文件名，--no-prompt后--repl会重新打开提示符；重复库和读取顺序、库数量和合计源码额度也需直接比较。Rust独有-e/标准输入模式不作为JVM共有模式的等价证据。

### Repl.java

冻结摘要：`343229791657be13bfc2c051a9127660990752a7b3e0f83069f38d62d4c87abb`。

对照`crates/cli/src/repl.rs`。覆盖输入缓冲及不完整EOF、abort、256条历史、调试泵、waiting、退出值、所有命令及别名、reset保留预算和更换取消身份、帧选择、作用域查找、来源/展开/错误、trace去重、信号清理。JVM等待工作100ms，Rust等待1ms是宿主调度差别，不是Scheme值语义。JVM表达式缓冲限额使用UTF16，Rust当前先用UTF8计量；需要独立核查实际Reader字节限额是否更早拒绝以及错误优先级，不能仅凭实现不同判定可观察差异。

### SchemeFormatter.java

冻结摘要：`8e447032a0ff813f5b89c1bb5c6c567f16abdbeb294e10823f02d9893312d767`。

对照`crates/cli/src/formatter.rs`。覆盖格式化前后Reader验证、字符串及块注释内原样保存、字符字面量、闭合括号缩进、六种物理行尾、1Mi UTF16输出及解析预算。JVM用Character.isWhitespace，Rust字符token跳过用char::is_whitespace，两者对NBSP等字符不同；需构造合法字符后接Unicode分隔的独立反例，确认是否改变后续行缩进。两端都有轻量状态扫描，datum注释与转义标识符里的分号不能假设已被完整词法建模。

## 下一验收

先保留本轮工程候选，再对hover与选项建立双CLI独立预期矩阵；失败原件、修复后报告和新增直接回归分别登记。上述潜在问题在复现前不计已确认缺陷，在回归前不计已修复。继续对core六十文件逐项补充；不能因这八文件记录完成而晋级T00-04。

## CLI 修复验收

双CLI第一批16场景为5/16，Java全部符合独立预期，Rust五种转义hover及六种参数边界失败。原件为`cli-boundary-20261124-r01.json`，首次误关联文档任务T06-01，随后以scope-corrected批次更正到T00-04、T02-05及T02-06，复用原件不重复计数。

Rust引用现在保留Reader解码后的名称，hover继续使用原始span；所有文件命令在执行前共享源码读取及库规范路径去重、数量与总源码额度校验。增加--help，保留--no-prompt对后续--repl的作用，并允许单短横前缀文件。修复后的独立矩阵扩展到18/18，包括16Mi UTF16总源码额度等于与越界；直接回归六项参数测试和一项七种名称测试全部通过。报告仅覆盖这些场景，Formatter Unicode扫描、非法位置溢出和其他候选问题仍不归为已修复。

## 核心十文件

### Binding.java

冻结摘要：`ce3898247da3c77a5460ea7a9ce6df250c9f21b14a96f139ee69c67fecf7bd88`。

对照`crates/scheme/src/compiler.rs`的IdentifierBinding、DefinitionReference及Realm解析，以及库环境的别名元数据。JVM绑定对象共享身份，导入方权限不存放在绑定身份内；Rust通过独立key和环境元数据表达同一关系。赋值来源、transformer和record信息需要保留在编译上下文；字符串名称相同不能取代自由/约束标识符身份比较。现有展开绑定测试覆盖使用过的关键字、transformer自由引用、前向literal及失败编译不污染后续eval；这不是对全部Compiler调用者的审查结论。

### Datum.java

冻结摘要：`7f38e216aa28577f20e01ede8f3633a010d36081698864616cb73f6cab7eb22e`。

对照`compiler.rs`的Datum/Identifier及`syntax.rs`、`vm.rs`的导入转换。覆盖普通datum与语法datum分层、toValue的容器复制与可变性、Form点尾归一化、Vector不可变快照；Symbol的name/key/boundKey、introduction、origin、lexicalScopes、retained reference及sameMarks逐支阅读。JVM Symbol.equals只按名称判断，不用于代替卫生身份；Rust普通Symbol与Identifier分型，临时key含VM owner和计数器，同名datum->syntax保留原标识符。已有保留输入、词法替换、临时标识符及datum roundtrip独立模型；深层contextual递归、所有分配前计费及系统OOM仍在后续资源审查范围。

### ResourceLimits.java

冻结摘要：`63793e5c288996e088f0c79096b8bd7bc4d526a58cc3e4ab362a99f76937f6b5`。

对照`resources.rs`。核对256Mi累计allocation、16Mi source、32Mi snapshot与十亿work默认值，allocation/work必须正，source/snapshot允许零但不超过allocation。Rust无负数的u64字段在类型层拒绝负值，公开有符号构造合同另有静态验证。Rust允许超过Java long上限的无符号宿主额度属于Rust扩展，标准语言不会读写该字段；不能把宿主类型不同误记为语言数值塔不同。

### ResourceBudget.java

冻结摘要：`933c4b9996eca39e4a3a724d28f2769e515c866fbe9d32a596a9619f8305add8`。

对照`resources.rs`及`vm.rs::attach_budget`。覆盖三域reserve先全部检查再提交、按remaining减法避免溢出、源码身份费用、snapshot共用allocation、work累计和GC不退款。JVM ThreadLocal scope有所有者、LIFO和幂等close；Rust用显式Arc账本，std为Mutex、no_std为spin::Mutex，允许整体VM所有权转移，Engine/Fiber合同另外限制。source_shape还收取UTF16遍历work；两端不同的实现操作数不能据此推导每个耗尽指令位置完全一致。已有原子失败、u64边界、容器构造前预留及独立owner测试；Arc::new及错误String等仍可能不可恢复OOM。

### RuntimeChecks.java

冻结摘要：`513ce508330b64264f5c57b7c62889f99076d6fa2546d6c65d647617c67beeeb`。

对照`Vm::charge_work`、`Cancellation`和长循环调用点。JVM执行原语前先看cancel再收work，source supplier提供活动来源，回调与清理不继承执行线程检查；嵌套scope必须由原线程LIFO关闭。Rust显式传token和账本，charge_work同样先检查token及VM cancelled，再收累计额度。已覆盖计费前取消及失败后恢复；单个检查点正确不保证所有长原语都具备所需暂停粒度，长操作时延验收仍开放。

### RuntimeCosts.java

冻结摘要：`15c175ee55d15664e33e309909529de0b563d785bfd66abe712f8e088dee360b`。

对照`runtime_costs.rs`。核对整数外部算法进入前的4*w*w工作与32或256+128*w分配估算，Unicode转换/正规化分别8/64倍work及64/256倍空间；Rust饱和计算避免乘法回绕，并在调用operation之前预留。JVM使用BigInteger.bitLength，Rust使用任意精度数的幅值位宽，有符号边界及有理数需结合具体调用者判断，费用不是系统实际驻留字节。已有独立回调次数为零的预留失败测试；不能把预留估算当第三方算法可抢占或可恢复系统OOM证明。

### HostOutcome.java

冻结摘要：`507816a69cd57a2054ee0d68a40eabd53236fd30df90ee58dbd47233995cff05`。

对照`pending.rs`及native边界。JVM Done复制并校验不超过4096个非null值，Failed/ Pending拒绝null；Rust用Result<HostOutcome>表达失败、Done(Vec<Root>)和Pending(token)，null由类型排除，所属VM验证及4096值限额在边界执行。Root保留对象身份，回调传入Datum是Rust额外的所有权通道。已有错误传播、零/多值、外VM/陈旧句柄及超限场景，接口形状不要求逐类机械复制。

### PendingToken.java

冻结摘要：`a13f7a72cba71aba299810b3ab58bbf17b50e5a2795851fe653d8b6be67d15a1`。

对照`pending.rs`、VM恢复与Engine分派路径。覆盖PENDING的单次完成竞争、接受前和CAS前的截止时间、迟到计数、完成不可变、dispatcher单次retire、取消只对取消/超时/放弃运行、close始终尝试、清理失败集合及计费暂停。Rust用Mutex在同一临界区发布结果，Arc身份区分engine/fiber/generation；回绕时钟采用elapsed差值，时限同为long最大值四分之一。retire为crate私有，只在owner路径执行，panic保存原载荷向宿主传播。已有竞争、回绕、迟到、重复、过期、同VM恢复与双清理失败测试；没有宣称枚举全部线程交错。

### InstructionSet.java

冻结摘要：`587d1614e9bb84b3e4653a56976dbbd72ad05b80083211581573ffc6158b3500`。

对照`instruction_set.rs`和Compiler::Op。逐项核对版本、不可变目录、栈束/单值效果、条件分支单值检查、初始化一次、tail-transfer及动态宿主能力边界。Rust有24个自身指令与Java不同，属于用户要求的定制VM；语言效果、验证及动态能力检查必须一致。枚举到目录由穷尽match约束，直接测试按每个真实Op代表确认一一覆盖、唯一性与稳定返回。版本1只描述本实现的诊断合同，不承诺跨VM二进制字节码兼容或外部导入。

### Bootstrap.java

冻结摘要：`920ea99f703a00d42df68b76f420229cc3d84e40ddd6cc8275bcc4740cd5572b`。

对照`stdlib.rs`、`stdlib.ss`和`vm.rs`初始化。JVM静态初始化从classpath编译固定bootstrap.scm，显式列出导出；Rust构建时嵌入源码、初始化后仅将标准导出转入公开全局，再清空初始化结果和统计并GC。受信任bootstrap不消耗或放宽用户语法限额，独立测试已覆盖。bootstrap算法内容由标准声明及各专项复审，本文只关闭加载器本文件的阅读记录，不能替代全部Scheme辅助库分支审计。

## 宿主、调试及源码七文件

### HostIO.java

冻结摘要：`dc7a85d2dc7651e0dfe7ab84af6c5c4017bbab6bdcbe10d6f28692a5cbab5ef3`。

对照`host_io.rs`、`async_io.rs`及`utf8_capture.rs`。核对借用流不关闭、每个会话独立取得所有权通道、正超时及单调时钟上界、输出/错误流别名只最终刷新一次、UTF8未完成片段跨调用保留及结束替换、双流刷新失败仍尝试后者并保留首错误。Rust用HostIo trait和Arc传递共享身份，owned_channels仅在std开放；JVM工厂抛错时负责部分构造的清理，Rust工厂的所有权合同亦须由宿主遵守。既有宏共享会话、逐字节写/刷新和结束错误专项覆盖可观察路径；不能把借用同步流的可取消检查当作阻塞宿主read可抢占保证。

### HostCallContext.java

冻结摘要：`8f47374bba02c801ae5adbc4eb3b9eb04f47cbbe96128d6467d89831a7bb9e36`。

对照`native.rs::NativeContext`及`pending.rs`。核对每次调用最多注册一个pending、取消后拒绝注册、operation单调身份及返回后的上下文不可继续使用。Rust通过可变借用生命期限制调用上下文，返回后不能安全保留NativeContext，不需要Java sealed字段；token可独立完成，但恢复仍由owner分派。Java检查原dispatcher线程，Rust上下文不暴露独立线程注册入口；VM整体所有权转移属于另一个合同。已有重复注册、返回错误token、回调递归、超时/取消及陈旧身份测试；这个文件的审查不替代Engine全状态机审查。

### Inspector.java

冻结摘要：`9242011c21de3368dcee60fc450e936381d8e45fed6e8a4d68bb71aa3b476c0e`。

对照`debug_render.rs::Inspector`及`debug.rs`公开入口。核对128节点、深度5、32768 UTF16输出、vector/record/hashtable最多32项、环和共享引用标记、端口状态，以及不调用Scheme访问器或用户哈希过程。Java按对象身份编号，Rust受管对象用稳定槽身份，立即字符用引用位置区分；立即值没有Java分配身份，不能从语言eqv?等价推出调试编号逐字节等价。Rust还对最终文本硬截断，而Java只在节点进入前检查长度，长record名称可超过阈值；这是明确的调试合同差别，需独立边界矩阵决定对齐方式，尚未登记为已修复。

### DebugPreview.java

冻结摘要：`9afd02122d14aa7892ede638675d2cec63290286acaac33ec8291a1235767123`。

对照`debug_render.rs::Preview`。核对512 UTF16截断且不拆补充字符、509预留、128节点、深度16、pair/vector环标记、64字节与128字符前缀、大于128 UTF16的symbol摘要、1024位整数/分数阈值及复数分量。Rust特别按Java BigInteger的补码bitLength处理负二次幂，不可直接使用幅值位数。没有遍历整个字符串再截断的路径，普通write和受限preview分开；中间format及容器分配仍可能系统OOM。完整debug回归已迁移，但内部类型名及Inspector编号差别不由preview测试消除。

### Source.java

冻结摘要：`fdf7195e60fafc89126e6e14295e8b59303aeefa586668ff25020a9fc465c9df`。

对照`source.rs`、`error.rs`及VM调用栈追踪。核对名称与原UTF8摘要共同判定版本、拒绝孤立UTF16代理项、slice的来源/范围/标量边界、六种行尾及末空行、带origin的展开追踪和1至4096限制，以及64帧错误调用栈只附加一次。Rust str在类型层保证标量合法，from_utf16另外返回结构化错误；SourceText::span会夹紧不合法宿主范围，是Rust额外的便利构造，slice仍严格拒绝错误范围。公开Display格式和Java toString不同，不能宣称所有宿主诊断字符串相同；计费由Reader/编译入口显式承担，独立调用SourceIdentity::text不自动加入VM账本。已有源修订、Unicode范围、各行尾及深展开测试；所有构造器分配可失败性仍待资源审查。

### ImportScope.java

冻结摘要：`cbf0a88f729daf436a33f3000c5fba98f63eb42b2c196bd907ec93f95dc6b4e0`。

对照`libraries.rs::Imports/Binding/insert`及`compiler.rs`库环境。核对同一原始绑定的别名合并相位、不同身份冲突、默认run相位、任意精度正负meta相位、环境拷贝时保留运行依赖而不复制绑定身份。Rust将canonical、syntax和phases显式记录在BTreeMap，库初始化依赖另存Program，不要求单个Java类对应一个Rust结构。已存在别名重导出、重复only/except、宏隐藏运行依赖、菱形初始化及负/高阶相位独立测试；树容器克隆的分配和每个调用者的事务回滚仍不能由本小类核对推导。

### Transformer.java

冻结摘要：`edb28afe8371e4339ba900b812495307a5cfe543f7e385ae45745e339ed4a124`。

对照`compiler/syntax_rules.rs::Transformer::parse`及`compiler.rs::expand_head`。核对分派基于绑定解析后的coreHead而非原文本、identifier-syntax/syntax-rules标记展开使用、其他表达式进入过程transformer、普通pattern宏拒绝单标识符或set!赋值、variable-transformer显式允许对应位置。Rust统一结构保存pattern/getter/setter/procedure，Java接口分实现类，二者通过调用位置保留相同来源。已有keyword遮蔽、identifier getter/operator/setter及过程宏协议测试；本分派器审查不关闭SyntaxRules、SyntaxPattern、SyntaxTemplate和ProceduralTransformer各实现文件。

## 宿主注册、求值与编译观察六文件

### NativeLibrary.java

冻结摘要：`ed3588c70120d54f8bafd18432646010cabd9966c24782fc0c95ab808a8fee65`。

对照`native.rs`。核对ASCII库名及保留rnrs命名空间、16个非负63位版本组件、256个函数/库和4096总导出、256 UTF16名称及字面标识符验证、参数与结果4096限制、只读参数快照、前后取消、宿主错误cause、interrupt和pending弃置清理。Rust结果Root还验证VM所有者；std回调panic保留fatal载荷并最终向宿主传播。Java同线程全局禁止宿主回调重入，Rust std有对应thread_local边界，no_std没有线程局部标志，借用约束只阻止同VM安全重借，不能据此宣称不同VM的嵌套求值也被禁止。可信回调的执行时长仍由宿主负责，接口不提供强制抢占。

2026-11-26后续审查：实际复现原生同步/异步回调通过run_slice驱动预先启动第二VM，
debug/release均三项失败且输出inner；增加入口检查后两配置八次专项与4550全套通过。
进一步增加显式NativeExecutionDomain，no_std宿主向同一串行调度域的VM传递共享身份，
宏展开与动态eval继承；构造/提交/预览/分片在回调期间拒绝。异常、取消及std捕获panic
后释放，独立线程继续执行。首轮私有字段初始化编译失败保留；r02四配置36次和
std2506/no_std2058全套通过后合并五文件，当前迁移/差分/24工程复验。默认no_std新建
未绑定的VM不会自动归域，域不是调度锁；此平台适配合同已公开，不宣称全局沙箱。

### LazyPromises.java

冻结摘要：`7a573e6323225ccaabfb24f95fa0d7377f42ac83cecbddf15f42db732d7aa0b9`。

对照`promises.rs`及`stdlib.ss`的delay/force。核对创建前验证thunk、ready/value状态、首次提交赢得缓存、提交后清掉thunk以允许回收，以及force通过Scheme控制流保持续延与递归求值语义。Rust内部名称为%promise-ready/%promise-commit，Java为%promise-ready?/%promise-store；均不属于标准导出，不能把内部名称不同误作标准语言缺失。直接访问已ready的内部thunk、未ready的内部value错误类别仍不同，但标准force先检查状态，需按实际可达性区分。已有延迟求值、重复force和续延测试，不能由首次缓存逻辑推导所有自递归thunk都终止。

### DynamicEval.java

冻结摘要：`3bb2c37573fd21531599b3edf17c874319dbb75d6c09dab11b4b7ab7b3a88e7f`。

对照`evaluation.rs`及`vm.rs::export_eval/export_datum`。核对环境所属VM、导入绑定复制、先检查取消、1048576工作节点与128深度、pair spine的迭代遍历、活动路径检测环但允许共享、字符串/字节向量快照，以及拒绝无datum表示的宿主对象。新发现Rust在eval模式仍允许Value::Unspecified；实际双CLI七类输入6/7，JVM返回可捕获assertion而Rust返回未指定值，失败原件`eval-datum-domain-20261124-r01.json`。后续修复必须局限eval转换，保留普通宿主export对未指定值的表示能力，并验证嵌套容器和错误后恢复；尚未记录为已修复。

后续修复验收：`export_datum`仅在eval模式拒绝未指定值，普通宿主导出仍支持`Datum::Unspecified`。双CLI扩大到18/18通过；直接回归覆盖九种位置、转换前零输出、每次同VM恢复、共享无环正例及普通Root导出。失败原件和修复批次`eval-datum-domain-20261124-r02`、`eval-datum-direct-20261124-r01`分别保留，新反例加入完整共享差分。

### StandardLibraries.java

冻结摘要：`d17e7abb078317484602b102d3abe44126f53c675ca042e7ff45417941c2d651`。

对照`standard_libraries.rs`、`libraries.rs::reference`及`evaluation.rs`的R5RS环境清单。核对冻结catalog的值/语法分型、同一标准名称共享绑定身份、名称组件结构身份、rnrs聚合排除eval/mutable-pairs/mutable-strings/r5rs四库、report/null环境只开放规定R5RS名称及c[ad]{2,4}r。Rust在生成时嵌入清单，JVM运行时从properties加载，损坏资源路径需要独立打包验收。已有全部标准值导出实际解析、版本约束与report环境正反例；748条规范声明与catalog导出不是同一分母，不以名称计数代替语义测试。

### CompilationInspector.java

冻结摘要：`998500b26fa9288e9a8de80a93959feeb180e25f61a88c21ef32c199778c3e1a`。

对照`compilation_inspector.rs`。核对显式编译可执行transformer但不执行程序/库运行体、源码摘要、展开前后文本与标识符身份、1Mi UTF16分域截断、256深度、取消/计费、失败后清理，以及disassemble包含嵌套函数和库。Rust通过显式Expansion收集器代替Java ThreadLocal ACTIVE，VM指令及地址表示定制，反汇编文本不承诺逐字节兼容。Java在Engine.close前创建Result，未完成UTF8片段不进入已复制的transformerOutput；Rust对应测试保留此前行为，不能从普通宿主最终刷新规则推导该诊断快照必须补替换字符。已有失效资源、输出截断、共享身份和真实不执行程序体测试；循环datum的结构在Rust编译器所有权层排除，不等同用户运行时容器都无环。

### Debugger.java

冻结摘要：`87771718e17b9b2e9d01407002bc21d9b455508951e8e48b1e9d1475d82dc606`。

对照`debug.rs`控制器及VM debug_event/snapshot。核对五种单步模式、tail-call下next的深度规则、行/过程断点、同一指令不重复停止、1024条追踪、无回调快照、失败快照及下一次提交清理。Rust对断点序号使用checked_add，Java int可溢出；指令统计与pc属于定制VM，不能要求相同操作序列。公开状态机专项确认两处真实差异：提交前pause被submitted清除，以及clear_history清空last_trace后恢复同一指令重复记事件。初轮七项观察仅四项通过；submitted仅清除失败快照、步进origin及断点位置，保留暂停/模式/trace身份，clear_history仅清历史，修复后双VM七项全部通过。Rust直接九项回归包括连续两次暂停、暂停时多次pump不执行、恢复副作用恰一次、清历史后同指令不重记及后续同会话求值。原失败`debugger-state-20261124-r01-failed`与修复`debugger-state-20261124-r02`分开保留。Rust changed比较完整SourceSpan而Java只比较名称/字节范围/深度的候选差别仍需直接复核；暂停入口不重放原语不能推导所有长原语的暂停粒度，后者仍在T04-03验收。本调试合同不属于R6RS语法或声明义务，不混入748项标准声明计数。

后续失败恢复专项又确认：原Rust没有对应`Debugger.failed`的暂停及模式清理。保留提交前暂停后，暂停时取消会使旧暂停标志穿过失败并阻塞下一次提交。扩展矩阵r03为9/12，JVM十二项全部符合预期，Rust取消后paused、下一提交paused及最终恢复三项失败；增加失败路径的paused=false及Continue模式后r04为12/12，直接回归10/10通过。失败快照仍可查询，下次成功提交清空；连续两次取消均未执行被暂停的副作用，同一会话随后恢复42。新候选完整迁移及工程另行验收，旧r19通过不覆盖此增量。

## 宏与标准原语六文件

### IdentifierSyntax.java

冻结摘要：`70ec5b613335c1ce560f4288466fa8895efa05d1fd7e2ea8558f226fd8f37e7a`。

对照`compiler/syntax_rules.rs::identifier/expand`。核对单模板与getter/setter两种形态、setter中set!按核心绑定解析、getter关键字名捕获、赋值目标及嵌套模式、操作符位置保留其余参数和点尾。JVM通过合成syntax-rules复用卫生，Rust直接构建相同pattern/template结构；不是对模板做文本替换。只读标识符宏拒绝赋值，普通pattern宏不因支持标识符宏而获得赋值能力。既有identifier-transformer-protocol共享反例覆盖getter、operator、setter及list/vector/dotted模式；SyntaxRules本体的重复变量、ellipsis和资源边界仍需独立文件审查。

### ProceduralTransformer.java

冻结摘要：`c8ad9cc0777a99b09e54e8606d9d3cb89f4e44d25bc412f7318cf8149293d46a`。

对照`compiler/expansion.rs::procedural_transformer/apply_transformer`。核对初始化使用同一执行引擎、库按相位复用展开VM、返回值必须单值且为procedure或variable-transformer、普通transformer拒绝set!、每次应用创建独立input origin、结果回转时保留输入绑定。Rust把procedure存入VM独立内部slot，通过owner和计数器隔离身份，并在成功或错误后恢复先前transformer_input；不暴露内部slot为标准名称。已有跨应用保留输入、词法替换、临时标识符和宏阶段测试。展开VM的库缓存及所有失败路径回滚仍由Compiler、Libraries和Engine相应审查承担。

### Fixnums.java

冻结摘要：`4434e952019153538ae1ee15e3ba327acf40aaf79554f3a8bf60ecb7800c6abe`。

对照`integers.rs`的fixed分支。逐项核对61位范围、输入必须精确整数、结果溢出unsupported分类、负数补码位宽与bit-count、carry低位回绕及高位、Euclidean与平衡除法、多值、空位集合身份、位索引严格小于61、旋转量严格小于字段宽度及三种移位方向。Rust先完整校验所有参数，再比较相邻元素，比较提前得false不会掩盖后续非法参数；除法端点与least-fixnum/-1仍须按结果是否在范围内区分。独立位模型和迁移断言覆盖这些分类；额外work检查不等于承诺与JVM逐操作预算耗尽位置相同。

### Flonums.java

冻结摘要：`7297bedf403f401f6bd202f566206f3034ef806673a602780c5a92627d133e02`。

对照`flonums.rs`、`strict_math.rs`及`numeric.rs`除法。核对仅接收真实flonum的参数域、real/fixnum转换、变参运算的空集及单参行为、NaN比较、整数值奇偶检查、min/max有符号零、非有限分子分母、无效除法双NaN与单/双参数log及atan。JVM专用浮点超越函数使用StrictMath，Rust通过固定算法实现；73962样本专项属于有限输入证据。普通sin/cos走不同的通用数值入口，不能以专用flsin/flcos通过关闭普通Math差异。NaN载荷、所有舍入邻域及跨CPU结果仍受数值专项和统一候选验收约束。

### UnicodeLibrary.java

冻结摘要：`5b12728e1e3fc030f7f7ff2e8903c8f0a97ba152ff06e74fcce6c6d523c96b2d`。

对照`unicode.rs`及冻结`unicode-15.1.bin`。核对Unicode15.1数据独立于宿主系统、字符simple映射与字符串full映射、numeric属性不只十进制、标量比较、final sigma、默认折叠、titlecase按首个cased字符和去掉ICU冒号tailoring的UAX29边界，以及四种正规化的分解/排序/阻塞组合。Rust用固定表和显式算法替代ICU，字符串结果保持可变独立。1048576标量固有限额与宿主累计预算必须分类不同；已有词法全标量证据只覆盖词法属性，不能替代Unicode所有API。长串中final_sigma和word_boundary的反复扫描、正规化重排都仍需长操作暂停与最坏时延验收。

### Conditions.java

冻结摘要：`bc1f63617d54dd8a34ecefddccc1decbe0268c030fb4f29334adf3bc60ee625c`。

对照`conditions.rs`、`records.rs::condition_parts/component`及条件过程分派。逐项核对标准继承树、继承字段计数与访问偏移、固定UID、不可变字段、compound条件按输入顺序扁平化并保留原record身份、65536组件固有限额、最先匹配子类型、非条件predicate返回false和accessor拒绝、标准工厂和i/o别名。Rust标准RTD在初始化后从用户nongenerative登记表移除，避免占用用户额度；类型身份仍由condition_types持有。已有可变自定义条件、opaque子类型、重复继承字段、回调续延及工厂参数数目专项；内部failure构造接口不同不自动表示公开标准错误条件不同，需结合具体调用者核对。

## 最新 CLI 格式化验收

字符字面量后接NBSP、figure space和narrow NBSP再接块注释，首次独立矩阵仅1/4一致。Rust格式化扫描改用JVM Character.isWhitespace精确集合，Scheme Reader继续使用自身词法规则；修复后的60/60双CLI矩阵包含原18场景及7种空白乘6种行尾，直接回归同时核对精确输出、幂等性与执行值。失败批次`formatter-unicode-20261124-r01-failed`和成功批次`cli-boundary-20261124-r03`分别保留。

## 记录、枚举、验证与打印五文件

### Enumerations.java

冻结摘要：`d2b827c01a346737e169429c2ef73dee42db11cc5fe2ee4917851f61ed5e0cdb`。

对照`enumerations.rs`、`stdlib.ss`包装和编译器`define-enumeration`展开。核对65536符号上限、去重保留首次顺序、universe独立身份、subset同时要求成员与universe包含、projection采用目标universe及indexer对非symbol返回false。Rust使用符号集合加有序成员序列保存相同可观察关系，编译器生成卫生constructor和literal。已有集合模型和非法语法回归；多处线性查找及排序的每步取消覆盖仍属于长操作验收，不以有限枚举组合证明最坏时延。

### NativeSteps.java

冻结摘要：`5890a49e0563cb0df762477b0a0e27b9cc58ca46be51530847db1dc1db84ab32`。

对照`vm.rs`调用帧、`records.rs::Native`及`stdlib.ss`回调算法。JVM NativeStep保存需继续调用用户过程的后续计算，Rust将相关后续表达为Scheme helper与VM帧，在调用方VM保留异常处理器、dynamic-wind、续延和零多值。不能把内部类或调度步数不同误作语言语义差异；既有遍历、记录协议、自定义端口和回调续延测试覆盖真实调用链。宿主Pending是另一条异步所有权协议，不能拿NativeStep替代其取消与迟到完成验收。

### RecordSyntax.java

冻结摘要：`b0f953fdf8d7af03dd2bb832369ee2513b162d2f2b4566b97dfa6443baa5c571`。

对照`compiler.rs::record_form/compile_record_setup`。核对命名三元组、字段域、互斥及重复子句、卫生隐式访问器、initializer在声明前父记录环境编译、匿名nongenerative按展开epoch隔离，以及condition生成只读字段与访问器。发现Rust缺失条件父RTD的早期验证：旧专项五组仅1通过，sealed等非法父类型的错误顺序也不同。已加入私有%condition-type并在新RTD构造之前调用，直接回归验证四种坏父类型、每次同VM恢复及合法继承；双VM修复专项单独登记。其它记录协议及全域OOM不由该局部修复关闭。

### Verifier.java

冻结摘要：`2542f4b8603e2320f0ac5847d557f98a8d6549d5e58f0f9ec735abe64c631243`。

对照`compiler/verifier.rs`。核对持久栈arena、控制流join的类型与高度、回边重排、tail-transfer平衡、CASE_LAMBDA所有closure及不可达代码operand检查。Rust使用定制指令集和typed operands，Java的null/错误operand类型在Rust枚举构造层排除；本验证器处理内存编译结果，不承诺加载任意外部序列化字节码。已有畸形控制流、词法槽与资源边界直接回归；部分向量使用try_reserve并计工作预算，不将其描述为全部构造均可恢复系统OOM。

### Printer.java

冻结摘要：`f0cc7b04d9253f0d418cfa71bb26da34d967faa7164c3474957f78c9cac473e9`。

对照新增`printer.rs`及`Vm::render_internal`。核对pair spine/点尾、vector、字符串转义、符号词法、空符号拒绝、UTF16限额、活动路径环检测与共享无环。旧Rust递归误用语法深度及UTF8限额，修正两处夹具后46组仅13通过；显式工作栈和vector游标修复后46/46，直接5/5覆盖20000层混合容器和128KiB线程栈16384层打印、取消、同VM恢复及端口失败零写入。typed结果对无外部表示值仍可保留，printed_values返回错误；宿主output_bytes另约束真实外部输出。工作栈与String用try_reserve，BTreeSet及其它分配的全域OOM仍开放，后续完整迁移和工程需绑定新候选。

## 值边界与转码二文件

### Value.java

冻结摘要：`11c486cd3f88033c101b5bf3796935d63757e1440e5c6186d15d834adc6e703e`。

对照`heap.rs`、`number.rs`、`references.rs`及`Vm::list/elements/import`。逐支核对精确分数约分及正分母、精确零虚部归实数与混合分量统一非精确、Unicode标量字符串/字符、容器可变位、字节无符号域及proper-list环和1048576项限额。Rust用稳定堆槽加外部Root所有者身份，复制即时字符不产生JVM分配身份，宿主fromJava由显式Datum和typed引用接口替代。HostType按token身份而非名称匹配，payload不向Scheme隐式开放。GC以对象/代码双图及宽容器游标追踪，系统OOM、内部槽号越界和全部分配可失败性仍是独立资源审查，不能因Rust类型消除null就宣称所有宿主输入已验证。

### TextCodecs.java

冻结摘要：`5c90e9bb308de024219d4cf4387b7e4bca9f29bf3abab582f34bb0213fd426c4`。

对照`codecs.rs`及端口调用者。核对三codec单例、native默认UTF8/lf/replace、七EOL与三错误模式、UTF8最大合法前缀消费、UTF16首BOM和跨块代理、CR后延迟解码失败、Latin1替换问号及UTF16首次非空输出BOM。已有独立转码模型覆盖逐字节回调与重复lookahead，不能用bytevector独立UTF转换的JDK替换分组替代端口decoder规则。新审查发现string->bytevector漏编码结果1048576字节限制，八场景旧基线5/8，UTF8/UTF16 BOM/CRLF三种扩展错误接受1048578字节；编码完成后Restriction检查修复专项9/9，另验证超过上限后遇不可编码字符仍优先i/o-encoding及每次同VM恢复。非symbol选项的具体诊断文字仍有潜在差别，不将域分类一致说成完整message一致。

## syntax-case模式与模板二文件

### SyntaxPattern.java

冻结摘要：`d708dc17e235bd89f2433dcd1916c0e63a2986c052f3083ed036dccfcccb5aca`。

对照`compiler/syntax_case.rs::pattern/pattern_sequence`及`syntax/matching.rs`。核对literal成员按名字和mark查找、随后按绑定身份匹配；变量维度唯一、每个列表/vector序列最多一段重复、后缀和点尾、从最长重复起回溯、空维度树以及保留原Wrapped/raw身份。发现两处实际差异：列表增量匹配漏预先分解检测环，九组基线6/9，修复9/9；编译器漏第二重复的静态检查，未调用lambda十组基线3/10，修复10/10，直接回归包含零执行副作用和同VM恢复。任意单变量和通配不分解循环，合法共享无环尾部原身份继续保留。Rust使用cursor及捕获树代替JVM的Input尾部索引表，工作计数与宿主分配次数不承诺相同；所有系统OOM与最坏回溯时延仍是独立验收。

### SyntaxTemplate.java

冻结摘要：`9641c92855ed696176ce818e756411489baac565dbb3ce9a08b4e46d1ee79292`。

对照`compiler/syntax_case.rs::syntax_template`及`syntax/matching.rs::render/repeat_count/navigate`。核对定义期变量slot与深度、低秩变量广播、每个省略维度需控制变量、仅列表可以省略号转义、常量片段保持Wrapped及定义处context、动态列表/vector包含原捕获身份、点尾及空嵌套重复，运行时同维控制长度不等拒绝。既有模板十五场景与生成嵌套宏迁移用例覆盖vector转义修复，不能把syntax-case匹配模式限制错误扩展为模板不许连续省略号；模板连续省略号可合法展平维度。Java逐pair导航与Rust列表提取策略不同，需要继续核对长捕获树的重复扫描、取消及预算，有限模板测试不代表全部运行时资源保证。

## 端口与宿主流八文件

### StreamPorts.java

冻结摘要：`52dc46a719ea8821fe42d47472a746ba09d6f534096ec3d6fe8fb76df20d5361`。

对照`host_io.rs`及`ports.rs::standard/host_byte/write_data`。核对每次standard返回独立binary包装、ahead前瞻不重复消费宿主、逐字节写后flush、关闭Scheme端口只刷新借用流、transcoded转移原包装所有权及错误指向请求端口。Rust的HostIo显式提供Send/Sync接口，宿主默认捕获器额外实现增量UTF8解码，不能把捕获文本与任意binary输出混同。现有host_io直接测试覆盖别名流finalize去重、失败cause及端口重定向；no_std宿主read/write/flush可同步阻塞，暂停及宿主重入边界仍须单独验收，不因Rust接口签名就声明无限阻塞可以中断。

### AsyncStreamPorts.java

冻结摘要：`e63036bba3e73d59cbd243edadaecde7243da04f10b95023197c740e5f7620f8`。

对照`async_io.rs`、`pending.rs`及自定义端口revision协议。核对channel按对象身份去重、活动会话互斥获取、失败获取不能关闭其他会话通道、逐通道关闭及错误合并、回调仅发布拥有的数据、读写方向和数量验证、零进展重新让出、EOF、deadline及迟到完成隔离。Rust以Arc通道和不可复用操作identity替代ByteBuffer/CompletionHandler，所有Scheme堆写入仍发生在VM执行所有者。std专用OwnedChannels不等于no_std外设驱动，revision使用checked u64而非BigInteger，耗尽为显式资源错误；现有八场景真实Parrot及async_io测试不能替代所有执行器和板级截止时延。

### CallbackTranscoded.java

冻结摘要：`151f154e46a89056a9a0250cfbcb5795235f160d5e8b0a07d651e28eb6ce0f1a`。

对照`codecs.rs`增量状态、`ports.rs::transcoded_call`及`stdlib.ss`的%transcoded-unit/write。核对NeedByte只在callback返回后补输入、未完成UTF8/UTF16标量及CR保留、peek重复不前进、EOF最终解码、encoder首BOM状态、按编码字节写入、每次回调前后revision与关闭检查、flush/close传播到底层。Rust把NeedByte异常转为明确的Step::Need与Scheme循环，不能让宿主回调直接修改decoder或保留VM借用。部分字节写入之后发生宿主错误与容量错误的状态提交仍需专项检查；string->bytevector完整编码结果检查不能替代流端口逐单位错误顺序。

### CallbackDatumReader.java

冻结摘要：`5526693360f7a0fada120ba99b72a49c319c20ed9185ff0be844e056fc2049bc`。

对照`port_reader.ss`、`port_token.rs`及`ports.rs::reader_call`。核对显式可恢复parser状态、空白/三类注释、#!r6rs、括号/点尾/vector/bytevector、八种abbreviation、字符定界、inline hex、数字前缀、按UTF16计token与UTF8计输入、128嵌套及lexical+i/o-read+port复合条件。Rust让token积累在专用堆对象中，避免每字符重复重建完整前缀，完成后调用共享Reader，回调仍由VM分派。JVM每次CallbackDatumReader重置局部位置，Rust端口另保存累计来源；具体多次read诊断位置及源限额分类需边界专项继续核对，迁移回调语料通过不自动证明所有长输入的时延和错误文字一致。

### CustomPorts.java

冻结摘要：`64625a1e954d7a804f6618effd2debf951bd31b9ca22234b687dfcde18d9ae94`。

对照`custom_ports.rs`及`stdlib.ss`回调helper。核对六种方向/文本构造器、必需与可选callback、一次返回值及合法count、1024分块、零写重试、ahead消费与4096压缩、二进制位置扣除ahead、文本Position保留owner/cookie/ahead、seek恢复及callback重入revision。close先标记closed再执行一次可选callback，重复close不重放；transcoded转移使原句柄失效。Rust以PortPosition堆对象和u64版本替代Java State/Position/BigInteger，报错具体message和非整数count分类需分别核对，不能只凭同为assertion结束完整可观察兼容审查。

### Ports.java

冻结摘要：`f1a59220a45a521a5fc315bc91a9c55a6647692df024fc7485881e64e13c6197`。

对照`ports.rs`、`files.rs::Session`与`host_io.rs::finish_host_io`。核对current三端口和fresh standard包装、内存输入快照、输出extract清空且返回可变独立数据、closed谓词和方向验证、转码原binary失效、位置capability及非法位置条件。文件审查发现内存输出遗漏1048576单位固有限额，读取数量复用最大1048575的容器长度检查，以及负位置误归i/o-invalid-position；修复后十六组双VM专项全部通过，直接测试核对失败后存储和恢复。内存输出的多单位写入达到上限时保留成功前缀；系统heap_bytes另属宿主策略。get-all和custom-line上限仍由下一条独立跟踪。

### PortOperations.java

冻结摘要：`cb700238dcaddb9048b348c3e3a760476050bb88a988645ff6b71f11c2b864f6`。

对照`ports.rs::call/write_data`与`stdlib.ss`的custom/stream算法。逐分支核对get-n零长与EOF、get-all额外peek确认固定上限、get-line消费newline、into目标可变性及切片范围、put-string/bytevector可选start/count、custom1024块与read/write续延、先完整打印后写端口、read与get-datum共享词法验证。独立生成式输入确认文本/二进制get-all错误接受1048577单元并消费完输入；修复为读取1048576后非消费前瞻，八组双VM及直接恢复通过。行读取补同一限额、EOF/换行/解码优先及普通超限字符已消费规则，自定义行按1024字符块积累，原生流边读边消费使缓存可压缩；扩大指令和逻辑预算的长行专项仍在执行。旧夹具缺导入、默认预算先耗尽和显式终止报告保留，不作容量成功证据；长操作暂停粒度继续跟踪。

### FilePorts.java

冻结摘要：`c367fdeb05968ebddcdd7128d224ef31126c0a82e867eaec97511be3b443717a`。

对照`files.rs`的FileSystem/FileHandle与OsFileSystem、`files.ss`包装及端口层。核对no-create/no-fail/no-truncate组合、三方向和simple native转码、buffer-mode、256活动句柄、session拥有和GC roots、输入lookahead位置、64位非负seek及原始invalid-position字段、文件不存在/已存在/权限/filename条件。Rust支持VFS以便端侧嵌入，std默认使用OS；无能力的no_std明确Unsupported。发现FileHandle仅Drop而无法报告关闭失败，已新增消费所有权的可失败close、显式关闭I/O方向与原端口条件、所有者清理全部尝试及错误汇总，并覆盖取消、交互、宏展开和Drop；首轮std6/no_std5故障注入通过。Unix标准文件用固定nix安全封装检查关闭错误，非Unix标准文件仍仅Drop，平台范围不扩大；能力替换与预算失败补充测试、统一候选验收继续，宿主平台错误文字与标准条件结构分别说明。

### SyntaxObjects.java

冻结摘要：`baaee433d3b9cd5806f0b0b2ec62d344e597901aafea56adf7e030371d8df01f`。

对照`syntax.rs`的Context/Wrapped、八个公开过程及`compiler/expansion.rs`的输出引入。核对输入反标记、绑定身份与词法epoch、datum->syntax保留已有语法对象和同名模板身份、syntax->datum生成可变列表/vector、活动路径检测循环并允许共享无环尾、临时名称与内部身份隔离、变量变换器过程域、syntax-violation的who推断及原form/subform载荷。Java UUID显示名与Rust递增显示名属于临时名实现选择，内部身份须独立且卫生。运行时depth超限由Resource修正为可捕获Restriction；动态列表与vector十六组从8/16修复为16/16，直接回归核对原输入不变及每次同VM恢复。结构工作节点限额、具体域消息和错误位置也需分别核验，不能据八个过程普通路径通过推导全部资源与来源行为相同。

### SyntaxRules.java

冻结摘要：`fc290609f627b4c9def9d009212e25e2d0bd2d7207b9698afa63d295178dfa0c`。

对照`compiler/syntax_rules.rs`全部模式编译、匹配、模板验证和渲染，以及计算规则的syntax-case路径。核对关键字不作模式变量、literal按标记登记且按绑定匹配、每序列最多一个重复段、重复维度/后缀/点尾、贪婪回溯、零重复维度保留、未选模板静态验证、连续省略号展平、仅列表允许省略号转义及每次展开fresh引入组。文件审查确认Rust独立规则模式遗漏第二重复段的静态拒绝，直接和计算两路径基线6/20、修复20/20，直接回归还核对未调用宏定义期拒绝且零输出与同VM恢复；模板15场景在新候选重新通过。Rust递归匹配与Java循环的栈/预算边界仍由资源任务验收，规则完整性与全部卫生或库阶段等价不凭单个专项裁定。

### Hashtables.java

冻结摘要：`4c0593b32c19010596268d93d0e2372fd4fee97d839f0b062ec6f2062ba59e6a`。

对照`hashtables.rs`全部存储、hash算法、metadata、拷贝与版本分支及`stdlib.ss`的回调查找。核对内部hash不公开、非负任意精确hash、自定义等价与hash在VM执行、回调版本、65536条目限额、浅拷贝和结果独立、UTF16字符串hash、32层结构展开及262144工作上限。首轮夹具误把eq数字当稳定同键且忽略JVM消息位置前缀，原件保留；更正后十三组2/13，十一处真实差异包括缺键删除错误递增版本、桶分组枚举、不可变clear先后与消息、六个公开过程即时值域。修复后远端13/13及直接5/5通过；无实际修改时不失效回调，实际写仍必须失效。桶次序只作为冻结行为选择，不宣称标准统一顺序；u64版本上限与Java BigInteger、内部eq身份hash不逐值相同，以及线性存储性能另属实现边界。

### BytevectorLibrary.java

冻结摘要：`5dc0d25794dfd915b2d2bb20de1476bd67a82544ad52dccb2c50b1e1c7ccc00f`。

对照`bytevectors.rs`全部整数/IEEE字段、列表转换及三种UTF编解码；基础u8和fill入口另经`primitives.rs`。核对有符号范围、原生字段对齐、大小端、重叠copy先保存源、不可变目标、8192字节宽度与1048576结果限额、UTF16/32 BOM与mandatory真值、畸形序列替换及结果可变。原有固有限额Resource差异已修复，UTF8 surrogate前缀消费复用冻结JDK验证过的增量解码器，普通端口转码独立处理。当前Rust某些分支先取字节对象再查offset，而Java固定宽字段先查offset，多坏实参的错误优先级仍应单独验证；批量克隆与大整数循环的暂停粒度不由字段值测试推导。只记源码阅读及具体已验收分支，不以声明覆盖计数替代所有输入等价。

### NumberSyntax.java

冻结摘要：`66ac75138710b4b44b669e90b094833da8abfe5d3ecf237bfa374e5590f872a8`。

对照`number.rs`全部解析/打印与`decimal.rs`精度舍入和最短十进制搜索。核对重复前缀、进制与候选标识符、矩形/极坐标、指数符号拆分、分母禁止符号、ASCII数字、65536 UTF16数值词长、mantissa width、精确小数19000尺度、负零和非有限数、有效二进制位一次ties-to-even舍入。打印遍历1至17位十进制网格，双邻居可往返时比较距离并取偶，普通/科学形式阈值、subnormal位宽、非十进制非精确前缀及复数分量逐项对照。BigRational与BigDecimal是后端差异；具体Reader诊断文字、极长非法词形错误顺序及非ASCII大小写不由正常数值回归自动证明。已有独立最短表示和混合精度模型证据须按当前候选重新验收，通用sin/cos的HotSpot差异属于数值计算而非此解析器已解决事项。

### ComplexNumbers.java

冻结摘要：`8bb0d3f470240e2f69193b5adac83df7dbc6371dae51d9e91f26c0bd9e9d45f0`。

对照`complex.rs`全部计算及`numeric.rs`分派。核对精确/非精确分量归一化、混合乘除先精确计算再舍入、允许中间精确量宽于公开结果、精确范数及平方根缩放、巨大有理数log、轴上相位按精确模二约简、保留近轴极小分量、零底数指数规则、exact整数幂65536上限及负幂。独立十四极值场景初始2/14：十一处Rust独有差异涉及asin/acos极大虚部、atan极大极小虚部丢非零分量、log中间hypot溢出及除法中间加法溢出。按JVM同版Apache Commons Numbers1.2移植稳定内核后13/14，直接回归另验解析数值大小、近轴小分量及同VM恢复；来源摘要、Apache及Boost许可固定。剩exp(710+pi/4*i)双无穷为双方共有缺陷，另行等待参考修订策略，未改冻结树。完整NaN/有符号零及复平面矩阵仍需扩大，不能把专用实数73962样本或当前13个数学场景扩写为复数全域通过。

### Libraries.java

冻结摘要：`fc6b439a206a5f7df4564e18dbb4991a3b06c66287a94b7f419cef82a91bbd42`。

对照`libraries.rs`全部导入集合/版本表达式及`compiler/user_libraries.rs`全部用户库加载。核对保留rnrs及native命名空间、同名多版本按降序选择、非短路and/or约束、only/except/prefix/rename冲突、阶段使用任意精确整数相加、默认/for run依赖、导出绑定权限、宏引用冻结、依赖拓扑单次初始化和环检测。JVM仅在最外层允许for；原Rust递归import-set把for纳入所有层，22场景从16/22修复为22/22，直接回归核对六非法形状零输出及同VM恢复，runs畸形参数也防止索引panic。Rust用户库筛选还用unwrap_or(false)吞掉version_matches错误、缺失版本分量使用0而JVM用-1、深度边界归Resource而JVM为Restriction，这些仍是待进一步公开反例的疑点；不能把错误码同为library当成来源和消息均一致。库声明/解析工作上限及失败展开清理仍需同候选资源验收。

### SchemeExecutor.java

冻结摘要：`3bb65dbbf1a23613159daf949a5680e922b6994e3d3918ba36e2e4857da6688a`。

对照`executor.rs`全部提交、等待、owner派发和清理。核对容量1..256、并行度1..4且不大于容量、slice1..1000000、4096参数边界、取消只请求不提前发布、取消队列跳过编译和enrollment、先释放owner侧负载/作用域再释放容量、禁止owner等待自身、单调时钟timeout、ready轮转与pending deadline、致命错误停止接收及终止唤醒。Rust用Arc/Weak与Condvar，std专用owner线程、no_std由显式Fiber宿主调度；类型和并发API适配不等于在MCU上起线程。既有队列负载析构身份和真实事件唤醒直接测试覆盖关键分支，异常派发兜底中的清理失败聚合和全域分配失败仍不能由正常取消测试证明。

### Records.java

冻结摘要：`c75dca6ea48ad54e2ae3790b68c5289a78edd1f49de62a9b0319faccbc0c9d48`。

对照`records.rs`全部descriptor、nongenerative缓存、实例及native accessor分支，构造协议由`stdlib.ss`执行。核对字段检查先后、sealed/opaque继承、缓存按uid而非显示名、重复uid的父类型/声明opaque/字段形状一致性、128继承深度/65536总字段/4096身份上限、局部字段索引与继承offset、opaque对record?和record-rtd的区别、非条件RTD不能生成条件工厂、协议必须返回过程及原载荷身份。Rust已按先前专项补齐即时值域和构造协议检查，正常操作仍有具体诊断文案差别；不把错误类别等同于全部诊断文本一致。缓存达到4096后的生成型描述符处理和多坏参数顺序须维持冻结策略并保留独立测试，所有分支的宿主OOM恢复另由资源任务裁定。

### Reader.java

冻结摘要：`73902541dc5b5a06b1bcd34342853969fb07ff758cd51a96d980054247566661`。

对照`reader.rs`文本/流式读取和共享显式栈parser，以及`port_reader.ss`回调状态机。核对128深度、1MiB UTF8输入、65536 UTF16 token、块注释深度独立于datum深度、datum注释及八缩写、dot定界、bytevector必须精确octet、固定ICU15.1字符分类、inline hex扫描与最终标量验证分离、一个物理行尾续行、CRLF/CRNEL归一化及数字前缀后hash不被吞掉。Rust不允许无效Unicode字符串进入语言，from_utf8提供严格错误入口；这是宿主String模型差别。流式reader跨read累计位置、节点与缓冲压缩，JVM内存端口每次创建Reader的位置重置策略与回调位置尚需公开诊断专项；缩写合成关键字span长度也不同，须由来源合同继续审查，不能以Unicode分类3336192次解析成功覆盖来源一致性。

### NumericLibrary.java

冻结摘要：`712a686587cf4259986b5ebff38d83b7615841b2faef428a5f1d9ab0a630b9cb`。

对照`numeric.rs`完整分派、`integers.rs`位运算、`number.rs`精确转换及`complex.rs`补装的超越函数。核对有限dividend和非零divisor验证、无限divisor返回双NaN、欧氏与平衡余数方向、精确ties-to-even、min/max先验证全部参数再传播NaN、精确平方根缩放、rationalize最简分数、巨大整数log与atan2约简、负bit-field索引和移位65536界限。JVM初装NumericLibrary实数函数后由ComplexNumbers替换部分绑定，审查最终行为必须沿安装顺序，不能将旧unsupported分支误报为复数未实现。普通Math的sin/cos逐位问题仍开放，专用flonum的StrictMath验证不能替代普通入口；多坏实参与中间结果限制、长数值操作暂停继续分别验收。

### Primitives.java

冻结摘要：`158b0d1327895209e28f358bbc3ddb06f183be3b4222d325b64d713c43447b8a`。

对照`primitives.rs`完整运行分派、`number.rs`算术、`vm.rs`对象构造和共享堆遍历。核对精确有理数与混合浮点比较、参数数量先于过程实现、复数数值域、eq与eqv的区别、eqv有符号零及NaN、结构equal活动对与身份、可变容器及字面量拒绝、组合car/cdr生成、循环列表检测、apply/list-tail的边界、字符串按标量操作及UTF16计量、显示与换行的输出路径。核心十四场景确认九处单参算术/abs身份及一处abs负零差异；数值域校验后+/ *保留原单参Value，abs只对严格负数取负，修复14/14及迁移r14全部通过。直接回归包含有理数、复数、NaN、无穷与错误后同VM恢复。数值eq与负零是冻结兼容选择，不能自动推导所有R6RS实现必须相同；基础回归不证明任意宿主OOM可恢复，长循环取消和分配预算仍属资源任务。

### Compiler.java

冻结摘要：`3d76a733040665f520d8d12d91626150f44c7547f8a1975c500b104d87f355e5`。

对照`compiler.rs`、`compiler/bindings.rs`、`compiler/expansion.rs`、`compiler/syntax_case.rs`及`compiler/verifier.rs`。覆盖绑定身份与ReferenceBoundary、定义前声明、expansionUses防后定义改变已用引用、局部body/letrec单独绑定区域、宏4096展开与编译深度256、局部语法128绑定、可计算变换器及跨阶段激活、未选模板静态验证、quasiquote/quasisyntax标记的点尾优先、多值参数及尾调用、guard的处理器恢复、记录及枚举的静态生成。冻结assert成功丢值是已授权共同修正项，两独立补丁分别作用原树，Rust保留一次求值及返回原值；不能把已修正参考误写为原冻结实现。Java展开来源传播具有每次100000节点及256深度的专门限制，Rust附加来源当前主要由共享预算和深度限制约束，此处需进一步构造边界反例；过程输出递归和取消暂停也不能由全部现有断言通过推导等价。

### Engine.java

冻结摘要：`50e65c7aa30d4c8f0a6e47741057c401671ad33fba0dfd874abccfd48e256337`。

对照`engine.rs`、`vm.rs`的派发/控制转移/异常/库初始化、`pending.rs`及`debug.rs`。覆盖单owner与重入拒绝、Engine/Fiber终态、Interaction持久环境、扩展激活与保留资源、instruction slice、NativeSteps及异步等待、取消唤醒、回调retire清理失败聚合、返回值和显式exit、dynamic-wind共同祖先退出/进入顺序、处理器迁移与不可继续返回、全部指令束、多值单值约束、库未完成与二次调用拒绝、debug失败快照及关闭顺序。Rust用显式Frame与Vec动态上下文表达Java Targets/链式Wind，owner限制由Rc/RefCell及编译失败合同表达，不能逐项复制Java线程模型。核心专项确认显式import程序定义初始化可重入覆盖的真实差异，严格程序/库/记录隐藏定义改用Initialize并写前验证，VM按canonical定位库global；局部及库拒绝与合法set!对照保留，14/14及完整迁移r14通过。直接测试验证零输出拒绝、同VM恢复、无import宽松行为及Interaction重定义，no_std独立执行1/1通过。可失败文件close、任意宿主OOM与清理期间再次分配、长原语slice暂停仍未验收，不将68文件已阅读写为完整review通过。
