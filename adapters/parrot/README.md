# Parrot Scheme 独立 Actor 适配

本crate将`parrot-scheme-rust`嵌入固定版本的Parrot Thread Actor。
它具有独立workspace与Cargo.lock，标准语言核心无需Parrot依赖。

## 来源与构建隔离

固定提交为`cd964df86707ce10d36d68bcbe21fa21da1a96e9`，来源及Git归档摘要见
`compat/parrot-baseline.json`。只使用归档，不读取Parrot活动工作区的未提交代码。
升级时建立新快照、修改固定依赖路径并重新验证，旧快照和证据继续保留。
Tokio的补丁在本workspace重复声明，因为依赖workspace的patch不会传递到消费方。

独立宿主同时使用语言 crate 和适配器时，将同一冻结快照的 `crates/parrot` 显式列入宿主的
`[dependencies]`，并在根清单提供快照 Tokio 的补丁。数值类型使用语言仓库提供的
`cargo --config /绝对路径/.cargo/scheme-dependencies.toml` 配置。已在 Cargo 1.93
的离线宿主验证此组合；在此次嵌套快照布局中，省略直接依赖会使 Cargo 在解析
Parrot 的 `workspace.dependencies.bincode` 时找错工作区。

所有构建与测试只能在指定远端执行。先传输Git归档到`.runtime/parrot-source.tar`，
通过`tools/prepare_parrot_snapshot.py --archive .runtime/parrot-source.tar`核对及安装，
再用独立`.env`中的Cargo下载依赖和生成本crate的锁文件。固定锁文件后，
`tools/run_parrot_integration.py --report docs/evidence/parrot-integration-r01.json`
以离线锁定方式验证格式、Clippy和真实Actor测试。

## 消息合同

`SchemeActor::from_vm(vm, slice)`接收已配置且未运行的Vm和1至1000000的派发片长。
宿主可在转移所有权前注入NativeLibrary、HostIo、FileSystem及资源配置。
VM执行和端口清理由Actor所有者完成；消息与结果不传出Root或堆裸索引。
失败使用独立`Failure`快照，保留错误分类、文本、位置、普通Datum、调用轨迹和
递归清理错误；不传出原始`Error.condition`及任意宿主cause对象。`has_host_cause`
只记录宿主原因是否存在，不执行外部错误的Display代码，也不传出其对象身份。
Parrot ThreadContext要求Actor满足Sync；适配层以Mutex封装仅Send的机器状态，
handler通过独占`&mut self`和`Mutex::get_mut`操作VM，不在用户回调或await期间持锁。

- `Execute`：generation必须严格递增；运行中返回Busy，旧generation返回Stale。
- `Resume`：只推进当前generation；Ready表示仍可派发，Waiting表示等待宿主完成。
- `Cancel`：仅取消当前generation；资源退休后返回Cancelled或携带清理错误的Failed。
- `Stop`：关闭当前执行及宿主会话；该Actor停止接受新的程序。

generation为u64，达到最大值后需新建Actor，不能回绕复用。重复Resume可以读取当前
终结结果；过期Resume、Cancel、Stop均不改变当前运行。PendingToken的迟到完成
由语言VM拒绝；外部事件循环在收到完成信号后发送带generation的Resume。

本适配不自动轮询Waiting，也不在Actor中阻塞等待I/O。宿主负责通过工作信号安排Resume；
不会启动隐藏的全局调度器。run_slice的派发额度不能保证编译、GC和大数操作的硬实时界限。

## 验证边界

远端 x86_64 Linux 的 release 基准使用共享 ThreadActorSystem，配置 4 个工作线程并关闭弹性扩容。每个 Actor 持有完整标准库 VM，按消息更新自己的计数器。128 个 Actor 顺序创建时间的三轮中位数为 1.505 秒，创建后相对进程基线的 RSS 增加 272.40 MiB，运行短消息后增加 273.43 MiB。该组共核对 12288 次独立更新。64 到 128 个实例的创建后 RSS 增量折合约 2.07 MiB/个，包含 Actor、VM 和分配器开销。[常驻实例原始报告](../../docs/evidence/input-snapshot-20261202-r01-actor-density.json)

单独的吞吐实验固定 16 个已预热 Actor，每条请求发送短 Scheme 源码，计时包括消息往返、编译和执行。1、4、16 个请求同时在途时，三轮吞吐中位数分别为 14979、44925、48370 次/秒，对应 P95 往返时间为 108、149、540 微秒。业务对象、长脚本、消息积压和目标板都会改变这些数字。RK3576 与 MCU 的实际容量等待真机测量。[并发请求原始报告](../../docs/evidence/input-snapshot-20261202-r01-actor-inflight.json)

真实 ThreadActorSystem 的 11 项测试覆盖分片、多值、源码错误、Busy 和 Stale、无限循环取消、
后续任务、异步完成、Stop退休、迟到回调和截止时间。该结果不代表Actix或设备验证。
截止时间使用注入的手动时钟精确触发，另有框架直接关闭时的等待资源退休测试。
错误快照测试在接收方继续持有失败消息时触发下一次执行及GC，验证被raise的宿主
资源已释放；另验证递归清理错误和cause所含Root不会逃出快照转换。
`parrot-integration-20261121-r04`的8/8及独立crate的fmt、Clippy全部通过。

每轮运行还验证 128 代并发完成与取消，检查两个请求和重复恢复得到同一终态，每代只关闭一次。
宿主关闭失败用例分别从取消、恢复和停止入口注入 I/O 错误，核对返回的主错误、附带错误和下一次调用。
适配器构建产物保存在本项目的 `.env/target-parrot-adapter/<框架提交>`。语言 workspace 和上游 Parrot 各自管理构建目录。

## 远端持续集成

开发者在指定主机的项目目录中运行下方命令。Git 目录提供待验提交的对象，远端工作区保存已同步的源码、私有工具链和固定框架快照。

```sh
bash tools/env-run.sh bash tools/run_ci.sh <Git目录> <完整提交摘要> <新批次名>
```

入口在执行前后逐项核对源码、用例、工具、锁文件和补丁。输入不一致时列出差异文件。每个批次分别生成环境、双工具链工程及许可快照上的 Actor 集成报告，保存在 `docs/evidence/ci-<批次名>-*.json`。

GitHub Actions 使用 `parrot-scheme-isolated` 标签定位同一主机的 Linux x64 runner，工作目录放在项目的 `.env` 下。工作流读取指定提交的 Git 对象，并从已同步的远端项目执行命令。平台触发需要仓库已连接这个 runner。本机日常开发可直接通过 SSH 调用同一入口。
