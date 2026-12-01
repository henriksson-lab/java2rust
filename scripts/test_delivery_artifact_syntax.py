import copy
import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1] if HERE.parent.name == '.tmp' else HERE.parent
sys.path.insert(0, str(REPO / 'scripts'))
spec = importlib.util.spec_from_file_location('artifact_syntax_candidate', HERE / 'verify_ranking_delivery.py')
CHECK = importlib.util.module_from_spec(spec)
spec.loader.exec_module(CHECK)
from rust_item_utils import attached_outer_item_start


class DeliveryArtifactSyntaxTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='delivery-artifact-syntax-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.path = self.root / 'x.rs'

    def receipt(self, text, token='pub fn run', owner='P<T>', trait=None):
        self.path.write_text(text)
        start = text.index(token)
        end = CHECK.braced_end(CHECK.masked(text), text.index('{', start))
        lines = text.splitlines(keepends=True)
        attr = sum(map(len, lines[:attached_outer_item_start(lines, text.count('\n', 0, start))]))
        return dict(packet='w', path='x.rs', file_sha256=CHECK.digest(text.encode()), kind='method', symbol='run',
                    rust_owner=owner, rust_trait=trait, start_utf8_byte=len(text[:start].encode()),
                    end_utf8_byte=len(text[:end].encode()), item_sha256=CHECK.digest(text[start:end].encode()),
                    outer_attributes_sha256=CHECK.digest(text[attr:start].encode()))

    def check(self, receipt):
        return CHECK.artifact(receipt, {'w': self.root})

    def test_multiline_inherent_header(self):
        text = "impl<T: 'static>\n    P<T> {\n    pub fn run() {}\n}\n"
        self.assertIn('pub fn run', self.check(self.receipt(text)))

    def test_multiline_trait_header_and_where_clause(self):
        text = "impl<T>\n    Access<T>\n    for P<T>\nwhere T: Clone,\n{\n    pub fn run() {}\n}\n"
        self.check(self.receipt(text, trait='Access<T>'))

    def test_const_constructor_with_attached_attribute(self):
        text = "impl State {\n    #[inline]\n    pub const fn run() -> Self { Self }\n}\n"
        self.check(self.receipt(text, 'pub const fn run', 'State'))

    def test_multiline_owner_does_not_authorize_sibling(self):
        text = "impl<T>\n P<T> { pub fn other() {} }\nimpl<T>\n Q<T> {\n pub fn run() {}\n}\n"
        ref = self.receipt(text, owner='Q<T>')
        self.check(ref)
        ref['rust_owner'] = 'P<T>'
        with self.assertRaises(RuntimeError): self.check(ref)

    def test_trait_and_instantiated_domain_are_exact(self):
        text = "impl<T>\n Access<T> for P<T> {\n pub fn run() {}\n}\n"
        ref = self.receipt(text, trait='Access<T>')
        self.check(ref)
        for field, value in [('rust_owner', 'P<i32>'), ('rust_trait', 'Other<T>'), ('rust_trait', None)]:
            bad = copy.deepcopy(ref); bad[field] = value
            with self.assertRaises(RuntimeError): self.check(bad)

    def test_nested_module_and_nested_body_cannot_be_root_owner(self):
        for text in ["mod hidden {\nimpl<T>\n P<T> {\n pub fn run() {}\n}\n}\n",
                     "fn outer() {\nimpl<T>\n P<T> {\n pub fn run() {}\n}\n}\n"]:
            with self.assertRaises(RuntimeError): self.check(self.receipt(text))

    def test_multiline_headers_still_bind_exact_body_and_attributes(self):
        text = "impl<T>\n P<T> {\n #[inline]\n pub const fn run() { let x = 1; }\n}\n"
        ref = self.receipt(text, 'pub const fn run')
        self.check(ref)
        for changed in [text.replace('inline', 'cold'), text.replace('x = 1', 'x = 2')]:
            self.path.write_text(changed)
            stale = copy.deepcopy(ref); stale['file_sha256'] = CHECK.digest(changed.encode())
            with self.assertRaises(RuntimeError): self.check(stale)

    def test_impl_header_cannot_cross_semicolon_into_another_item(self):
        # An incomplete/invalid declaration must refuse, never lend ownership
        # to a later complete free function merely because its brace is next.
        text = "impl<T> P<T>;\npub fn run() {}\n"
        with self.assertRaises(RuntimeError): self.check(self.receipt(text))

    def test_multiline_impl_inside_raw_string_cannot_own_free_method(self):
        text = 'const TEXT: &str = r###"\nimpl<T>\n P<T> { fn imaginary() {} }\n"###;\npub fn run() {}\n'
        ref = self.receipt(text)
        with self.assertRaises(RuntimeError): self.check(ref)
        ref['rust_owner'] = None
        self.check(ref)

    def test_counter_only_regions_remain_forbidden(self):
        text = "impl<T>\n P<T> {\n pub fn run() {}\n}\n"
        ref = self.receipt(text)
        for kind in ('impl', 'module', 'macro_definition', 'macro_invocation', 'type_alias'):
            bad = copy.deepcopy(ref); bad['kind'] = kind
            with self.assertRaises(RuntimeError): self.check(bad)


if __name__ == '__main__':
    unittest.main()
