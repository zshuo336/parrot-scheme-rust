"""在远端记录项目专用工具链版本和安装归档的内容哈希。"""
import hashlib
import json
from pathlib import Path
import subprocess
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]
report = context()
report['installation_policy'] = {
    'root': str(ROOT / '.env'), 'rustup_no_modify_path': True,
    'system_package_installation': False, 'shell_startup_changes': False,
    'rust_channel': '1.93.0',
}
report['active_toolchain'] = subprocess.check_output(['rustup', 'show', 'active-toolchain'], text=True).strip()
report['installed_targets'] = subprocess.check_output(['rustup', 'target', 'list', '--installed'], text=True).splitlines()
report['downloads'] = {p.name: {'bytes': p.stat().st_size, 'sha256': hashlib.sha256(p.read_bytes()).hexdigest()}
                       for p in sorted((ROOT / '.env/downloads').iterdir()) if p.is_file()}
destination = ROOT / 'docs/evidence/remote-environment.json'
destination.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
print(json.dumps(report, ensure_ascii=False, indent=2))
