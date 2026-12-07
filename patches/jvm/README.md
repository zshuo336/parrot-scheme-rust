# JVM 参考实现的独立修复补丁

## 正式确定性数学修正版

2026-11-24用户明确选择“采用独立修正补丁，Rust与JVM统一确定性行为”。
`assert-deterministic-math-20261124.patch`直接应用原冻结树，包含工作区版assert两方法增量、
普通exp/sin/cos的StrictMath入口及复数exp分量尺度拆分，修改范围为Compiler、ComplexNumbers、
NumericLibrary和CoreSyntaxControlContractTest四文件。补丁SHA256为
`3e337eb7b368be890cb5fce0a272c7115e767b73f4242f2c1cb62999f388f8e0`。
它是完整独立版，不能叠加任何旧assert或数学overlay；旧版本及原失败均保留。
审批记录、候选审查报告及有效文件摘要见`deterministic-math-policy.json`。

普通exp(1)的正式预期由`0x4005bf0a8b145769`改为确定性的`0x4005bf0a8b14576a`。
复数exp不再先产生溢出的半径，710±i*pi/4得到有限分量；非有限值分支与内部幂算法保持原政策。
Rust正式源码与新增回归须重新完整验收；不能用批准记录或旧候选通过代替本次执行证据。

```sh
bash tools/remote.sh run python3 tools/run_jvm_review.py \
  --java-patch patches/jvm/assert-deterministic-math-20261124.patch \
  --report docs/evidence/新的正式JVM批次.json
bash tools/remote.sh run python3 tools/run_deterministic_math_review.py \
  --report docs/evidence/新的正式数学批次.json
bash tools/remote.sh run python3 tools/compat.py --frozen \
  --java-home ~/parrot/lang/scheme/.env/jdk \
  --java-patch patches/jvm/assert-deterministic-math-20261124.patch --full
```

以下候选章节保留审批前的历史状态；是否为正式参考由上面的新补丁和其执行批次裁定。

2026-11-24用户再次确认assert采用共同修正：JVM独立补丁、Rust对齐修正版、旧基线证据保留。
新增`compat/jvm-assert-patch-tests.json`固定工作区版补丁SHA256，并独立映射新增两方法的十个AST登记点。
`jvm-patch-migration-20261124-r01`六项核验通过：补丁摘要、仅新增两方法、原1297方法正文不变、
十登记点映射到完整迁移r27中实际执行的Rust测试、人工阶段退出零、正式及冻结来源不变。
原4236登记点分母不修改；十登记点不是十个独立测试，第一方法的六输入循环保持完整覆盖。
1299项JUnit实际执行证据另行保存，不由映射工具代替。

## 待选择的确定性数学候选

`deterministic-sincos-candidate.patch`只把`NumericLibrary.java`普通实数`sin/cos`
入口改为`StrictMath.sin/cos`。它是独立的政策候选，尚未批准作为正式参考；不在
`jvm_reference_patch.py`正式白名单中，`compat.py --java-patch`不能直接选择它。
候选准备先在私有副本应用已批准的assert补丁，再显式应用本overlay，不修改原项目、
冻结348文件、正式差分参考或Rust数值内核。

候选专项`math-policy-candidate-20261124-r02`对两个函数各8218个固定binary64输入
逐位核对，16436/16436通过；NaN只核对类别。输入和随机种子与此前通用Math扩大
样本相同，旧参考的292处末位差异原件保留。报告明确标记`candidate-only`及
`approved_as_reference=false`；该结果不是正式1059程序差分或完整JUnit验收。
首轮overlay上下文错误发生在执行前，保留`.rej`并据原件生成准备失败诊断；
它不计为Scheme语言缺陷。复数`exp`中间溢出不由本补丁修复，仍单独开放。

```sh
bash tools/remote.sh run python3 tools/run_transcendental_review.py \
  --java-patch patches/jvm/assert-upstream-worktree-20261124.patch \
  --candidate-overlay patches/jvm/deterministic-sincos-candidate.patch \
  --functions sin cos --random-inputs 4096 --release \
  --report docs/evidence/新的数学候选批次.json
```

## 2026-11-24 上游工作区补充复审

只读检查原JVM工作区发现Compiler.java及CoreSyntaxControlContractTest.java有未提交的assert修复，HEAD仍为原冻结提交。保存为`assert-upstream-worktree-20261124.patch`，不覆盖已有补丁、不修改原目录和冻结树。该版本复用Compiler.logical的or控制流，语义同样保留原真值、仅求值一次且不捕获同名局部绑定，新增两个JUnit方法，预期原1297加2为1299；实际通过状态以远端独立批次为准。

检查时两个文件的SHA256分别为`0a9948d0491b27c7347805d11b94c505074716e554db53c890e8806c3c7d359a`及`f67abfa3cdc9efecbfcebe03e449a7b23441e9c9e12e5281e0902003a61cdc6b`。补丁私有副本必须得到同样的两个摘要后才可作为该工作区更新的证据。Rust新增九场景核对0、符号、表达式位置、失败只求值一次、局部遮蔽、宏和eval，并在每次求值后验证同VM恢复。其余真值及对象身份由既有直接回归覆盖；新增测试与原4236登记点分别记录。

两个补丁均直接应用在原冻结树上，不能叠加。标准差分仍须显式选择参考版本，不用上游工作区改动静默替换旧基线。以下为第一份独立补丁及历史验收记录。

用户于2026-11-23选择：发现两实现共有标准缺陷时共同修正，JVM生成独立补丁，Rust对齐修正版并保留旧基线证据。这里的补丁不直接修改原JVM项目或冻结树。

`assert-r6rs-return.patch`适用于冻结提交`3d52ab363387b18415b5e49b2401c0f810ca2ea2`。修改Compiler的assert分派及新增一个JUnit方法；先对表达式求值一次，复制原值用于假值判断，真分支保留原值，假分支清理栈并调用已有assertion-violation。保留JVM原有无`&who`条件及表达式irritant。Rust采用相同控制结构，修复此前额外带`&who`的差异。

R6RS 11.14要求：`If <expression> returns a true value, that value is returned from the assert expression.` 旧两实现返回Unspecified，整数、布尔、空表、字符串、pair身份及结果与副作用共六项独立场景失败；失败批次`assert-standard-20261123-r01-failed`永久保留。

`tools/jvm_reference_patch.py`核对全部348个冻结来源摘要后，把树复制到远端私有`.env`，以`patch --fuzz=0`应用补丁，检查修改文件仅为约定的两个文件。每次使用全新目录；来源提交、补丁及有效源码摘要分别记录，不能把修正版称为未打补丁的原提交。执行后再次核对原冻结树。

所有构建测试只在指定远端执行：

```sh
bash tools/remote.sh run python3 tools/run_jvm_review.py \
  --java-patch patches/jvm/assert-r6rs-return.patch \
  --report docs/evidence/jvm-patched-新的编号.json
bash tools/remote.sh run python3 tools/run_assert_standard_review.py \
  --java-patch patches/jvm/assert-r6rs-return.patch \
  --report docs/evidence/assert-standard-新的编号.json
bash tools/remote.sh run python3 tools/compat.py --frozen \
  --java-home ~/parrot/lang/scheme/.env/jdk \
  --java-patch patches/jvm/assert-r6rs-return.patch --full
```

原始1297个JUnit方法保持不删不改，新增方法使修正版预期1298个。Rust原4236登记点和新assert回归分别记录。共享程序新增十项assert独立预期，再补充and非末表达式值数及纯rest形参调用两个直接反例，最终差分范围为934项。不给旧922或首轮932结果更改标题或内容；修复后的全量报告需绑定新的Rust候选。

最终候选证据：`java-migration-20261123-r59`为4236/4236登记点，`differential-20261123-r44`为934/934，`engineering-20261123-r39`为14/14，`parrot-integration-20261123-r27`为8/8；`assert-standard-20261123-r03`的九项规范场景和十项跨实现观察均通过。JVM补丁版JUnit批次为`jvm-patched-20261123-r01`，1298/1298通过；原冻结来源348文件摘要不变。补丁SHA256为`cfb15369cfd63463c7da711cb0e35bce17c564c0b94693c6fc0c3bc1fdf21a26`。

后续哈希构造器修复候选继续使用同一JVM补丁：迁移r60为4236/4236、差分r45增加四场景至938/938、工程r40为14/14、Parrot r28为8/8；这些结果不改写上述assert候选原报告。哈希缺陷只需修复Rust，JVM补丁范围没有扩大。

未带`--java-patch`仍使用旧冻结参考；新增assert规范程序预期会让该参考失败，这是保留旧缺陷的可观察结果。正式标准对齐以明确带本补丁且通过的新批次为准，不静默重写`compat/java-baseline.json`。
