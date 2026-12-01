import copy
import unittest
from test_counter_occurrence_locators import CounterLocatorTests, STRUCT, RNG


class RuntimeModuleReceiptTests(CounterLocatorTests):
    def test_exact_native_module_is_runtime_only(self):
        text = self.write('pub mod names {\n std::thread_local! { static VALUE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) }; }\n pub fn current() -> i32 { VALUE.with(|v| v.get()) }\n}\n')
        ref = self.ref(text, 'pub mod names', 'module', 'names', None)
        with self.assertRaises(RuntimeError): STRUCT.artifact(ref, {'w': self.root})
        self.assertIn('pub fn current', RNG.runtime_artifact(ref, {'w': self.root}))
        RNG.validate_runtime_item({'artifact':ref, 'disposition':'native_kernel', 'semantic_review':'Exact native thread-local read and constant initializer reviewed.'}, {'w':self.root})

    def test_other_counter_only_kinds_stay_forbidden_at_runtime(self):
        for text, token, kind, symbol, owner in [
            ('impl P { pub fn run() {} }\n','impl P','impl','impl','P'),
            ('type P = i32;\n','type P','type_alias','P',None),
            ('make! { P };\n','make!','macro_invocation','make',None),
            ('macro_rules! make { () => {} }\n','macro_rules! make','macro_definition','make',None)]:
            self.write(text);ref=self.ref(text,token,kind,symbol,owner)
            with self.assertRaises(RuntimeError): RNG.runtime_artifact(ref, {'w':self.root})

    def test_module_cannot_hide_selected_placeholders(self):
        for marker in ('todo','compile_error','unimplemented'):
            text=self.write('pub mod names {\n pub fn current() { '+marker+'!("missing"); }\n}\n')
            ref=self.ref(text,'pub mod names','module','names',None)
            with self.assertRaises(RuntimeError): RNG.runtime_artifact(ref, {'w':self.root})

    def test_unselected_module_requires_explicit_exclusion(self):
        text=self.write('mod names { fn current() { todo!(); } }\n')
        ref=self.ref(text,'mod names','module','names',None)
        item={'artifact':ref,'disposition':'nonexecuted_support','semantic_review':'Candidate exclusion'}
        with self.assertRaises(RuntimeError): RNG.validate_runtime_item(item, {'w':self.root})
        item['nonreachable_from_reviewed_roots']=True
        RNG.validate_runtime_item(item, {'w':self.root})

    def test_runtime_modules_bind_whole_body_attributes_and_symbol(self):
        text=self.write('#[allow(dead_code)]\npub mod names {\n pub fn current() {}\n}\n')
        ref=self.ref(text,'pub mod names','module','names',None)
        RNG.runtime_artifact(ref, {'w':self.root})
        for field,value in [('symbol','other'),('outer_attributes_sha256',STRUCT.digest(b''))]:
            bad=copy.deepcopy(ref);bad[field]=value
            with self.assertRaises(RuntimeError): RNG.runtime_artifact(bad, {'w':self.root})
        bad=copy.deepcopy(ref);bad['end_utf8_byte']-=1
        bad['item_sha256']=STRUCT.digest(text.encode()[bad['start_utf8_byte']:bad['end_utf8_byte']])
        with self.assertRaises(RuntimeError): RNG.runtime_artifact(bad, {'w':self.root})

    def test_function_local_and_nested_module_cannot_pose_as_root_module(self):
        for text in ['fn outer() {\nmod names { pub fn current() {} }\n}\n','mod outer {\nmod names { pub fn current() {} }\n}\n']:
            self.write(text);ref=self.ref(text,'mod names','module','names',None)
            with self.assertRaises(RuntimeError): RNG.runtime_artifact(ref, {'w':self.root})

    def test_comments_and_strings_are_not_placeholder_calls(self):
        text=self.write('mod names {\n pub fn current() { let s = "todo!()"; /* compile_error!() */ }\n}\n')
        ref=self.ref(text,'mod names','module','names',None)
        RNG.runtime_artifact(ref, {'w':self.root})


if __name__ == '__main__':
    # The inherited counter controls run separately; select only these seven.
    suite=unittest.TestSuite(RuntimeModuleReceiptTests(name) for name in RuntimeModuleReceiptTests.__dict__ if name.startswith('test_'))
    raise SystemExit(not unittest.TextTestRunner().run(suite).wasSuccessful())
