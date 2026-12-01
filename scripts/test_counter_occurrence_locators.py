import copy
import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1] if HERE.parent.name == '.tmp' else HERE.parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / 'scripts'))
spec = importlib.util.spec_from_file_location('verify_ranking_delivery', HERE / 'verify_ranking_delivery.py')
STRUCT = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = STRUCT
spec.loader.exec_module(STRUCT)
spec = importlib.util.spec_from_file_location('candidate_rng', HERE / 'verify_rng_client_api_delivery.py')
RNG = importlib.util.module_from_spec(spec)
spec.loader.exec_module(RNG)
from rust_item_utils import attached_outer_item_start, rust_semicolon_item_span
assert RNG.artifact is STRUCT.artifact


class CounterLocatorTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='rng-counter-locator-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.path = self.root / 'x.rs'

    def write(self, text):
        self.path.write_text(text)
        return text

    def ref(self, text, token, kind='method', symbol='run', owner='P', trait=None, occurrence=0):
        positions = [m.start() for m in __import__('re').finditer(__import__('re').escape(token), text)]
        start = positions[occurrence]
        code = STRUCT.masked(text)
        line = text.count('\n', 0, start)
        lines = text.splitlines(keepends=True)
        if kind in ('method', 'impl', 'type', 'module', 'macro_definition'):
            end = STRUCT.braced_end(code, code.index('{', start))
        else:
            l, c = rust_semicolon_item_span(lines, line, start - (text.rfind('\n', 0, start) + 1))
            end = sum(map(len, lines[:l])) + c
        attr = sum(map(len, lines[:attached_outer_item_start(lines, line)]))
        return dict(packet='w', path='x.rs', file_sha256=STRUCT.digest(text.encode()), kind=kind,
                    symbol=symbol, rust_owner=owner, rust_trait=trait,
                    start_utf8_byte=len(text[:start].encode()), end_utf8_byte=len(text[:end].encode()),
                    item_sha256=STRUCT.digest(text[start:end].encode()),
                    outer_attributes_sha256=STRUCT.digest(text[attr:start].encode()))

    def occurrence(self, text, token):
        start = text.index(token)
        return dict(path='x.rs', start_utf8_byte=len(text[:start].encode()),
                    end_utf8_byte=len(text[:start + len(token)].encode()),
                    match_sha256=STRUCT.digest(token.encode()))

    def check(self, ref, occurrence=None, region='item'):
        STRUCT.artifact(ref, {'w': self.root}, allow_counter_items=True)
        if occurrence is not None:
            RNG.validate_counter_occurrence_link(occurrence, ref, self.root, region)

    def test_exact_body_and_attached_doc_and_whitespace(self):
        text = self.write('impl P {\n    /// Unmodelled Java upcast: P -> Q.\n    pub fn run() { let x = 1; }\n}\n')
        ref = self.ref(text, 'pub fn run')
        self.check(ref, self.occurrence(text, 'Unmodelled Java upcast:'), 'attached_outer_doc')
        self.check(ref, self.occurrence(text, '    pub fn run() { let x = 1; }\n'), 'outer_whitespace')
        self.check(ref, self.occurrence(text, 'let x = 1;'))

    def test_stale_doc_body_and_attributes_rejected_independently(self):
        text = self.write('impl P {\n    /// doc A\n    #[inline]\n    pub fn run() { let x = 1; }\n}\n')
        ref = self.ref(text, 'pub fn run')
        for changed in [text.replace('doc A', 'doc B'), text.replace('inline', 'cold'), text.replace('x = 1', 'x = 2')]:
            self.write(changed)
            stale = copy.deepcopy(ref)
            stale['file_sha256'] = STRUCT.digest(changed.encode())
            with self.assertRaises(RuntimeError): self.check(stale)
        self.write(text)

    def test_orphan_doc_cannot_attach_across_a_sibling_item(self):
        text = self.write('impl P {\n    /// Unmodelled Java upcast:\n    fn other() {}\n    pub fn run() {}\n}\n')
        with self.assertRaises(RuntimeError):
            self.check(self.ref(text, 'pub fn run'), self.occurrence(text, 'Unmodelled Java upcast:'), 'attached_outer_doc')

    def test_same_function_name_in_other_owner_cannot_borrow_docs(self):
        text = self.write('impl P {\n    /// upcast\n    pub fn run() {}\n}\nimpl Q {\n    pub fn run() {}\n}\n')
        ref = self.ref(text, 'pub fn run', owner='Q', occurrence=1)
        with self.assertRaises(RuntimeError): self.check(ref, self.occurrence(text, 'upcast'), 'attached_outer_doc')
        ref['rust_owner'] = 'P'
        with self.assertRaises(RuntimeError): self.check(ref)

    def test_non_doc_attribute_or_comment_cannot_impersonate_doc(self):
        text = self.write('impl P {\n    #[allow(dead_code)]\n    pub fn run() {}\n}\n')
        with self.assertRaises(RuntimeError):
            self.check(self.ref(text, 'pub fn run'), self.occurrence(text, 'dead_code'), 'attached_outer_doc')

    def test_whitespace_projection_cannot_include_foreign_token(self):
        text = self.write('impl P { fn other() {}\n    pub fn run() {}\n}\n')
        ref = self.ref(text, 'pub fn run')
        with self.assertRaises(RuntimeError):
            self.check(ref, self.occurrence(text, 'fn other() {}\n    pub fn run() {}'), 'outer_whitespace')

    def test_widened_item_span_rejected_even_with_fresh_hash(self):
        text = self.write('impl P {\n    pub fn run() {}\n    fn other() {}\n}\n')
        ref = self.ref(text, 'pub fn run')
        ref['end_utf8_byte'] = text.index('\n}')
        ref['item_sha256'] = STRUCT.digest(text.encode()[ref['start_utf8_byte']:ref['end_utf8_byte']])
        with self.assertRaises(RuntimeError): self.check(ref)

    def test_complete_impl_header_and_body_are_hashed(self):
        text = self.write('impl<T> View<Box<dyn Any>> for P<T> {\n fn x() {}\n}\n')
        ref = self.ref(text, 'impl<T>', 'impl', 'impl', 'P<T>', 'View<Box<dyn Any>>')
        self.check(ref, self.occurrence(text, 'Box<dyn Any>'))
        wrong = copy.deepcopy(ref); wrong['rust_trait'] = 'View<T>'
        with self.assertRaises(RuntimeError): self.check(wrong)
        wrong = copy.deepcopy(ref); wrong['rust_owner'] = 'Q<T>'
        with self.assertRaises(RuntimeError): self.check(wrong)

    def test_multiline_impl_and_current_header_are_valid(self):
        text = self.write('impl<F> View for F\nwhere F: FnMut() -> i32 {\n fn x() {}\n}\n')
        self.check(self.ref(text, 'impl<F>', 'impl', 'impl', 'F', 'View'))

    def test_nested_or_escaping_impl_is_not_module_level(self):
        text = self.write('fn wrapper() {\n impl View for P { fn x() {} }\n}\n')
        with self.assertRaises(RuntimeError):
            self.check(self.ref(text, 'impl View', 'impl', 'impl', 'P', 'View'))
        text = self.write('impl View for P { fn x() {} }\nfn outside() {}\n')
        ref = self.ref(text, 'impl View', 'impl', 'impl', 'P', 'View')
        ref['end_utf8_byte'] = len(text.rstrip())
        ref['item_sha256'] = STRUCT.digest(text.encode()[ref['start_utf8_byte']:ref['end_utf8_byte']])
        with self.assertRaises(RuntimeError): self.check(ref)

    def test_exact_root_alias_and_macro_invocation(self):
        text = self.write('type Erased = Box<dyn Any>;\nbridge!(P, |x: &P| -> Box<dyn Any> { Box::new(x.clone()) });\n')
        self.check(self.ref(text, 'type Erased', 'type_alias', 'Erased', None))
        ref = self.ref(text, 'bridge!', 'macro_invocation', 'bridge', None)
        self.check(ref, self.occurrence(text, 'Box::new(x.clone())'))
        wrong = copy.deepcopy(ref); wrong['symbol'] = 'other'
        with self.assertRaises(RuntimeError): self.check(wrong)

    def test_alias_and_macro_fragment_or_nested_root_is_rejected(self):
        text = self.write('fn wrap() {\n type Erased = Box<dyn Any>;\n bridge!(P);\n}\n')
        for token,kind,symbol in [('type Erased','type_alias','Erased'),('bridge!','macro_invocation','bridge')]:
            with self.assertRaises(RuntimeError): self.check(self.ref(text,token,kind,symbol,None))
        text = self.write('type Erased = Box<dyn Any>;\n')
        ref = self.ref(text, 'type Erased', 'type_alias', 'Erased', None)
        ref['start_utf8_byte'] += len('type '); ref['item_sha256'] = STRUCT.digest(text.encode()[ref['start_utf8_byte']:ref['end_utf8_byte']])
        with self.assertRaises(RuntimeError): self.check(ref)

    def test_changed_macro_argument_and_match_digest_are_rejected(self):
        text = self.write('bridge!(P, 1);\n')
        ref = self.ref(text, 'bridge!', 'macro_invocation', 'bridge', None)
        self.write(text.replace('1', '2')); ref['file_sha256'] = STRUCT.digest(self.path.read_bytes())
        with self.assertRaises(RuntimeError): self.check(ref)
        self.write(text);ref=self.ref(text,'bridge!','macro_invocation','bridge',None)
        occurrence=self.occurrence(text,'1');occurrence['match_sha256']='0'*64
        with self.assertRaises(RuntimeError): self.check(ref,occurrence)

    def test_counter_only_kinds_cannot_admit_source_declaration_bodies(self):
        text = self.write('impl View for P { fn x() {} }\n')
        ref = self.ref(text, 'impl View', 'impl', 'impl', 'P', 'View')
        with self.assertRaises(RuntimeError): STRUCT.artifact(ref, {'w': self.root})

    def test_module_and_macro_definition_boundaries_remain_whole(self):
        text = self.write('pub mod native { impl P { fn x() {} } }\nmacro_rules! bridge { ($t:ty) => { impl View for $t {} }; }\n')
        self.check(self.ref(text,'pub mod native','module','native',None))
        self.check(self.ref(text,'macro_rules! bridge','macro_definition','bridge',None))
        # A token implementation inside a macro is never a top-level impl.
        with self.assertRaises(RuntimeError):
            self.check(self.ref(text,'impl View','impl','impl','$t','View'))
        ref=self.ref(text,'pub mod native','module','native',None)
        ref['symbol']='other'
        with self.assertRaises(RuntimeError): self.check(ref)

    def test_raw_final_group_requires_full_attributes_and_body_equality(self):
        text=self.write('impl P {\n    /// A\n    pub fn run() {}\n}\n')
        raw=self.ref(text,'pub fn run')
        occurrence=self.occurrence(text,'pub fn run() {}')
        finaldir=self.root/'final';finaldir.mkdir()
        changed=text.replace('/// A','/// B')
        (finaldir/'x.rs').write_text(changed)
        final=self.ref(changed,'pub fn run')
        group={'raw_item':raw,'item_index':0,'occurrences':[occurrence]}
        with self.assertRaises(RuntimeError):
            RNG.validate_group_item_links([group],[{'artifact':final}],self.root,finaldir,'w')

    def test_positive_noop_calls_still_fail_without_locator(self):
        generated=self.root/'translation/generated-crate/src/generated';generated.mkdir(parents=True)
        (generated/'x.rs').write_text('/* noop Java facade method call: P::run */\n')
        (self.root/'translation/generated-shared-support.rs').write_text('')
        with self.assertRaises(RuntimeError): RNG.counter_occurrences(self.root,'noop_facade_call_sites',{})


if __name__ == '__main__': unittest.main()
