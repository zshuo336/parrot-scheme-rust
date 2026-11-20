"""记录执行位置，不读取认证信息或整个进程环境。"""
import datetime
import os
from pathlib import Path
import platform
import subprocess


def context():
    versions = {}
    for name, argv in [('rustc', ['rustc', '--version']), ('cargo', ['cargo', '--version']),
                       ('java', ['java', '-version']), ('python', ['python3', '--version'])]:
        try:
            run = subprocess.run(argv, capture_output=True, text=True, timeout=10)
            versions[name] = (run.stdout + run.stderr).strip()
        except (OSError, subprocess.TimeoutExpired) as error:
            versions[name] = str(error)
    return {'timestamp': datetime.datetime.now(datetime.timezone.utc).isoformat(),
            'hostname': platform.node(), 'system': platform.system(), 'machine': platform.machine(),
            'project_root': str(Path(__file__).resolve().parents[1]),
            'isolated_paths': {key: os.environ.get(key) for key in
                               ['RUSTUP_HOME', 'CARGO_HOME', 'CARGO_TARGET_DIR', 'JAVA_HOME', 'TMPDIR']},
            'versions': versions}
