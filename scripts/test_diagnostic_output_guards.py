"""Diagnostic artifacts must fail before resume validation or output mutation."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).with_name('translate-focused-package.sh').resolve()


class DiagnosticOutputGuardTests(unittest.TestCase):
    def test_raw_diagnostic_marker_rejects_resume_without_completed_cargo_artifacts(self):
        for location in ('root', 'generated'):
            with self.subTest(location=location), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                primary = root / 'input'
                primary.mkdir()
                (primary / 'A.java').write_text('class A {}')
                out = root / 'out'
                generated = out / 'generated-crate/src/generated'
                generated.mkdir(parents=True)
                marker_dir = out if location == 'root' else generated
                # Deliberately no successful Cargo/status evidence. Any marker,
                # even malformed, forbids promoting these artifacts to delivery.
                (marker_dir / 'diagnostic-output-selection.json').write_text('invalid marker')
                (generated / 'unselected.rs').write_text('// must not be removed')
                before = {str(p.relative_to(out)): p.read_bytes()
                          for p in out.rglob('*') if p.is_file()}
                env = dict(os.environ, NEW_JAVA2RUST_BIN='/bin/false')
                observed = subprocess.run(
                    ['bash', str(SCRIPT), '--primary', str(primary), '--out', str(out),
                     '--resume-assembly', '--skip-resolver-bench', '--offline-cargo'],
                    env=env, capture_output=True, text=True, timeout=15)
                self.assertEqual(observed.returncode, 2, observed.stderr)
                self.assertIn('diagnostic_output_only\ttrue', observed.stdout)
                self.assertIn('cargo_check\tskipped-diagnostic-output', observed.stdout)
                self.assertIn('Diagnostic output cannot be assembled', observed.stderr)
                self.assertNotIn('requires completed translation artifacts', observed.stderr)
                self.assertEqual(before, {str(p.relative_to(out)): p.read_bytes()
                                          for p in out.rglob('*') if p.is_file()})


if __name__ == '__main__':
    unittest.main()
