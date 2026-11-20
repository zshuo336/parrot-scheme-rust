# 独立远端构建与测试环境

根据用户要求，从本次迁移开始，当前电脑只编辑、同步源码与读取报告，不运行编译器或测试。所有 Rust 构建、Java 参考编译、测试迁移生成和验证都在指定远端执行。

- 主机：`${SCHEME_REMOTE_HOST}`，SSH 端口 `1922`。
- 独立项目目录：`~/parrot/lang/scheme`。
- Rustup：项目内 `.env/rustup`；Cargo、注册表和依赖缓存：`.env/cargo`。
- Rust 构建产物：`.env/target`；JDK：`.env/jdk`；临时文件：`.env/tmp`。
- 固定版本：Rust 1.93.0（含 rustfmt、Clippy）、Temurin JDK 21.0.13+9；Java 参考核心使用 Java 11 编译目标。
- 最低版本验证：额外安装 Rust 1.85.0 到同一私有 Rustup 目录，测试产物单独使用 .env/target-msrv-1.85；默认仍为 1.93.0。
- 已安装交叉检查目标：`thumbv7em-none-eabihf`、`wasm32-unknown-unknown`、`aarch64-unknown-linux-musl`。
- 下载归档：`.env/downloads`；冻结 Java 源码和固定依赖：`.runtime/compat`。
- 不使用 sudo、系统包管理器，不修改系统 Java、Rust、默认 PATH、shell 启动文件或用户默认工具链。
- 不把认证密码写入源码、脚本、文档或证据。优先使用现有 SSH 认证。
- 源码同步不使用 `--delete`，也不传输本机 `target`、Java class 或工具链；远端已有环境目录不被同步覆盖。
- 测试证据仅从远端拉取，`sync` 排除 `docs/evidence`，避免本机旧报告覆盖远端的新结果。

本机操作入口：

```sh
bash tools/remote.sh sync
bash tools/remote.sh run cargo test --offline --locked --workspace
bash tools/remote.sh run python3 tools/run_java_tests.py
bash tools/remote.sh pull-evidence
```

`tools/env-run.sh` 检查执行目录必须为指定远端路径，独立 Rustup、Java、javac 必须存在，不通过系统工具链回退；仅在当前命令的子进程内配置工具链与缓存目录。首次下载依赖需要远端访问官方分发站和 crates.io；依赖到齐后验收使用 `--offline --locked`。所有安装版本、归档哈希与验证结果记录到 `docs/evidence/remote-environment.json` 及各验收报告。本机旧测试报告属于迁移前证据，不得标为远端验收。

最低版本回归可显式覆盖当前子进程，不改默认配置：

```sh
bash tools/remote.sh run env RUSTUP_TOOLCHAIN=1.85.0 \
  CARGO_TARGET_DIR=~/parrot/lang/scheme/.env/target-msrv-1.85 \
  cargo test --offline --locked --workspace --no-fail-fast
```

Rust 1.85 首次官方下载缓慢，安装时临时使用 RUSTUP_DIST_SERVER=https://rsproxy.cn 续传；rustup 校验分发归档，未持久化镜像设置。后续测试为 offline/locked，不需要下载源。
