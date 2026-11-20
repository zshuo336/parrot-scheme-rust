#!/usr/bin/env bash
# 只为当前子进程设置隔离环境，不修改 shell 配置或系统目录。
set -euo pipefail
SCHEME_ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ "$SCHEME_ROOT" != "$HOME/parrot/lang/scheme" ]]; then
  printf '%s\n' '此入口只允许在指定远端目录执行；请使用 tools/remote.sh run。' >&2
  exit 2
fi
export RUSTUP_HOME="$SCHEME_ROOT/.env/rustup"
export CARGO_HOME="$SCHEME_ROOT/.env/cargo"
export CARGO_TARGET_DIR="$SCHEME_ROOT/.env/target"
export JAVA_HOME="$SCHEME_ROOT/.env/jdk"
export TMPDIR="$SCHEME_ROOT/.env/tmp"
export PATH="$CARGO_HOME/bin:$JAVA_HOME/bin:$PATH"
for SCHEME_EXECUTABLE in "$CARGO_HOME/bin/rustup" "$JAVA_HOME/bin/java" "$JAVA_HOME/bin/javac"; do
  if [[ ! -x "$SCHEME_EXECUTABLE" ]]; then
    printf '独立工具链缺失：%s\n' "$SCHEME_EXECUTABLE" >&2
    exit 2
  fi
done
mkdir -p "$TMPDIR"
cd "$SCHEME_ROOT"
exec "$@"
