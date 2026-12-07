"""SDK 压力事件合同，源自历史 run_language_soak.py（SHA-256 0f0603c2c81f55631f9f23e03efa3e94bc7416ebef792b2c50348e3d2b7a76c8）。"""


def check_events(events, seconds, minimum_cycles):
    completed = [row for row in events if row.get('event') == 'complete']
    samples = [row for row in events if row.get('event') == 'sample']
    if len(completed) != 1 or not samples or len(completed) + len(samples) != len(events) or events[-1] != completed[0]:
        raise ValueError('缺少完整、唯一的终态与持续样本')
    final = completed[0]
    cycles, warmup = final['cycles'], final['warmup_cycles']
    if (final['passed'] is not True or final['elapsed_ns'] < seconds * 1_000_000_000
            or cycles < minimum_cycles or warmup != 100
            or cycles * 1_000_000_000 / final['elapsed_ns'] < 5):
        raise ValueError('实际运行时长、轮次或吞吐量未达到预设要求')
    total_cycles = cycles + warmup
    if any(final[key] != total_cycles for key in ('cancellations', 'resource_failures', 'async_retired')):
        raise ValueError('取消、预算失败或异步退休未覆盖每轮')
    expected_jobs = (4 + (cycles + 24) // 25) * 5
    if final['executor_jobs'] != expected_jobs or final['evaluations'] != total_cycles * 18 + expected_jobs:
        raise ValueError('实际结果核对或执行器任务数量不同')
    if (final['max_sampled_live_heap_bytes'] > 48 * 1024 * 1024
            or final['tail_median_live_heap_bytes'] > final['baseline_live_heap_bytes'] + 8 * 1024 * 1024
            or final['latency_max_ns'] > 5_000_000_000):
        raise ValueError('存活内存或操作延迟超过预设上限')
    for index, row in enumerate(samples):
        if row['cycles'] > cycles or row['elapsed_ns'] > final['elapsed_ns'] or row['live_heap_bytes'] > 48 * 1024 * 1024:
            raise ValueError('持续采样不属于本次运行')
        if index and (row['cycles'] <= samples[index - 1]['cycles'] or row['elapsed_ns'] <= samples[index - 1]['elapsed_ns']):
            raise ValueError('采样不递增')
    if seconds >= 30 and len(samples) < seconds // 15:
        raise ValueError('持续采样过少')
    return final
