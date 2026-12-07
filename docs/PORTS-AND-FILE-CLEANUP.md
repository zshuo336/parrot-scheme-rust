# 端口读取边界与文件关闭合同

## 文件选项

三个文件打开过程都从标准 `file-options` 枚举域读取选项。下面的过程读取文件首字节，结束时关闭端口。

```scheme
(import (rnrs))
(define (first-byte path)
  (call-with-port (open-file-input-port path (file-options))
    (lambda (port) (get-u8 port))))
```

在参数中省略选项与传入 `(file-options)` 等效。需要选项时可写
`(file-options no-create no-truncate)`。用 `make-enumeration` 自行创建枚举会得到独立的域，即使三个符号及其顺序与标准域相同。把这样的集合或它的空集直接传给打开过程会触发断言条件。VM 在创建、截断或打开文件前完成检查。用 `enum-set-projection` 显式投影至标准域时，所得集合可以用作文件选项。

## 宿主输出捕获

VM 在内存中捕获标准输出和错误输出时，为每个通道分别保留最多三个尚未组成完整 UTF-8 字符的字节。跨写入补全的字符只提交一次。例如先写入 `#vu8(226)`，再向同一通道写入 `#vu8(130 172)`，得到 `€`。正常结束时，未补全的前缀按 JVM 的增量解码规则生成替换字符。

一次捕获写入先检查原始字节限额，再检查解码工作量和目标文本空间。如果 VM 在提交前返回资源错误，或在写入过程中观察到取消，先前的输出文本、未完成前缀和已提交字节计数都保留。已经消耗的累计工作量及分配额度仍计入本次求值。宿主自行提供 `HostIo` 时，外部设备已经接收的字节受该宿主的写入与刷新合同约束。

后续有界增长：内存端口即使只差一个单元达到LIMIT，Vec::resize也可能将近4MiB的
克隆缓冲倍增到约8MiB，超过端口自身需要。当前增长先计算必需长度与有界几何余量，
使用try_reserve_exact预留，成功后才resize和复制；额外容量不超过既有LIMIT，失败
返回Resource。端口超出LIMIT仍只提交允许的前缀，再返回原Restriction；seek后的
补零与覆写保留尾部保持。新增两项直接回归通过，完整迁移/差分/工程按新候选复验。

2026-11-24端口输出后续候选：输出原语入口先获得端口快照以校验方向与种类，随后
`write_data`再次获取当前端口。旧入口的完整缓冲Vec会一直存活到写入返回，形成两份
临时快照。现在在检查成功后显式释放入口快照，再准备数据和进入写入器，保留原检查
顺序、错误类别和副作用顺序。Cortex-M全共享的原4MiB连续申请失败已固定；新源码
必须重新完成迁移、差分及目标验证，不直接继承旧Root候选成功。

本说明对应2026-11-24的端口和文件清理修订。验收批次以进度页面及原始报告为准，
实现说明不作为测试通过证据。冻结JVM来源继续只读，assert独立补丁单独应用。

## 读取与消费位置

冻结实现的固有收集上限为1048576个单元：文本以Unicode标量计数，二进制以字节计数。
这是本项目的兼容合同，不是R6RS要求所有实现采用相同容量。

- `get-string-all`和`get-bytevector-all`先消费限额以内的数据，再前瞻下一个单元。
  若仍有数据，抛出可捕获的`&implementation-restriction`，前瞻的数据保留给后续读取。
  限额恰好遇到EOF时正常返回结果；输入原本为空时返回EOF对象。
- `get-line`先取下一个字符，再依次判断EOF、换行、容量和普通追加。
  因此长度正好到达限额后遇到EOF或换行仍成功，遇到普通字符则抛出限制条件，
  这个超限字符已经被消费。解码错误在其位置抛出，不改写成容量错误。
- `get-string-n`、`get-bytevector-n`继续单独验证调用者提供的计数；本次没有提高
  已有固有上限，也没有修改差分容差。

自定义端口沿用Scheme回调调度，不增加回调请求长度、不提前读取多个字符。
全量收集以1024单元块保存；行收集改为1024字符块，避免为每个字符永久保留一个pair。
文本块仍按原顺序合并，返回值可变。转码自定义端口使用同一套读取和前瞻过程。
原生行读取边消费边积累结果，使宿主流缓冲能按已有4096单元规则压缩，
避免反复扫描或复制整条未消费长行。

高容量专项必须同时提高语言指令预算和累计逻辑资源预算。只调整Java堆或
`ResourceLimits`而保留`Engine.evaluate`默认1000万指令，不足以抵达百万字符回调边界。
早期预算不足、夹具遗漏导入、字符打印预期及显式终止的探针报告全部保留，不能算通过。

## 文件驱动接口

默认`std`配置中，`Vm`、`Engine`及其`Interaction`均注入`OsFileSystem`，
与冻结JVM默认宿主保持一致。需要撤销文件能力的宿主必须显式设置
`EngineConfig { filesystem: None, ..Default::default() }`或调用VM能力接口。
`Engine`模块仅在`std`配置编译；`no_std + alloc`的默认VM没有操作系统文件能力，
需要设备宿主自行注入文件系统。本次不新增沙箱或路径授权机制。

`FileHandle::close(self: Box<Self>) -> FileResult<()>`消费句柄所有权。
无论成功或失败，句柄都从会话登记表退役，不能再次读写或重复关闭。
旧驱动默认通过Drop释放资源；需要报告关闭错误的VFS、闪存或设备驱动应实现此方法。
包装其他驱动的适配器也应转发`close`，仅实现Drop无法转发底层关闭错误。

`std`的Unix文件实现通过固定版本nix的安全封装执行关闭并检查错误，
不调用`fsync`，不新增持久化保证，也不对EINTR重试可能已经退役的描述符。
核心继续使用`#![forbid(unsafe_code)]`。nix只在Unix且启用`std`时参与构建；
MCU和其他`no_std`宿主仍仅依赖FileSystem/FileHandle抽象。
非Unix的标准文件目前仍由Rust标准库Drop释放，尚不能报告原生关闭错误，
这部分不宣称达到Unix的关闭验收范围。

## 错误与清理顺序

显式`close-port`在调用驱动前将端口标记为关闭。关闭失败根据端口方向生成
`&i/o-read`或`&i/o-write`，并保留`&i/o-port`及`&message`。
宿主Error保留驱动cause；Scheme处理器可以检验I/O类别、原端口身份及消息。
捕获失败后重复关闭为幂等操作，旧端口继续拒绝读写。

自动所有者清理只退役底层句柄，不把仍由宿主持有的Scheme端口改写为显式关闭。
此后使用返回端口按冻结JVM合同报告I/O错误并保留原端口身份；显式close-port后的
端口则继续报告关闭端口的Assertion。两类状态不能合并，已有宏资源、取消和
Engine关闭测试专门核对这个区别。首次合并状态导致完整迁移及双工具链工程失败，
原报告保留，修复后的候选必须重新验收。

正常求值结束、未处理异常、取消、交互会话关闭、文件能力替换和宏展开清理
都走同一所有者清理入口。入口按登记顺序尝试所有句柄，首次失败为清理主错误，
其余错误记入`suppressed`；若求值已有错误，则保留它并附加清理错误。
即使错误条件的分配预算耗尽，也继续关闭剩余句柄，并保留资源错误类别。
替换文件系统时若关闭失败，先返回失败；所有旧句柄已经退役，调用者可以重试替换。

Vm或会话的Drop只提供尽力清理，无法把错误返回给调用者。需要验收关闭结果的宿主
应显式关闭Engine或交互会话，并处理返回的错误。这里只覆盖可返回的驱动失败；
不承诺捕获宿主panic、进程终止、掉电或全域真实内存耗尽。

## 验证入口

所有命令从本机转发到指定远端执行：

```sh
bash tools/remote.sh run python3 tools/run_port_read_limit_review.py --help
bash tools/remote.sh run python3 tools/run_update_regression.py --suite file-close --report docs/evidence/新的批次.json
bash tools/remote.sh run python3 tools/run_update_regression.py --suite file-close --no-default-features --report docs/evidence/另一个批次.json
bash tools/remote.sh run python3 tools/run_update_regression.py --suite unit --filter read_limit_tests --report docs/evidence/新的原生边界批次.json
```

文件关闭故障注入检查类别、消息、身份、幂等、全部尝试、错误汇总、取消与Drop、
交互和宏展开、能力替换重试、预算失败后的关闭及同VM恢复。
它不依赖人为破坏进程文件描述符，也不把可注入驱动失败等同于所有文件系统故障。
