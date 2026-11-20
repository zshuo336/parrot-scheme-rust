#!/usr/bin/env bash
# 本机只同步和显示结果；所有构建与测试均通过远端隔离环境执行。
set -euo pipefail
SCHEME_ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
SCHEME_HOST="${SCHEME_REMOTE_HOST:?configure the dedicated SSH host}"
SCHEME_REMOTE_ROOT="${SCHEME_REMOTE_ROOT:?set the absolute remote workspace}"
SCHEME_SOCKET="${SCHEME_SSH_CONTROL_PATH:-/private/tmp/parrot-scheme-build-ssh.sock}"
SCHEME_SSH=(ssh -S "$SCHEME_SOCKET" -p 1922 -o UserKnownHostsFile=/private/tmp/parrot-scheme-build-known-hosts -o StrictHostKeyChecking=accept-new)
case "${1:-}" in
  sync)
    rsync -a --exclude target --exclude .env --exclude .git --exclude docs/evidence --exclude .runtime/test-catalog --exclude '**/classes/' --exclude '*.class' --exclude .DS_Store \
      -e "ssh -S $SCHEME_SOCKET -p 1922 -o UserKnownHostsFile=/private/tmp/parrot-scheme-build-known-hosts -o StrictHostKeyChecking=accept-new" \
      "$SCHEME_ROOT/" "$SCHEME_HOST:$SCHEME_REMOTE_ROOT/"
    ;;
  run)
    shift
    printf -v SCHEME_COMMAND '%q ' "$@"
    "${SCHEME_SSH[@]}" "$SCHEME_HOST" "cd $SCHEME_REMOTE_ROOT && bash tools/env-run.sh $SCHEME_COMMAND"
    ;;
  pull-evidence)
    rsync -a -e "ssh -S $SCHEME_SOCKET -p 1922 -o UserKnownHostsFile=/private/tmp/parrot-scheme-build-known-hosts -o StrictHostKeyChecking=accept-new" \
      "$SCHEME_HOST:$SCHEME_REMOTE_ROOT/docs/evidence/" "$SCHEME_ROOT/docs/evidence/"
    ;;
  *) printf '%s\n' '用法：bash tools/remote.sh sync | run <命令> [参数...] | pull-evidence' >&2; exit 2 ;;
esac
