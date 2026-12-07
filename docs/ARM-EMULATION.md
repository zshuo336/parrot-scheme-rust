# ARM64 用户态仿真验证

当前端口缓冲候选`arm-emulation-port-buffer-20261124-r01`全部5269项通过：std2242、
no_std1956、共享1068及分配故障3项，来源不变。原件通过远端持久日志完整收集；
下文Root及更早候选是历史，不继承给新语言修改。独立Cortex-M当前固件1086项、
栈测量和OOM终止见[无OS固件仿真](MCU-EMULATION.md)，仍不代表真实板测。

2026-11-24当前Root候选`arm-emulation-roots-20261124-r02`完整5265项全部通过：std2240、no_std1954、共享1068及分配故障3项，源码不变。结果由远端持久日志完整收集；首轮聊天中断后缺最终原件的观察继续保留。ARM64 std/no_std各9项Root分配和各32轮并发专项独立通过。前一GC候选5260项保持其历史身份。后续新增Cortex-M系统固件流程见[无OS固件仿真](MCU-EMULATION.md)，不混同两种目标及测试计数。

本流程在指定远端的私有环境中真正执行 ARM64 指令产物，补充 x86_64 回归和交叉检查。用户于2026-11-23确认暂无 MCU 或 RK3576 真机；板级验收仍保留在 T05-04、T05-05，不能由本流程替代。批次是否成功及实际计数以固定原始报告为准。

## 环境与隔离

所有命令通过本机 `tools/remote.sh run` 转发至 `~/parrot/lang/scheme`。禁止在本机编译、测试或安装依赖。

模拟器归档固定为 Ubuntu `qemu-user-static_8.2.2+ds-0ubuntu1.18_amd64.deb`，下载源为 `https://archive.ubuntu.com/ubuntu/pool/universe/q/qemu/`，SHA256 为 `5bb397f66063efa349f6fd5cb3b68cd96f29edd0994e4ba5115cf0859a716bf0`。下载先校验摘要，再用已有 `dpkg-deb --extract` 解包至 `.env/qemu/8.2.2-ubuntu1.18`。不安装系统包、不执行包维护脚本、不注册 binfmt、不修改系统默认工具链。

以显式 `qemu-aarch64-static -cpu cortex-a72` 执行目标程序；CPU 型号仅表示本次用户态指令模型。RK3576 的芯片、外设、Linux 内核、调度、DDR、功耗及板级配置均不由这一选项复现。

Rust 目标为 `aarch64-unknown-linux-musl`，使用私有 Rust 1.93.0 中的 `rust-lld`，设置稳定的 `-C linker-flavor=ld.lld -C link-self-contained=yes`。不安装交叉 GCC 或系统 C 库；构建产物仅写入 `.env/target-arm-emulation`，与常规工程和 MSRV 产物隔离。

## 执行顺序

仅在没有活跃测试和证据注册时同步。准备工具和每轮报告都必须使用新名称，失败原件保留。

```sh
bash tools/remote.sh sync
bash tools/remote.sh run python3 tools/provision_arm_emulator.py \
  --report docs/evidence/arm-emulator-provision-新批次.json
bash tools/remote.sh run python3 tools/run_arm_emulation.py \
  --reference docs/progress/evidence/differential-20261123-r42/raw.json \
  --migration docs/progress/evidence/java-migration-20261123-r57/raw.json \
  --report docs/evidence/arm-emulation-新批次.json
```

参考文件必须是相同语言源码候选的完整成功证据；修改语言源码后，先重跑迁移及差分，不能沿用上述候选。执行工具拒绝不匹配的源码摘要或已有报告路径。

## 验证内容

1. 分别以默认特性及 `--no-default-features` 执行 release 模式的内部单元、自动迁移语言、人工运行时、基础语言和属性五套测试。检查五组真实测试摘要、零失败/忽略/过滤，并核对迁移报告列出的自动测试确实出现。
2. 复用正式 `heap_allocation_probe.rs` fixture，由宿主明确启动三个 ARM 进程，阈值为16384、65536及262144字节。不依赖系统 binfmt 运行子进程。验证堆槽一次性分配失败后的结构化错误、账本和恢复；不代表全域持续 OOM 可恢复。
3. 构建 ARM64 `scheme-probe`，校验 ELF64、小端及 `e_machine=183`。逐例执行同一份922例共享 Scheme 程序，将输出、值束、错误类别和退出观察量与固定 JVM 结果比较；不对程序做 ARM 专用改写。
4. 报告记录源码、工具、模拟器、链接器、参考报告及目标产物摘要，保存全部命令、退出码、stdout/stderr和逐例结果，核对验证期间源码未变化。

`no_std` 指语言核心关闭默认 std 特性，测试框架仍使用 ARM64 Linux/musl 进程及宿主分配器。它不是裸机运行，更不是没有分配器的 MCU 配置。CLI 多进程套件、实际 Parrot ARM 运行、操作系统能力及完整原始 JVM 宿主测试不在此批次范围，分别由各自矩阵和板测承担。

## 失败与证据

准备工具首轮把 QEMU CPU 帮助退出码1误判为失败，原件保留在 `arm-emulator-provision-20261123-r01-failed`；修正后 r02 的三个准备步骤通过。ARM执行首轮使用不稳定的 `gnu-lld` 参数被稳定Rust拒绝，原件保留在 `arm-emulation-20261123-r01-failed`；后续批次使用 `ld.lld`。工具配置失败不计为语言用例通过。

只有完整批次退出0、两组五套测试通过、三个分配探针通过、全部共享程序观察量一致且源码不变，才能登记这一仿真范围成功。延迟、吞吐和内存数字受 QEMU 及远端主机影响，不作为 MCU 或 RK3576 的性能合格依据。
