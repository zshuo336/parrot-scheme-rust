#!/usr/bin/env bash
# CI 仅读取提交对象，验收进程始终从指定远端工作区启动。
set -euo pipefail
root="$HOME/parrot/lang/scheme"
[[ $PWD == "$root" && $(id -un) == "${SCHEME_BUILD_USER:?configure the runner account}" ]]
hostname -I | tr ' ' '\n' | grep -Fxq "${SCHEME_BUILD_ADDRESS:?configure the runner address}"
if [[ $# != 3 || ! $3 =~ ^[a-z0-9][a-z0-9-]*$ ]]; then
    printf '%s\n' '用法：bash tools/env-run.sh bash tools/run_ci.sh <Git目录> <完整提交> <批次>' >&2
    exit 2
fi
checkout=$(realpath "$1")
commit=$2
batch="ci-$3"
receipt="docs/evidence/$batch"
exec 9>"$root/.env/ci-validation.lock"
flock 9
python3 tools/ci_inputs.py "$checkout" "$commit"
python3 tools/test_ci_inputs.py
python3 tools/check_execution_environment.py --report "$receipt-environment.json"
python3 tools/verify.py --report "$receipt-engineering.json"
python3 tools/run_numeric_call_allocation.py --batch "$batch-numeric-calls"
python3 tools/run_parrot_integration.py \
    --parrot-candidate .env/parrot-licensed/parrot-agpl-20261124-r01/candidate.json \
    --report "$receipt-parrot.json"
python3 tools/ci_inputs.py "$checkout" "$commit"
printf '提交 %s 的执行环境、工程、数值分配与 Parrot 报告：%s-{environment,engineering,numeric-calls,parrot}.json\n' "$commit" "$receipt"
