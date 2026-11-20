"""人工迁移清单的统一读取与审计；未知、重复或与自动用例冲突的编号立即失败。"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def cases(catalog):
    known = {a['id'] for method in catalog['methods'] for a in method['assertions']}
    generated = {case['id'] for case in catalog['cases']}
    result, seen, errors = [], set(), []
    for path in sorted((ROOT / 'compat').glob('manual*tests.json')):
        manifest = json.loads(path.read_text())
        entries = list(manifest.get('cases', []))
        for group in manifest.get('groups', []):
            entries.extend({'id': f"{group['method']}/{index}", 'rust_test': group['rust_test'],
                            **({'rust_tests': group['rust_tests']} if 'rust_tests' in group else {})}
                           for index in group['assertions'])
        for entry in entries:
            if 'rust_tests' in entry and (not entry['rust_tests'] or entry['rust_test'] not in entry['rust_tests']):
                raise ValueError('Invalid aggregate migration: ' + entry['id'])
            identity = entry['id']
            if identity not in known or identity in generated or identity in seen:
                errors.append(identity)
                continue
            seen.add(identity)
            result.append(entry)
    if errors:
        raise ValueError('Invalid or duplicate manual migration:\n' + '\n'.join(errors))
    return result


if __name__ == '__main__':
    catalog = json.loads((ROOT / 'compat/java-tests.json').read_text())
    manual = cases(catalog)
    print('人工映射:', len(manual), '；自动:', len(catalog['cases']), '；未迁移:',
          sum(len(method['assertions']) for method in catalog['methods']) - len(manual) - len(catalog['cases']))
