#!/usr/bin/env bash
# 只为当前子进程设置隔离环境，不修改 shell 配置或系统目录。
set -euo pipefail
SCHEME_ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ "$SCHEME_ROOT" != "$HOME/parrot/lang/scheme" ]]; then
  printf '%s\n' '此入口只允许在指定远端目录执行；请使用 tools/remote.sh run。' >&2
  exit 2
fi
case "${1:-}" in
  --release|--source-update)
    if [[ $# -lt 2 ]]; then
      printf '%s\n' '请在锁选项后提供需执行的命令。' >&2
      exit 2
    fi
    lock_mode=--shared
    if [[ $1 == --source-update ]]; then lock_mode=--exclusive; fi
    shift
    exec flock "$lock_mode" "$SCHEME_ROOT/.env/release-source.lock" bash "$SCHEME_ROOT/tools/env-run.sh" "$@"
    ;;
esac
export RUSTUP_HOME="$SCHEME_ROOT/.env/rustup"
export CARGO_HOME="$SCHEME_ROOT/.env/cargo"
SCHEME_WORKSPACE="$SCHEME_ROOT"
export CARGO_TARGET_DIR="$SCHEME_ROOT/.env/target"
if [[ ${1:-} == --candidate ]]; then
  if [[ ! ${2:-} =~ ^[a-zA-Z0-9][a-zA-Z0-9_-]*$ ]]; then
    printf '%s\n' '请提供 .env 下的候选目录名。' >&2
    exit 2
  fi
  SCHEME_WORKSPACE="$SCHEME_ROOT/.env/$2"
  if [[ -L $SCHEME_WORKSPACE || ! -f "$SCHEME_WORKSPACE/Cargo.toml" || ! -d "$SCHEME_WORKSPACE/crates" ]]; then
    printf '%s\n' '指定候选缺少独立 Cargo 工作区。' >&2
    exit 2
  fi
  export CARGO_TARGET_DIR="$SCHEME_WORKSPACE/target"
  shift 2
fi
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
cd "$SCHEME_WORKSPACE"
exec "$@"
