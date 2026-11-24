#!/usr/bin/env python3
"""Regressions for private producer modules and root owner reexports."""
import importlib.util
from pathlib import Path
import sys
import unittest
import os
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))
spec = importlib.util.spec_from_file_location('date_packaging_items', ROOT / 'merge-shared-support-facades.py')
items = importlib.util.module_from_spec(spec)
spec.loader.exec_module(items)


class NativeDatePackagingTests(unittest.TestCase):
    def test_nested_public_items_do_not_become_barrel_exports(self):
        text = '''mod core {
//! Runtime details.
pub struct Internal;
pub trait Protocol {}
mod nested {
pub enum Hidden { Value }
}
}
pub struct Owner;
pub type Alias = Owner;
pub(crate) struct Private;
'''
        self.assertEqual(items.exported_type_names_from_text(text), {'Owner', 'Alias'})
        self.assertEqual(items.top_level_module_names_from_text(text), {'core'})

    def test_reexport_is_actual_owner_binding_not_missing_opaque_facade(self):
        text = '''mod core {
pub struct Owner { pub state: i64 }
}
pub use core::Owner;
pub use missing::Unavailable;
pub use core::Owner as Alias;
'''
        self.assertEqual(items.declared_type_names_from_text(text), {'Owner', 'Alias'})
        self.assertEqual(items.local_reexported_type_names_from_text(text), {'Owner', 'Alias'})

    def test_raw_literals_and_comments_cannot_change_module_depth(self):
        text = '''mod core {
pub struct Internal;
fn text() { let text = r##"
} {{{
"##; }
/* } */
}
pub struct Outside;
'''
        self.assertEqual(items.exported_type_names_from_text(text), {'Outside'})
        self.assertEqual(items.top_level_module_names_from_text(text), {'core'})

    def test_reexported_owner_keeps_root_provider_impls_without_an_opaque_stub(self):
        repo = ROOT.parent
        script = (ROOT / 'translate-focused-package.sh').read_text()
        begin = script.index('strip_shared_support_items() {')
        end = script.index('\nstrip_source_type_facade_stubs()', begin)
        seed = ('mod core {\npub struct Owner(i32);\n'
                'impl Owner {pub fn new(value:i32)->Self {Self(value)} pub fn value(&self)->i32 {self.0}}\n}\n'
                'pub use core::Owner;\npub trait Provider {fn get(&self)->i32;}\n')
        with tempfile.TemporaryDirectory(prefix='java2rust-date-package-') as temporary:
            work = Path(temporary); raw = work/'raw'; raw.mkdir(); generated = work/'generated'; generated.mkdir()
            source = (seed + 'impl Provider for Owner {fn get(&self)->i32 {self.value()}}\n'
                      'pub struct Probe;\nimpl Probe {pub fn run()->i32 {Provider::get(&Owner::new(7))}}\n')
            (raw/'00001_Probe.rs').write_text(source); module = generated/'00001_Probe.rs'; module.write_text(source)
            shared=work/'shared.rs';shared.write_text(seed);names=work/'shared.tsv';names.write_text('core\nOwner\nProvider\n')
            harness=work/'strip.sh';harness.write_text('set -eu\n'+script[begin:end]+'\nstrip_shared_support_items "$1" "$2" "$3"\n')
            env=dict(os.environ,RUST_MIN_STACK='8388608')
            for command in [
                ['bash',str(harness),str(module),str(names),str(ROOT)],
                [sys.executable,str(ROOT/'merge-shared-support-facades.py'),'--generated-dir',str(generated),
                 '--merge-input-dir',str(raw),'--shared-support',str(shared),'--shared-types',str(names),'--conflicts',str(work/'conflicts.tsv')],
            ]:
                result=subprocess.run(command,capture_output=True,text=True,env=env)
                self.assertEqual(result.returncode,0,result.stderr)
            merged=shared.read_text()
            self.assertEqual(merged.count('pub use core::Owner;'),1)
            self.assertIn('impl Provider for Owner',merged)
            self.assertNotIn('pub struct Owner;',merged)
            host=work/'host.rs';host.write_text(merged+'\nmod translated {use crate::{Owner,Provider};\n'+module.read_text()+'\n}\nfn main(){assert_eq!(translated::Probe::run(),7); }\n')
            for command in [['rustc','--edition=2024',str(host),'-o',str(work/'host')],[str(work/'host')]]:
                result=subprocess.run(command,capture_output=True,text=True,env=env)
                self.assertEqual(result.returncode,0,result.stderr)


if __name__ == '__main__':
    unittest.main()
