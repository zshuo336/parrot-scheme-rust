"""用独立 CLI 逐个核对入门示例和综合程序的输出。"""
import os
from pathlib import Path
import subprocess
import tempfile

EXAMPLES = Path(__file__).resolve().parent
ROOT = EXAMPLES.parent
CLI = Path(os.environ.get("PARROT_SCHEME_CLI", ROOT / "target/release/parrot-scheme-rust")).resolve()


def check(name, cwd, arguments, expected):
    result = subprocess.run([str(CLI), *map(str, arguments)], cwd=cwd,
                            capture_output=True, encoding="utf-8", timeout=30)
    if result.returncode or result.stderr or result.stdout != expected + "\n":
        raise SystemExit(f"{name} 未通过\n{result.stdout}{result.stderr}")
    print(f"{name} 通过")


def main():
    check("尾调用求和", ROOT, [EXAMPLES / "tail-sum-display.ss"], "Hello World\n5000050000")
    for script, expected in (
        ("small/closure.ss", "(12 5 13)"),
        ("small/multiple-values.ss", "(3 9 6)"),
        ("small/hygienic-macro.ss", "(new original)"),
        ("medium/word-count.ss", '(("scheme" . 2) ("strasse" . 2) ("λ" . 1))'),
        ("medium/expression.ss", "(51 unbound)"),
        ("medium/identifier-syntax.ss", "(4 () (2 3) (7 8) (4 3 4))\n(15 . 5)"),
    ):
        check(script, ROOT, [EXAMPLES / script], expected)
    include = EXAMPLES / "medium/include"
    check("展开期读取定义", include, [include / "main.ss"], "50")
    phases = EXAMPLES / "large/library-phases"
    libraries = []
    for file in sorted(phases.rglob("*.sls")):
        libraries.extend(["--library", file])
    check("库导入与展开期宏", phases, [*libraries, phases / "main.ss"],
          "Boom! 108\nBoom! 24\n((2 4) (-2 -4) outer outer)")
    oscillator = EXAMPLES / "large/runge-kutta"
    check("四阶振荡器", oscillator,
          ["--library", oscillator / "runge-kutta.sls", oscillator / "main.ss"],
          "#(1 0)\n#(0.998950533570875 9.994835082916667E-6)\n"
          "#(0.9978022717932012 1.997868135089848E-5)\n"
          "#(0.9965554281807733 2.9950551909982803E-5)")
    ledger = EXAMPLES / "large/ledger"
    run = ["--library", ledger / "demo/entry.sls", "--library", ledger / "demo/ledger.sls", ledger / "main.ss"]
    summary = "((accepted 4) (balances ((cash 950) (reserve 50))) (rejected ((4 duplicate) (5 amount) (7 shape))))"
    check("账本显式文件", ROOT, [*run, ledger / "entries.dat"], summary)
    check("账本默认文件", ledger, run, summary)
    with tempfile.TemporaryDirectory() as directory:
        empty = Path(directory) / "empty.dat"
        empty.touch()
        check("空账本", directory, [*run, empty], "((accepted 0) (balances ()) (rejected ()))")


if __name__ == "__main__":
    main()
