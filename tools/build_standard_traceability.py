#!/usr/bin/env python3
"""连接冻结R6RS义务、原断言及Rust执行证据，生成双向追踪；不自动裁定标准符合性。"""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re

from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]
SNAPSHOT = ROOT / '.runtime/upstream-jvm/2026-11-20'
REFERENCE = SNAPSHOT / 'docs/reference'
IMPLEMENTATIONS = {
    'AsyncStreamPorts': ['async_io.rs', 'host_io.rs', 'ports.rs'],
    'BytevectorLibrary': ['bytevectors.rs'],
    'CallbackDatumReader': ['reader.rs', 'port_token.rs', 'port_reader.ss'],
    'CallbackTranscoded': ['codecs.rs', 'custom_ports.rs'],
    'CompilationInspector': ['compilation_inspector.rs'],
    'Compiler': ['compiler.rs', 'compiler/expansion.rs', 'compiler/user_libraries.rs'],
    'ComplexNumbers': ['complex.rs'], 'Conditions': ['conditions.rs'],
    'CustomPorts': ['custom_ports.rs'], 'Datum': ['reader.rs', 'number.rs'],
    'DynamicEval': ['evaluation.rs', 'export_datum.rs'], 'Engine': ['vm.rs', 'export_datum.rs', 'engine.rs', 'native_work.rs'],
    'Enumerations': ['enumerations.rs'], 'FilePorts': ['files.rs'],
    'Fixnums': ['integers.rs'], 'Flonums': ['flonums.rs'],
    'Hashtables': ['hashtables.rs'], 'HostCallContext': ['native.rs'],
    'HostIO': ['host_io.rs', 'async_io.rs'],
    'IdentifierSyntax': ['compiler.rs', 'compiler/syntax_rules.rs'],
    'ImportScope': ['libraries.rs', 'compiler/user_libraries.rs'],
    'InstructionSet': ['instruction_set.rs'], 'LazyPromises': ['promises.rs', 'stdlib.ss'],
    'Libraries': ['libraries.rs', 'compiler/user_libraries.rs'],
    'NativeLibrary': ['native.rs'], 'NativeSteps': ['primitives.rs', 'vm.rs', 'power_work.rs', 'native_work.rs'],
    'NumberSyntax': ['number.rs', 'decimal.rs'],
    'NumericLibrary': ['numeric.rs', 'complex.rs', 'number.rs', 'power_work.rs', 'native_work.rs'],
    'PendingToken': ['pending.rs'], 'PortOperations': ['ports.rs', 'custom_ports.rs'],
    'Ports': ['ports.rs'], 'Primitives': ['primitives.rs', 'stdlib.ss'],
    'Printer': ['vm.rs', 'reader.rs'], 'ProceduralTransformer': ['compiler/expansion.rs'],
    'Reader': ['reader.rs'], 'RecordSyntax': ['compiler.rs'], 'Records': ['records.rs'],
    'ResourceBudget': ['resources.rs'], 'ResourceLimits': ['resources.rs', 'vm.rs', 'native_work.rs'],
    'RuntimeChecks': ['cancellation.rs', 'vm.rs', 'native_work.rs'], 'RuntimeCosts': ['runtime_costs.rs'],
    'SchemeExecutor': ['executor.rs'], 'Source': ['source.rs'],
    'StandardLibraries': ['standard_libraries.rs', 'libraries.rs'],
    'StreamPorts': ['host_io.rs', 'ports.rs'], 'SyntaxObjects': ['syntax.rs'],
    'SyntaxPattern': ['syntax/matching.rs', 'compiler/syntax_case.rs'],
    'SyntaxRules': ['compiler/syntax_rules.rs'], 'SyntaxTemplate': ['syntax/matching.rs'],
    'TextCodecs': ['codecs.rs', 'bytevectors.rs'], 'Transformer': ['compiler/expansion.rs'],
    'UnicodeLibrary': ['unicode.rs'], 'Value': ['heap.rs', 'values.rs', 'number.rs'],
    'Verifier': ['compiler/verifier.rs'], 'bootstrap': ['stdlib.ss'],
}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def executed_extra_tests(migration):
    tests = set()
    for stage, prefix in [('manual', ''), ('unit', 'unit::'), ('cli', 'cli::')]:
        if migration.get(stage + '_exit_code') != 0:
            continue
        tests.update(prefix + name for name in re.findall(
            r'^test (\S+) \.\.\. ok$', migration.get(stage + '_stdout', ''), re.MULTILINE))
    return tests


def validate_declaration_review(entry, declaration, passed_tests, source_digests):
    errors = []
    identity = entry.get('id', '<missing>')
    if entry.get('signature') != declaration['signature']:
        errors.append(identity + ':声明签名与冻结规范不一致')
    if len(entry.get('assessment', '')) < 80:
        errors.append(identity + ':声明缺少逐项语义说明')
    for polarity in ['positive_tests', 'negative_tests']:
        tests = entry.get(polarity, [])
        if not isinstance(tests, list) or not tests or any(test not in passed_tests for test in tests):
            errors.append(identity + ':声明正反例未在固定迁移报告通过:' + polarity)
    sources = entry.get('rust_sources', [])
    if not isinstance(sources, list) or not sources:
        errors.append(identity + ':声明缺少实现来源')
    digests = {}
    for name in sources:
        source = ROOT / 'crates/scheme/src' / name
        try:
            source.resolve().relative_to(ROOT / 'crates/scheme/src')
        except ValueError:
            errors.append(identity + ':声明实现路径越界:' + name)
            continue
        if not source.is_file():
            errors.append(identity + ':声明实现不存在:' + name)
            continue
        digest = sha(source)
        if source_digests.get(str(source.relative_to(ROOT))) != digest:
            errors.append(identity + ':声明实现不属于当前迁移候选:' + name)
        digests[name] = digest
    return dict(entry, source_digests=digests), errors


def validate_findings(findings, obligations, declarations, source_digests):
    result, errors, seen = [], [], set()

    def evidence(identity):
        if not isinstance(identity, str) or not identity or identity in {'.', '..'} or Path(identity).name != identity:
            raise ValueError('非法证据批次名')
        directory = ROOT / 'docs/progress/evidence' / identity
        report = json.loads((directory / 'report.json').read_text())
        raw_path = (directory / report['raw_report']).resolve()
        raw_path.relative_to(directory.resolve())
        if sha(raw_path) != report['source_sha256']:
            raise ValueError('缺陷证据原件摘要不符')
        return report, json.loads(raw_path.read_text()), sha(directory / 'report.json')

    for entry in findings:
        identity = entry.get('id', '<missing>')
        try:
            if identity in seen or len(entry.get('assessment', '')) < 80:
                raise ValueError('缺陷重复或缺少说明')
            seen.add(identity)
            if (entry.get('bundle'), entry.get('obligation')) not in obligations:
                raise ValueError('缺陷义务不存在')
            if not entry.get('declaration_ids') or any(d not in declarations for d in entry['declaration_ids']):
                raise ValueError('缺陷声明不存在')
            failed, _, failed_sha = evidence(entry['evidence'])
            if failed.get('passed') is not False:
                raise ValueError('复现批次必须是真实失败')
            record = dict(entry, evidence_sha256=failed_sha)
            if entry.get('resolution_evidence'):
                fixed, raw, fixed_sha = evidence(entry['resolution_evidence'])
                if (fixed.get('passed') is not True or raw.get('success') is not True
                        or raw.get('source_unchanged') is not True):
                    raise ValueError('修复批次未成功或候选有变')
                if not entry.get('rust_sources'):
                    raise ValueError('缺少修复实现来源')
                for name in entry['rust_sources']:
                    source = ROOT / 'crates/scheme/src' / name
                    source.resolve().relative_to(ROOT / 'crates/scheme/src')
                    relative = str(source.relative_to(ROOT))
                    expected = source_digests.get(relative)
                    if not expected or sha(source) != expected or raw.get('source_digests', {}).get(relative) != expected:
                        raise ValueError('修复证据与当前实现候选不符')
                record.update(status='已修复并专项复验', resolution_evidence_sha256=fixed_sha)
            else:
                record['status'] = '待修复或复验'
            result.append(record)
        except (KeyError, ValueError, OSError) as error:
            errors.append(identity + ':' + str(error))
    return result, errors


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端生成和验证追踪资料')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--migration', type=Path, required=True)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--historical-reference', action='store_true', help='复现 11 月冻结清单的逐项复审')
    args = parser.parse_args()
    report_path = (ROOT / args.report).resolve()
    report_path.relative_to(ROOT / 'docs/evidence')
    if report_path.exists():
        raise SystemExit('报告已存在，复验请使用新批次')
    migration_path = (ROOT / args.migration).resolve()
    migration_path.relative_to(ROOT / 'docs/progress/evidence')
    if not args.historical_reference:
        from current_standard_trace import build
        return build(ROOT, migration_path, report_path)
    migration = json.loads(migration_path.read_text())
    if not (migration['all_java_assertions_passed'] and migration['execution_complete']
            and migration['source_unchanged']):
        raise SystemExit('必须使用完整、通过、源码不变的固定迁移报告')
    inventory = json.loads((ROOT / 'docs/evidence/jvm-update-inventory.json').read_text())
    review_path = ROOT / 'compat/r6rs-semantic-reviews.json'
    review_manifest = json.loads(review_path.read_text())
    if review_manifest['baseline_revision'] != inventory['revision']:
        raise SystemExit('语义复审清单与冻结修订不一致')
    reviews = {}
    for entry in review_manifest['reviews']:
        key = (entry['bundle'], entry['id'])
        if key in reviews or len(entry['assessment']) < 80 or not entry['rust_tests'] or not entry['rust_sources']:
            raise SystemExit('复审条目重复或缺少逐项依据: ' + str(key))
        reviews[key] = entry
    inputs = {}
    def frozen(path):
        relative = str(path.relative_to(SNAPSHOT))
        digest = sha(path)
        if inventory['files'].get(relative) != digest:
            raise ValueError('冻结来源摘要不符或未纳入冻结: ' + relative)
        inputs[relative] = digest
        return json.loads(path.read_text())
    trace = frozen(REFERENCE / 'r6rs-traceability.json')
    catalog_path = ROOT / 'compat/java-tests.json'
    if migration['catalog_sha256'] != sha(catalog_path):
        raise SystemExit('原断言目录与执行证据不对应')
    catalog = json.loads(catalog_path.read_text())
    methods = {method['id']: method for method in catalog['methods']}
    cases = {case['id']: case for case in migration['cases']}
    method_tests = {}
    for name, method in methods.items():
        method_tests[name] = sorted({cases[a['id']]['rust_test'] for a in method['assertions']
                                     if a['id'] in cases and cases[a['id']]['status'] == '通过'})
    passed_tests = {test for tests in method_tests.values() for test in tests}
    # 完整迁移还实际执行新增运行时回归，不要求伪造一个原JUnit登记点才能引用它。
    passed_tests.update(executed_extra_tests(migration))
    declarations = {entry['id']: dict(entry, rust_links=[], semantic_review='待Rust逐条语义复审')
                    for entry in trace['declarations']}
    declaration_reviews = {}
    for entry in review_manifest.get('declaration_reviews', []):
        if entry['id'] in declaration_reviews or entry['id'] not in declarations:
            raise SystemExit('声明复审重复或不在冻结规范中:' + entry['id'])
        declaration_reviews[entry['id']] = entry
    obligations = []
    errors = []
    reverse_tests = defaultdict(set)
    reverse_files = defaultdict(set)
    bundle_count = 0
    for path in sorted(REFERENCE.glob('r6rs-*-obligations.json')):
        bundle_count += 1
        bundle = frozen(path)
        if bundle['traceability_sha256'] != inputs['docs/reference/r6rs-traceability.json']:
            errors.append(str(path.name) + ':规范索引版本不符')
        rust_implementations = set()
        for location in bundle.get('implementations', {}).values():
            key = Path(location['path']).stem
            mapped = IMPLEMENTATIONS.get(key, [])
            if not mapped:
                errors.append(path.name + ':无实现对应:' + key)
            for name in mapped:
                source = 'crates/scheme/src/' + name
                if not (ROOT / source).is_file():
                    errors.append('Rust实现不存在:' + source)
                rust_implementations.add(source)
        resolved = {}
        for key, test in bundle.get('tests', {}).items():
            method = test['class'].rsplit('.', 1)[-1] + '#' + test['method']
            if method not in methods:
                errors.append(path.name + ':原方法缺失:' + method)
            rust = method_tests.get(method, [])
            if not rust:
                errors.append(path.name + ':方法没有通过的Rust断言:' + method)
            resolved[key] = {'java_method': method, 'rust_tests': rust,
                             'assertion_ids': [a['id'] for a in methods.get(method, {}).get('assertions', [])]}
        def links(keys):
            result = []
            for key in keys:
                if key not in resolved:
                    errors.append(path.name + ':测试键缺失:' + key)
                else:
                    result.append(resolved[key])
            return result
        for entry in bundle.get('declarations', []):
            if entry['id'] not in declarations:
                errors.append(path.name + ':声明缺失:' + entry['id'])
                continue
            link = {'source_bundle': path.name,
                    'positive': links(entry.get('positive', [])),
                    'negative': links(entry.get('negative', [])),
                    'rust_implementations': sorted(rust_implementations),
                    'review': '继承JVM映射；已核对测试真实执行，逐项语义判断见独立review_record'}
            declarations[entry['id']]['rust_links'].append(link)
            for test in link['positive'] + link['negative']:
                for rust in test['rust_tests']:
                    reverse_tests[rust].add(entry['id'])
            for source in rust_implementations:
                reverse_files[source].add(entry['id'])
        for entry in bundle.get('obligations', []):
            review = reviews.pop((path.name, entry['id']), None)
            if review:
                for test in review['rust_tests']:
                    if test not in passed_tests:
                        errors.append(entry['id'] + ':复审测试未在固定迁移报告通过:' + test)
                review = dict(review, source_digests={}, evidence_digests={})
                for name in review['rust_sources']:
                    source = ROOT / 'crates/scheme/src' / name
                    source.resolve().relative_to(ROOT / 'crates/scheme/src')
                    digest = sha(source)
                    if migration['source_digests'].get(str(source.relative_to(ROOT))) != digest:
                        errors.append(entry['id'] + ':复审源码不属于当前迁移候选:' + name)
                    review['source_digests'][name] = digest
                for batch in review['evidence']:
                    if not batch or Path(batch).name != batch:
                        raise ValueError('非法证据批次名')
                    evidence = ROOT / 'docs/progress/evidence' / batch / 'report.json'
                    fixed = json.loads(evidence.read_text())
                    raw = evidence.parent / fixed['raw_report']
                    if sha(raw) != fixed['source_sha256']:
                        errors.append(entry['id'] + ':补充证据摘要不符:' + batch)
                    review['evidence_digests'][batch] = sha(evidence)
            obligations.append({'source_bundle': path.name, 'upstream': entry,
                                'rust_tests': links(entry.get('tests', [])),
                                'rust_implementations': sorted(rust_implementations),
                                'semantic_review': '已逐项复审，限记录范围' if review else '待Rust逐条语义复审',
                                'review_record': review})
    if reviews:
        errors.extend('复审义务未在冻结来源找到:' + str(key) for key in reviews)
    reviewed_declarations = 0
    for identity, entry in declaration_reviews.items():
        declaration = declarations[identity]
        review, failures = validate_declaration_review(
            entry, declaration, passed_tests, migration['source_digests'])
        errors.extend(failures)
        declaration['review_record'] = review
        if failures:
            declaration['semantic_review'] = '复审校验失败'
            continue
        reviewed_declarations += 1
        declaration['semantic_review'] = '已逐项复审，限记录范围'
        for test in review['positive_tests'] + review['negative_tests']:
            reverse_tests[test].add(identity)
        for name in review['rust_sources']:
            reverse_files['crates/scheme/src/' + name].add(identity)
    reviewed = sum(entry['review_record'] is not None for entry in obligations)
    findings, finding_errors = validate_findings(
        review_manifest.get('findings', []),
        {(entry['source_bundle'], entry['upstream']['id']) for entry in obligations},
        declarations, migration['source_digests'])
    errors.extend(finding_errors)
    output = {'schema_version': 1, 'standard': 'R6RS', 'complete_conformance': False,
              'note': '关联数量只表示可追踪；不表示已完成逐条规范语义复审或标准符合性证明。',
              'baseline_revision': inventory['revision'], 'frozen_inputs': inputs,
              'migration_report': str(migration_path.relative_to(ROOT)),
              'semantic_reviews_sha256': sha(review_path),
              'migration_sha256': sha(migration_path), 'pages': trace['pages'],
              'sections': trace['sections'], 'declarations': list(declarations.values()),
              'obligations': obligations,
              'findings': findings,
              'by_rust_test': {k: sorted(v) for k, v in sorted(reverse_tests.items())},
              'by_rust_implementation': {k: sorted(v) for k, v in sorted(reverse_files.items())}}
    destination = ROOT / 'docs/reference'
    destination.mkdir(parents=True, exist_ok=True)
    generated = destination / 'r6rs-rust-traceability.json'
    generated.write_text(json.dumps(output, ensure_ascii=False, indent=2) + '\n')
    lines = ['# R6RS 声明与 Rust 测试双向索引', '',
             '本文件在指定远端由冻结规范资料生成。关联测试已在固定迁移报告执行，',
             '但继承的 JVM 映射仍需逐条语义复审，不能由索引数量推导实现完成率。', '',
             f'参考提交：`{inventory["revision"]}`。固定迁移报告：`{migration_path.relative_to(ROOT)}`。', '',
             '完整实现、正反例方法、Rust测试名称和反向索引见同目录JSON。', '']
    lines.extend([f'{len(obligations)}项义务中的逐项复审记录：{reviewed}/{len(obligations)}；其余仍待复审。',
                  f'声明逐项复审记录：{reviewed_declarations}/{len(declarations)}；有限条目通过不裁定完整标准符合性。', '', '## 已发现缺陷', ''])
    for entry in findings:
        lines.extend(['### ' + entry['id'], '', entry['status'] + '。' + entry['assessment'], '',
                      '复现批次：`' + entry['evidence'] + '`；修复批次：`' + entry.get('resolution_evidence', '无') + '`。', ''])
    lines.extend(['## 义务复审记录', ''])
    for entry in obligations:
        review = entry['review_record']
        if review:
            lines.extend(['### ' + entry['upstream']['id'], '', review['assessment'], '',
                          '关联Rust测试：' + '、'.join('`' + name + '`' for name in review['rust_tests']) + '。', ''])
    for page in trace['pages']:
        entries = [entry for entry in declarations.values() if entry['page'] == page['url']]
        if not entries:
            continue
        lines.extend(['## ' + page['file'], '', '[规范原文](' + page['url'] + ')', ''])
        for entry in entries:
            positive = sum(len(link['positive']) for link in entry['rust_links'])
            negative = sum(len(link['negative']) for link in entry['rust_links'])
            lines.append(f'- `{entry["signature"]}`：正例方法关联{positive}，反例方法关联{negative}；{entry["semantic_review"]}。ID：`{entry["id"]}`。')
            if entry.get('review_record'):
                lines.extend(['', entry['review_record']['assessment'], ''])
        lines.append('')
    (destination / 'R6RS-RUST-TRACEABILITY.md').write_text('\n'.join(lines) + '\n')
    report = {'schema_version': 1, 'success': not errors, 'tests': bundle_count,
              'errors': errors, 'pages': len(trace['pages']), 'sections': len(trace['sections']),
              'declarations': len(declarations), 'obligations': len(obligations),
              'linked_declarations': sum(bool(entry['rust_links']) for entry in declarations.values()),
              'reviewed_obligations': reviewed, 'unreviewed_obligations': len(obligations) - reviewed,
              'semantic_reviews_sha256': sha(review_path),
              'reviewed_declarations': reviewed_declarations,
              'unreviewed_declarations': len(declarations) - reviewed_declarations,
              'findings': len(findings),
              'open_findings': sum(entry['status'] != '已修复并专项复验' for entry in findings),
              'rust_tests': len(reverse_tests), 'generated_sha256': sha(generated),
              'migration_sha256': sha(migration_path), 'execution': context(),
              'scope': ('冻结规范资料至原测试、Rust已通过断言和实现模块的双向追踪结构；'
                        f'已登记并核验{reviewed}/{len(obligations)}项义务、'
                        f'{reviewed_declarations}/{len(declarations)}条声明的独立语义复审记录；'
                        '不裁定所有输入行为等价或R6RS完整符合性。')}
    with report_path.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps(report, ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
