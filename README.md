# parrot-scheme-rust

面向嵌入式设备的 Rust 原生 Scheme 语言实现，可由独立程序或 Parrot Actor 嵌入。只实现语言层，不包含 Android、设备控制或业务服务。

当前已经实现冻结 Java 基线的标准语言、宏、库阶段、运行时与宿主嵌入接口。2202/2202 条 Java 审计断言实际通过，未迁移 0 条；完整双 VM 差分 231/231、工程门禁 11/11 通过。Rust 1.85 与 1.93 均通过 1285/1285 项 workspace 和 1107/1107 项 no_std 测试，无失败或跳过。原始报告、源码哈希及独立验收边界见 [执行进展](docs/PROGRESS.md)。

Java 对照项目的实际名称为 `parrot-scheme-jvm`，本项目始终独立命名为 `parrot-scheme-rust`。项目路径独立，不依赖实时 Parrot 工作区，不修改 Java 源码。基线源码与依赖的 SHA-256 记录在 `compat/java-baseline.json`，差分使用在本目录隔离重编译的 Java 源码。旧 JAR 已发现落后于源码，只保留哈希用于审计。

## 开始使用

本项目目前按用户要求在专用远端执行全部编译与测试。本机只编辑和同步。环境隔离位置、操作入口见 [远端构建说明](docs/REMOTE_BUILD.md)。以下 Cargo 命令均应在远端经 `tools/env-run.sh` 执行，或使用本机的 `tools/remote.sh run` 转发。

```sh
cargo run --offline --bin parrot-scheme-rust -- examples/tail-sum-display.ss
cargo run --offline --bin parrot-scheme-rust -- -e '(+ 9223372036854775807 1)'
cargo run --offline -p parrot-scheme-rust --example embedded_actor
cargo test --offline --workspace
python3 tools/verify.py
```

首次构建需要依赖缓存；联网机器可先运行 `cargo fetch --locked`。本次开发环境已有依赖缓存。`verify.py` 还要求安装 `thumbv7em-none-eabihf`、`wasm32-unknown-unknown`、`aarch64-unknown-linux-musl` 目标。

## 已实现的语言能力

- R6RS 风格 Reader：Unicode 字符、字符串、列表、点尾列表、向量、字节向量、嵌套注释、datum 注释、数值前缀。
- Rust 字节码、闭包、可变词法单元、显式调用帧、proper tail calls、尾位置 `apply`。
- `if/begin/lambda/define/set!`、`let/let*/letrec/letrec*`、named let、内部定义、短路逻辑。
- `cond/case/case-lambda/when/unless`、多值、`let-values/let*-values`、多次调用续延。
- 任意精度精确整数、有理数、二进制 64 位浮点基础运算与混合精度比较。
- 复数、fixnums/flonums/bitwise、固定 Unicode 数据和标准容器，已通过冻结 Java 基线边界测试。
- 基础列表、字符串、向量、字节向量、不可变字面量与可变构造对象。
- 可回收循环对象的追踪式 GC、资源限制、指令分片、取消、显式宿主函数注册。
- 文本与二进制内存端口、转码器及六类回调端口；回调在同一个 VM 中执行，可保留续延与异常动态上下文。
- `no_std + alloc` 核心；默认 `std` 方便桌面和 Linux 使用。
- 卫生宏、syntax-rules、syntax-case、identifier-syntax、语法对象及 quasisyntax。
- library 导出隔离、版本与组合 import、精确整数 phase、共享展开状态及展开中重入 eval。
- dynamic-wind、异常条件、记录、枚举、稳定排序、哈希表和 R5RS 兼容环境。
- 文件系统与标准流能力注入、UTF-8/16/32 转码、流式 Reader 和准确 UTF-8 字节位置。
- Root 句柄、类型化 NativeLibrary 与 HostReference、异步挂起、Fiber、独占线程 Executor。
- 可复用交互会话、REPL、断点、步进、检查器与有界调试快照。
- 编译后字节码控制流验证；取消贯穿读取、展开、编译、验证和运行阶段。

这些能力的验收针对冻结 Java 基线。它不构成对所有 R6RS 程序的数学证明，也不代替 MCU/RK3576 实机测试。源位置推导、不可达代码回收、内存账本、分配失败恢复和硬实时仍有工程边界，见 [架构](docs/ARCHITECTURE.md)。

## Rust 嵌入接口

```rust
use parrot_scheme_rust::{Limits, RunState, Vm};

let mut vm = Vm::new(Limits::default())?;
vm.start("(let loop ((n 10000)) (if (= n 0) 42 (loop (- n 1))))")?;
loop {
    match vm.run_slice(128)? {
        RunState::Yielded => { /* 交还宿主调度器，稍后再次调用 */ }
        RunState::Complete(result) => {
            assert_eq!(result.values, vec!["42"]);
            break;
        }
        RunState::Waiting { .. } => { /* 异步能力由宿主回调发布结果，再继续派发 */ }
    }
}
# Ok::<(), parrot_scheme_rust::Error>(())
```

简单同步扩展可用 `Vm::register` 交换拥有所有权的 `Datum`。正式扩展使用具名 `NativeLibrary`、`NativeFunction` 和受限 `NativeContext`；异步函数用 `PendingToken` 发布结果，取消和清理始终在所有者线程执行。`Root` 保存对象身份，`HostType<T>` 封装外部对象。默认不注入文件系统或设备驱动。同步回调不应阻塞；完整示例在 `crates/scheme/examples/embedded_actor.rs`。

`Engine` 管理至多四个活动 Fiber，`SchemeExecutor` 提供有界提交与独占工作线程。VM 可以转移所有权，Engine/Fiber 不可跨线程操作。跨线程使用 Cancellation、PendingToken 或 ThreadInterrupt。后者是 Rust 明确的协作中断接口，不会自动接收操作系统线程信号。

## Java 差分

```sh
python3 tools/compat.py \
  --java-root /path/to/parrot-scheme-jvm \
  --java-home /path/to/jdk11
```

基础集合与完整集合严格分开。追加 `--full` 会运行 Java 已有全部 R6RS JSON 用例和边界用例。首次切换 Java 基线需要审查后显式传 `--freeze`。工具分别比较输出、最终值列表、异常码和 Scheme 退出状态，不只比较进程是否成功。完整 JUnit 断言另由 `tools/run_java_tests.py` 验收。

Java 重编译使用 JDK 11、ICU4J 74.2 与 commons-numbers-complex 1.2，默认从 `~/.m2/repository` 只读取得固定依赖，可用 `--maven-repo` 指定缓存。基线 Java 源码、语料和依赖均复制并校验到本项目 `.runtime/compat/`，不会在原 Java 目录执行构建。

## 文档与证据

- [架构与嵌入设计](docs/ARCHITECTURE.md)
- [完整执行计划与验收条件](docs/PLAN.md)
- [语言使用与兼容边界](docs/LANGUAGE.md)
- [测试、目标平台和证据说明](docs/TESTING.md)
- `compat/java-baseline.json`：冻结源码、JAR 与各标准库导出清单。
- `docs/evidence/`：真实运行报告，保留失败项，不能用基础集合替代完整兼容门禁。

MCU 交叉编译通过仅说明语言库可编译。还需要板级 allocator、启动代码、链接、内存测量和硬件运行验收。`no_std` 不等于无堆、固定内存或硬实时。
