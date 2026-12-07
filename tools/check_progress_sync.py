#!/usr/bin/env python3
"""同步前拒绝遗漏或改写远端已经登记的证据批次。"""
import json
from pathlib import Path
import sys

ROOT = (Path.home() / 'parrot/lang/scheme')


def index_batches(value):
    batches = value.get('batches')
    if not isinstance(batches, list):
        raise ValueError('缺少证据批次列表')
    result = {}
    for batch in batches:
        if not isinstance(batch, dict) or not isinstance(batch.get('id'), str) or not batch['id']:
            raise ValueError('批次编号非法')
        if batch['id'] in result:
            raise ValueError('重复批次:' + batch['id'])
        result[batch['id']] = batch
    return result


def conflicts(existing, proposed):
    previous = index_batches(existing)
    incoming = index_batches(proposed)
    return [identity for identity, batch in previous.items() if incoming.get(identity) != batch]


def main():
    if Path.cwd() != ROOT:
        raise SystemExit('只允许在指定远端项目目录执行')
    proposed = json.load(sys.stdin)
    current = ROOT / 'docs/progress/current.json'
    index_batches(proposed)
    changed = conflicts(json.loads(current.read_text()), proposed) if current.exists() else []
    if changed:
        print('拒绝同步：本机进度缺少或修改了远端批次：' + ','.join(changed), file=sys.stderr)
        print('先拉取远端current.json并保留本机待提交说明，再同步。固定证据不会被覆盖。', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
