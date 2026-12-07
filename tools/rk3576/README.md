# RK3576 离线语言验收

本包提供 AArch64 Linux musl 可执行文件、对应许可清单、Scheme 程序及冻结 JVM 的预期观察值。解包后的 `manifest.json` 记录候选编号、程序数、原件 SHA-256 和载荷摘要。

`independent_build.binaries` 记录初次构建和独立构建的 CLI、探针摘要。新版 ARM 仿真在批次目录中冻结两份二进制，使用其中的 CLI 执行 `(+ 40 2)`，再使用探针运行共享语料。制包时复核产物和实际启动记录，解包后再次执行。`independent_build.cli_origin` 标明 CLI 的来源。旧格式 ARM 报告只固定探针，使用旧报告重新制包时，CLI 摘要由制包阶段的独立构建核对。

在配有 Python 3.8 或更新版本的 RK3576 Linux 板上，从本目录运行以下命令。工作目录需可写，报告路径需尚未存在。

```sh
./bin/parrot-scheme-rust -e '(+ 40 2)'
python3 accept.py --report board-observations.json
```

完整验收先核对载荷，再验证 CLI 返回 42。每个共享程序都由独立进程执行，核对输出、多个返回值、异常码和退出状态。报告保存逐例原始输出、运行时间、系统版本、设备树和内存信息。退出码 0 表示所有语言用例通过。

报告里的 `corpus_reference.revision` 是 JVM 提交，`jvm_reference_sha256` 标识生成本包预期值的差分报告。`planned_tests` 和 `tests` 分别是计划数和已执行数，`passed_tests`、`failed_tests`、`unexecuted_tests` 分别统计通过、失败和未执行的用例。单个用例运行超过 60 秒会记录 `timed_out` 并继续下一例。CLI 启动检查失败会结束本次运行。

要重放软件预验收，可在指定的构建主机传入 `--qemu /绝对路径/qemu-aarch64-static`。报告中的运行环境标为 QEMU 用户态。原生模式要求 AArch64 Linux 且设备树包含 `rockchip,rk3576`。目标板功耗、时延预算、长期运行与 Parrot Actor 的验收另见项目任务 T05-03、T05-05、T05-06。
