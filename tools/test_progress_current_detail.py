"""核对任务最新进展在实时页面、离线页面以及搜索结果中一致。"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import threading

from playwright.sync_api import sync_playwright
from evidence_context import context
from progress_tracker import load_state, make_server, sections


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    if root != Path.cwd() or root != (Path.home() / 'parrot/lang/scheme'):
        parser.error("只允许在指定远端执行")
    args.report.resolve().relative_to(root/"docs/evidence")
    args.offline.resolve().relative_to(root/"docs/progress")
    if args.report.exists():
        parser.error("报告已经存在")
    state = load_state(root)
    expected = {}
    for identity, _, body in sections((root/"docs/TASKS.md").read_text()):
        match = re.search(r"^当前：([^\n]*)$", body, re.M)
        expected[identity] = match[1].strip() if match else ""
    assert expected == {t["id"]: t["current_detail"] for t in state["tasks"]}
    server = make_server(root, port=0)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    checks = []
    try:
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch()
            for mode, url in [("在线", f"http://127.0.0.1:{server.server_port}/PROJECT_TODO.html"),
                              ("离线", args.offline.resolve().as_uri())]:
                page = browser.new_page()
                page.goto(url)
                page.wait_for_function("n => Number(document.querySelector('#total').textContent) === n", arg=len(expected))
                for identity, detail in expected.items():
                    page.locator(f'tr[data-id="{identity}"] button').click()
                    slot = page.locator("#task-current")
                    assert slot.is_visible() == bool(detail) and slot.text_content() == detail, (mode, identity)
                search = page.locator("#search")
                # Exercise a phrase from the latest record, including tasks whose other fields differ.
                target = next(t for t in state["tasks"] if t["current_detail"] and
                              all(t["current_detail"] not in t[k] for k in ("title","implemented","remaining","acceptance","evidence")))
                search.fill(target["current_detail"])
                assert page.locator(f'tr[data-id="{target["id"]}"]').is_visible()
                checks.append(dict(mode=mode, tasks=len(expected), search_task=target["id"]))
                page.close()
            browser.close()
    finally:
        server.shutdown()
        server.server_close()
        thread.join()
    files = ["tools/progress_tracker.py", "docs/progress/PROJECT_TODO.html",
             "tools/test_progress_current_detail.py", str(args.offline)]
    result = dict(success=True, tests=sum(row["tasks"]+1 for row in checks), checks=checks,
                  tasks_with_detail=sum(bool(v) for v in expected.values()), execution=context(),
                  files={name:hashlib.sha256((root/name).read_bytes()).hexdigest() for name in files})
    with args.report.open("x") as stream:
        json.dump(result, stream, indent=2, ensure_ascii=False)
    print(result["checks"])


if __name__ == "__main__":
    main()
