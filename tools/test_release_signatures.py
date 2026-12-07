"""使用临时 Ed25519 密钥验证发布者、制品内容与实际安装路径。"""
import argparse
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import install_release as release


def package(path, body):
    files = {'bin/scheme': body}
    manifest = {'schema_version': 1, 'release_id': 'candidate', 'executable': 'bin/scheme',
                'files': {'bin/scheme': {'bytes': len(body), 'mode': 0o755,
                                        'sha256': hashlib.sha256(body).hexdigest()}}}
    files['manifest.json'] = json.dumps(manifest).encode()
    with tarfile.open(path, 'w:gz') as archive:
        for name, data in files.items():
            member = tarfile.TarInfo(name)
            member.size = len(data)
            archive.addfile(member, io.BytesIO(data))


class ReleaseSignatureTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.archive = self.root / 'kit.tar.gz'
        self.prefix = self.root / 'installation'
        self.key = self.root / 'publisher'
        self.allowed = self.root / 'allowed_signers'
        self.signature = self.root / 'kit.tar.gz.sig'
        subprocess.run(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-f', self.key], check=True)
        self.public = self.key.with_suffix('.pub').read_text()
        self.allowed.write_text(release.SIGNER + ' ' + self.public)
        package(self.archive, b'original')

    def sign(self, namespace=release.SIGNATURE_NAMESPACE):
        subprocess.run(['ssh-keygen','-q','-Y','sign','-f',self.key,'-n',namespace,self.archive],check=True)

    def cli(self, action, *extra, ok=True):
        cmd = [sys.executable, release.__file__, action, '--archive', self.archive, *extra]
        result = subprocess.run(cmd, capture_output=True, text=True)
        self.assertEqual(result.returncode == 0, ok, result.stderr)
        return result

    def signed_args(self):
        return ['--allowed-signers', self.allowed, '--signature', self.signature]

    def test_verify_and_install(self):
        self.sign()
        result = self.cli('verify', *self.signed_args())
        self.assertEqual(json.loads(result.stdout)['release_id'], 'candidate')
        self.cli('install', '--prefix', self.prefix, *self.signed_args())
        self.assertEqual((self.prefix/'versions/candidate/bin/scheme').read_bytes(), b'original')

    def test_wrong_key_or_identity_does_not_create_prefix(self):
        self.sign()
        other = self.root/'other'
        subprocess.run(['ssh-keygen','-q','-t','ed25519','-N','','-f',other],check=True)
        for entry in [release.SIGNER+' '+other.with_suffix('.pub').read_text(), 'untrusted '+self.public]:
            with self.subTest(entry=entry.split()[0]):
                self.allowed.write_text(entry)
                self.cli('install','--prefix',self.prefix,*self.signed_args(),ok=False)
                self.assertFalse(self.prefix.exists())

    def test_wrong_namespace_rejected(self):
        self.sign('unrelated-project')
        self.cli('verify', *self.signed_args(), ok=False)

    def test_modified_archive_and_broken_signature_rejected(self):
        self.sign()
        original = self.archive.read_bytes()
        package(self.archive, b'replacement')
        self.cli('verify', *self.signed_args(), ok=False)
        self.archive.write_bytes(original)
        self.signature.write_text('invalid')
        self.cli('verify', *self.signed_args(), ok=False)

    def test_one_sided_flags_fail_and_unsigned_legacy_works(self):
        self.sign()
        for args in [['--allowed-signers',self.allowed],['--signature',self.signature]]:
            self.cli('install','--prefix',self.prefix,*args,ok=False)
            self.assertFalse(self.prefix.exists())
        self.cli('verify')

    def test_verified_snapshot_is_the_installed_content(self):
        self.sign()
        run = subprocess.run
        def replace_after_verification(*args, **kwargs):
            result = run(*args, **kwargs)
            self.assertEqual(result.returncode, 0)
            package(self.archive, b'changed after check')
            return result
        with patch.object(release.subprocess, 'run', side_effect=replace_after_verification):
            release.install(self.prefix,self.archive,signature=self.signature,allowed_signers=self.allowed)
        self.assertEqual((self.prefix/'versions/candidate/bin/scheme').read_bytes(), b'original')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    options = parser.parse_args()
    stream = io.StringIO()
    results = unittest.TextTestRunner(stream=stream, verbosity=2).run(
        unittest.defaultTestLoader.loadTestsFromTestCase(ReleaseSignatureTests))
    report = {'success': results.wasSuccessful(), 'tests': results.testsRun, 'log': stream.getvalue(),
              'inputs': {Path(path).name: hashlib.sha256(Path(path).read_bytes()).hexdigest()
                         for path in (release.__file__, __file__)}}
    with options.report.open('x') as output:
        json.dump(report, output, indent=2, ensure_ascii=False)
    print(stream.getvalue())
    sys.exit(0 if results.wasSuccessful() else 1)
