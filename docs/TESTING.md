# 测试、证据和目标平台验收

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

CI 配置在 .github/workflows/ci.yml，声明 MSRV 1.85 和 stable；GitHub 托管矩阵尚未实际运行。指定远端已分别验证 Rust 1.93.0 与 1.85.0：两者均通过 1285 项 workspace 和 1107 项 no_std 测试，无失败或忽略。1.93 还通过完整 11 项门禁；1.85 额外执行 workspace 全目标编译检查，结果见 docs/evidence/msrv-verification.json。1.85 产物使用独立 .env/target-msrv-1.85，不改变默认工具链。交叉目标和严格 Clippy 的当前正式结果对应 1.93，不能扩大到未运行配置。

## 二、测试层次

`crates/scheme/src/heap.rs` 中的内部单元测试检查可达循环保活、不可达循环回收、槽位复用，以及配额拒绝对象替换时保留原值。

`crates/scheme/tests/language.rs` 验证精确数、词法作用域、可变单元、初始化、内部定义、尾递归、apply、多值、续延、不可变字面量、别名、循环、取消、宿主能力和错误。测试包含 10 万次尾递归，检查最大帧数及 GC 真正发生，不能只验证算术结果。

`crates/scheme/tests/properties.rs` 使用 proptest，每个属性默认 256 轮，检查整数算术参考结果、有理数消去、字符串表示往返和随机 Unicode 输入读取不 panic。属性轮数和随机性不等于已完成长期 fuzz；失败时应保留最小化样本，不能删除后重跑掩盖。

`crates/cli/tests/cli.rs` 启动真正 CLI 子进程，检查 stdin、显式输出加最终值、错误前输出保留和 Scheme exit 的进程状态。这些是进程集成测试，不是 MCU/Parrot 真正集成验收。

`embedded_actor` 示例执行有状态宿主能力注册和 run_slice 循环，证明语言侧调度合同。它没有引入 Parrot 依赖，也没有启动实际 Parrot Actor。

## 三、Java 差分工具

当前远端冻结基线无需访问 Mac 的 Java 原目录：

```sh
bash tools/remote.sh run python3 tools/compat.py --frozen \
  --java-home ~/parrot/lang/scheme/.env/jdk --full
bash tools/remote.sh run python3 tools/run_java_tests.py
```

`java-tests-rust.json` 保留自动生成测试、人工迁移映射、未迁移断言和全部失败输出。自动测试通过但仍有未迁移断言时，整体门禁仍失败。当前审计共 2202 条断言，自动测试 957 条、人工映射 1245 条、未登记迁移 0 条。一个断言可映射多个 Rust 测试，必须全部通过；一个 Rust 测试也可覆盖多个原断言，不把测试函数数量冒充原始断言数量。

人工测试包含公开运行时、内部编译器与展开 VM、真正 CLI 子进程、Rust 静态类型/生命周期合同和独立进程嵌入合同。Java 中可以动态构造的 null、非法 UTF-16、线程越权和错误类型操作数，在 Rust 中分别由类型检查、字符串构造和生命周期约束拒绝；这属于接口适配，不宣称两种宿主语言具有相同异常类型。字节码字段合同从当前实现提取确切 Op 声明并记录其哈希，只为不涉及宏计划的字段检查提供不可构造的占位 Plan，禁止手写替代指令模型。

`rust-contracts.json` 记录 18 个正反例，反例只能返回指定编译诊断码。`embedding-probes.json` 记录 Fiber 6、Executor 9、编译取消 7 项公开 API 合同，共 22 个独立进程。FiberProbe 的六个原始场景已分别直接迁入 Engine 测试；ExecutorProbe 的五个场景分解为九项，额外单列容量、排队取消、所有者身份和多值/重复唤醒，不能仅用标量完成代替多值合同。编译取消保留原七场景。

各组启动由 Cargo 返回确切路径的测试产物，每个子进程只执行一个指定合同，20 秒内结束，必须有确切测试名及通过数量，零测试不算成功。报告保存测试及工具源码哈希，源码变化使整体失败。这些子进程不运行 Java、不模拟产物输出；并不声称发布了 JVM 风格的 JAR 或新的独立 Rust SDK 发布包。

```sh
python3 tools/compat.py \
  --java-root /path/to/parrot-scheme-jvm \
  --java-home /path/to/jdk11

python3 tools/compat.py \
  --java-root /path/to/parrot-scheme-jvm \
  --java-home /path/to/jdk11 --full
```

基线包含 Java core/cli 的源码、资源、测试、构建 POM 和全部 R6RS JSON 语料。旧 CLI JAR 已确认落后于当前符号零修复，因此不作为执行基线，只保存审计哈希。工具将冻结文件与固定依赖复制校验到本项目，在隔离目录直接重编译 Java 语言核心与探针，记录 javac 版本和全部 class/resource 哈希。正式发布的两次 clean 可重现构建仍需后续验证。

默认运行 `compat/language.json` 中当前基础集合。`--full` 额外运行 `compat/pending.json` 和 Java `testkit/r6rs/*.json` 中全部用例，最新为 231/231 通过。文件名 pending 保留历史身份，不代表当前失败。标准能力没有实现也作为失败记录，不因“暂不支持”跳过。JUnit 迁移由独立的 2202 条断言门禁覆盖。

探针用结构化分行协议分别传递输出、最终值列表、错误码和 exit。文本按 UTF-8 编码为十六进制，避免换行、制表符或中文破坏记录。Java 源目录和 Maven 缓存只读，编译产物只写到本项目 `.runtime/compat`。完整语料从校验过的冻结副本读取。Rust 探针使用相同 VM API，不通过改写 Scheme 程序伪造兼容。

每例设置进程超时；超时、探针协议损坏、工具异常、缺少编译器或基线漂移都是失败，不能算语言兼容通过。报告保留 Java 和 Rust 原始观察量与 Scheme 原程序。附加 stdout 预期的 Java 用例还核对基线本身，不能两边都出错便算通过。

原报告位置：

- `docs/evidence/differential-foundation.json`：基础集合。
- `docs/evidence/differential-full.json`：完整集合和已知边界。
- `compat/java-baseline.json`：冻结索引和标准导出清单。
- `docs/evidence/java-source-build.json`：本次 Java 隔离编译版本与产物哈希。

报告保存参与验证的 Rust 文件 SHA-256，并检查整个验证期间未变。需要更新 Java 基线时先查看变化，再显式使用 `--freeze`。禁止自动跟随 Java 目录的实时变化，或为了让测试通过而删除失败用例。

## 四、仍需增加的测试

继续扩展冻结 Java 基线之外的规范反例、资源边界和随机组合测试。针对资源配置建立更多 std/no_std、debug/release、MSRV 和跨字宽矩阵。现有基线的 2202 条全部有迁移记录，更新基线后必须重新审计，不能继承当前覆盖数字。

增加分配失败注入、每一安全点取消、GC 压力下每类对象及续延的 root 测试；对 native 错误、重入、阻塞、过期恢复和 VM 销毁建立生命周期合同。采用可复现 seed 和自动最小化的 Reader/编译器 fuzz，未来对外部字节码增加格式 fuzz。

工业嵌入式验收还必须在真实 MCU、RK3576 和真实 Parrot 中执行相同标准语料。记录 RAM/栈峰值、固件大小、GC 暂停、启动时间、吞吐、取消时延、长时间驻留代码、连续任务和泄漏。宿主回调和大数原语没有分片前不得声称硬实时。

## 五、证据解释

基础集合全部通过仅表示这些已列用例与冻结 Java 一致。完整集合失败时，项目的“完全复刻”目标仍未完成。CI 尚未实际运行、交叉检查没有链接、示例未引入 Parrot、没有板级执行，都必须分别写明；不能用邻近层次的成功代替缺失验收。
