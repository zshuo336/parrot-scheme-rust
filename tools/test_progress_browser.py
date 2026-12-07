#!/usr/bin/env python3
"""仅在指定远端对真实进度页面做浏览器验收，不修改业务源码和任务状态。"""
import argparse
import hashlib
import json
from pathlib import Path
import threading
import traceback

from playwright.sync_api import sync_playwright
from evidence_context import context
from progress_tracker import make_server, load_state

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('浏览器测试只允许在指定远端执行')
    parser = argparse.ArgumentParser()
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--offline', required=True, type=Path)
    parser.add_argument('--visuals', required=True, type=Path)
    args = parser.parse_args()
    checks, errors = [], []
    state = load_state(ROOT)
    sources = {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
               for p in [ROOT / 'docs/TASKS.md', ROOT / 'docs/EXECUTION-PLAN.md',
                         ROOT / 'docs/progress/current.json', ROOT / 'docs/progress/config.json',
                         ROOT / 'docs/progress/scope.json', ROOT / 'docs/progress/PROJECT_TODO.html',
                         Path(__file__)]}
    visuals = ROOT / args.visuals
    visuals.mkdir(parents=True, exist_ok=False)

    def check(name, success):
        checks.append({'name': name, 'passed': bool(success)})
        if not success:
            raise AssertionError(name)

    server = make_server(ROOT, port=0)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    url = f'http://127.0.0.1:{server.server_port}/PROJECT_TODO.html'
    try:
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch()
            page = browser.new_page(viewport={'width': 1440, 'height': 1000})
            console_errors = []
            page.on('pageerror', lambda error: console_errors.append(str(error)))
            page.clock.install()
            page.goto(url)
            page.wait_for_function("() => document.getElementById('total').textContent === '42'")
            check('真实项目名及42项任务', page.locator('#project-name').inner_text().startswith('parrot-scheme-rust')
                  and page.locator('#task-rows tr').count() == state['total'])
            for width, height, theme in [(1440, 1000, 'light'), (390, 844, 'light'), (320, 740, 'light'), (390, 844, 'dark')]:
                page.set_viewport_size({'width': width, 'height': height})
                page.emulate_media(color_scheme=theme)
                page.wait_for_timeout(100)
                check(f'{width}px-{theme}无页面水平溢出', page.evaluate('document.documentElement.scrollWidth <= innerWidth'))
                check(f'{width}px-{theme}图表非空', page.evaluate("""() => {
                    const canvas = document.querySelector('canvas');
                    const data = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
                    let pixels = 0; for(let i = 3; i < data.length; i += 4) if(data[i]) pixels++;
                    return pixels > 1000;
                }"""))
                page.screenshot(path=str(visuals / f'progress-{width}-{theme}.png'), full_page=True)
            page.set_viewport_size({'width': 1440, 'height': 1000})
            for status in state['all_states']:
                page.locator(f'[data-filter="{status}"]').click()
                check('状态筛选-' + status, page.locator('#task-rows tr').count() == state['states'].get(status, 0))
            page.locator('[data-filter="all"]').click()
            page.locator('#phase').select_option('T01')
            check('阶段筛选', page.locator('#task-rows tr').count() == 10)
            page.locator('#search').fill('宏卫生')
            check('搜索与阶段交叉筛选', page.locator('#task-rows tr').count() == 1)
            page.locator('#task-rows .task-button').click()
            check('任务详情包含实际验收条件', '保留引用' in page.locator('#acceptance').inner_text())
            page.locator('.dependency').first.click()
            check('依赖跳转清除筛选并选择目标', page.locator('#search').input_value() == ''
                  and page.locator('#phase').input_value() == 'all'
                  and page.locator('#detail-id').inner_text().startswith('T01-02'))
            page.locator('#search').fill('not-a-real-task-xyz')
            check('空结果状态', page.locator('#empty').is_visible() and page.locator('#task-rows tr').count() == 0)
            page.locator('#search').fill('')
            batches = page.locator('.batch')
            check('失败批次保留且正确显示', batches.filter(has_text='未通过 · 保留失败').count() >= 3)
            check('参考JVM通过与Rust失败独立显示', batches.filter(has_text='JVM 原始 JUnit').filter(has_text='限定范围通过').count() == 1
                  and batches.filter(has_text='Rust 自动语言').filter(has_text='未通过').count() == 1)
            doc_url = page.locator('#documents a').first.get_attribute('href')
            response = page.request.get(url.split('/PROJECT_TODO.html')[0] + doc_url)
            check('允许文档真实打开', response.status == 200 and '总任务清单' in response.text())
            check('非白名单路径拒绝', page.request.get(url.split('/PROJECT_TODO.html')[0] + '/.env/downloads/pip.pyz').status == 404)
            calls = []
            page.on('request', lambda request: calls.append(request.url) if '/api/status' in request.url else None)
            with page.expect_response('**/api/status') as automatic:
                page.clock.fast_forward(31_000)
            page.wait_for_function("() => !document.getElementById('refresh').disabled")
            check('可见页30秒自动刷新', bool(calls) and automatic.value.status == 200)
            page.route('**/api/status', lambda route: route.fulfill(status=503, body='temporary unavailable'))
            page.locator('#refresh').click()
            page.wait_for_function("() => !document.getElementById('error').hidden")
            check('读取失败保留上次数据并告警', page.locator('#total').inner_text() == '42'
                  and '已保留上次内容' in page.locator('#error').inner_text())
            page.unroute('**/api/status')
            page.locator('#refresh').click()
            page.wait_for_function("() => document.getElementById('error').hidden")
            check('故障恢复刷新清除告警', page.locator('#task-rows tr').count() == 42)
            offline = browser.new_page(viewport={'width': 390, 'height': 844})
            requests = []
            offline.on('request', lambda request: requests.append(request.url))
            offline.goto((ROOT / args.offline).as_uri())
            offline.wait_for_function("() => document.getElementById('total').textContent === '42'")
            offline.locator('#search').fill('T02-02')
            # The full-text search also matches references in other task descriptions.
            matches = offline.locator('#task-rows tr').evaluate_all('(rows) => rows.map(row => row.dataset.id)')
            check('离线页搜索且无API请求', 'T02-02' in matches and 0 < len(matches) < state['total']
                  and not any('/api/status' in request for request in requests))
            check('离线文档Blob入口', offline.locator('#documents a').first.get_attribute('href').startswith('blob:'))
            check('无浏览器脚本错误', not console_errors)
            page.wait_for_load_state('networkidle')
            offline.wait_for_load_state('networkidle')
            browser.close()
    except Exception:
        errors.append(traceback.format_exc())
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)
    unchanged = all(hashlib.sha256((ROOT / path).read_bytes()).hexdigest() == digest for path, digest in sources.items())
    checks.append({'name': '测试期间追踪来源不变', 'passed': unchanged})
    result = {'schema_version': 1, 'passed': not errors and all(c['passed'] for c in checks),
              'tests': len(checks), 'checks': checks, 'errors': errors, 'execution': context(),
              'source_digests': sources, 'source_unchanged': unchanged,
              'visuals': {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in visuals.glob('*.png')}}
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT)
    with target.open('x') as stream:
        json.dump(result, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({k: result[k] for k in ['passed', 'tests', 'errors']}, ensure_ascii=False))
    return 0 if result['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
