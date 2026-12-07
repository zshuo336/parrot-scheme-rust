# Parrot 独立许可候选

2026-11-24，根据项目负责人“选择一个相对严格的商用受管制的开源协议”的指示，
为固定 Parrot 来源中的 `parrot`、`parrot-api`、`parrot-api-derive`、`parrot-config`
四个包选择 `AGPL-3.0-only`。实际策略在
`compat/parrot-license-policy.json`，不修改活动 Parrot 项目或原冻结快照。

## 商业使用与组合分发

AGPL 允许商业使用、收费和商业分发。其严格之处是 copyleft、源码提供以及第 13 条
对修改后的网络交互版本的对应源码提供要求，而不是禁止商用。需要保密源码的商业
客户，可以由拥有相应权利的权利人另行授予商业许可证；当前补丁没有自动授予此类许可，
也没有实现授权服务器、设备计数或收费机制。

语言核心 `parrot-scheme-rust` 与独立 CLI 继续使用 `MIT OR Apache-2.0`，不依赖
AGPL 框架。适配器自身原有许可保持，链接四个 AGPL 包形成的组合发行需要履行 AGPL
及第三方依赖的通知和源码提供义务。不能只分发语言核心的宽松许可就声称整个组合
发行均为宽松许可。既有 MIT 版本的授权不能追溯撤回；候选保留原始声明的审计记录，
也不会重授第三方依赖的许可证。

## 来源与隔离

固定基线为 `cd964df86707ce10d36d68bcbe21fa21da1a96e9`。许可证全文取自 SPDX
license-list-data 的 `v3.26.0` 标签，文件 SHA256：
`d8a6cc31abc16b6748c7a21f21611f5a1ec33f67d22ca23d7da1c19b95496bee`。
GNU 官网本次连接失败，实际来源和摘要以策略文件中登记的 SPDX 地址为准。

工具 `parrot_license_candidate.py` 将冻结来源复制到远端项目的独立 `.env` 目录，
仅变更四份 Cargo 清单中的包许可字段，分别增加四份完整许可正文。所有其他文件
逐字节保持。独立补丁为 `patches/parrot/parrot-agpl-20261124-r01.patch`，
SHA256 为 `541124e0c8f9fef7f15076e4ca50d712764f114fecfe3c8f60e1589413df4eb5`。

生成过程另外复制一次原冻结来源，实际应用交付补丁，再将全部文件及新增文件与
候选比较。不是仅核对八个目标文件的存在。冻结快照始终按原文件全集核对；补丁
候选以原始归档、策略、补丁和有效文件全集四个身份记录，不冒充原提交。

## 验收与重放

许可生成批次 `parrot-license-policy-20261124-r01` 七项通过。首轮独立许可清单
`license-parrot-agpl-20261124-r01` 的 129/129 个锁定包都有可核对的许可材料；
该清单绑定生成时的语言核心源码。实际编译集成使用独立适配器副本重定向到许可
候选，保留原适配器和框架不变。后续语言源码变更需要新的候选报告，不能继承旧
清单中的源码摘要。

以下命令仅在指定远端隔离环境运行，报告编号必须使用新名字：

```sh
bash tools/remote.sh run python3 tools/parrot_license_candidate.py \
  --id 新许可候选 --report docs/evidence/新许可候选.json
bash tools/remote.sh run python3 tools/build_license_inventory.py \
  --manifest parrot --parrot-candidate .env/parrot-licensed/新许可候选/candidate.json \
  --id 新许可清单 --report docs/evidence/新许可清单.json
bash tools/remote.sh run python3 tools/run_parrot_integration.py \
  --parrot-candidate .env/parrot-licensed/新许可候选/candidate.json \
  --report docs/evidence/新许可集成.json
```

清单是来源与材料完整性证据，不是全部第三方权利的法律认定，也不是正式商业
合同。正式组合发行还需包括对应源码、构建材料、变更说明、完整许可通知和适用的
网络源码入口；当前源码候选不宣称这些产品发行条件已经全部完成。
