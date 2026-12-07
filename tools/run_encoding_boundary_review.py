#!/usr/bin/env python3
"""核对标准字节向量解码入口的非法序列消费、替换数量和BOM行为。"""
from run_traversal_boundary_review import run_review


def cases():
    rows = [
        ('empty', [], []),
        ('ascii', [0, 65, 127], [0, 65, 127]),
        ('bom-is-data', [239, 187, 191, 65], [65279, 65]),
        ('supplementary', [240, 144, 128, 128], [65536]),
        ('maximum-scalar', [244, 143, 191, 191], [1114111]),
        ('high-surrogate', [237, 160, 128], [65533]),
        ('low-surrogate', [237, 191, 191], [65533]),
        ('surrogate-pair', [237, 160, 128, 237, 176, 128], [65533, 65533]),
        ('surrogate-truncated', [237, 160], [65533]),
        ('surrogate-noncontinuation', [237, 160, 65], [65533, 65]),
        ('surrogate-and-ascii', [237, 160, 128, 65], [65533, 65]),
        ('overlong-three', [224, 128, 128], [65533, 65533, 65533]),
        ('overlong-four', [240, 128, 128, 128], [65533] * 4),
        ('above-maximum', [244, 144, 128, 128], [65533] * 4),
        ('truncated-two', [194], [65533]),
        ('truncated-three', [226, 130], [65533]),
        ('truncated-four', [240, 144, 128], [65533]),
        ('invalid-leads', [128, 191, 192, 193, 245, 255], [65533] * 6),
        ('valid-between-errors', [255, 194, 162, 237, 160, 128], [65533, 162, 65533]),
    ]
    result = []
    for name, data, expected in rows:
        source = '(map char->integer (string->list (utf8->string #vu8(' + ' '.join(map(str, data)) + '))))'
        result.append(('utf8/' + name, source, '(' + ' '.join(map(str, expected)) + ')'))
    for width, data, expected in [
        (16, [216, 0, 0, 65], [65533, 65]),
        (16, [220, 0], [65533]),
        (16, [216, 0, 220, 0], [65536]),
        (16, [216, 0, 65], [65533, 65533]),
        (32, [0, 0, 216, 0], [65533]),
        (32, [0, 17, 0, 0], [65533]),
        (32, [0, 1, 0, 0], [65536]),
        (32, [0, 0, 0, 65, 0], [65, 65533]),
    ]:
        for little in [False, True]:
            size = width // 8
            ordered = [b for i in range(0, len(data), size)
                       for b in (list(reversed(data[i:i + size])) if little else data[i:i + size])]
            source = ('(map char->integer (string->list (utf' + str(width) + '->string #vu8('
                      + ' '.join(map(str, ordered)) + ') (endianness '
                      + ('little' if little else 'big') + ') #t)))')
            result.append(('utf' + str(width) + '/' + str(data) + '/' + str(little), source,
                           '(' + ' '.join(map(str, expected)) + ')'))
    return result


if __name__ == '__main__':
    raise SystemExit(run_review(
        cases(),
        '标准UTF8/16/32字节向量解码的明确预期与双VM结果；UTF8非法surrogate按冻结JDK消费规则合并为单个替换，不混同R6RS端口转码器的独立错误处理规则。',
        'encoding-boundary-review'))
