"""Fast structural and compile controls for alias-aware support assembly."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from rust_item_utils import attached_outer_item_start, compiler_owned_source_types, expand_inherent_impl_alias, has_associated_definitions, impl_header_parts, impl_target_name, retained_carrier_target_name


class AliasImplTests(unittest.TestCase):
    def test_compiler_owned_marker_requires_actual_unique_adjacent_struct(self):
        marker = '// java2rust-source-owned-type: Opaque\n'
        self.assertEqual(compiler_owned_source_types(marker + '#[derive(Clone)]\npub struct Opaque {}\n'), {'Opaque'})
        for suffix in ['pub struct Other {}\n', 'fn unrelated() {}\npub struct Opaque {}\n', 'pub struct Opaque {}\npub struct Opaque {}\n', '']:
            self.assertEqual(compiler_owned_source_types(marker + suffix), set())

    def test_compiler_owned_marker_text_in_literals_comments_or_nested_bodies_is_not_ownership(self):
        marker = '// java2rust-source-owned-type: Opaque\npub struct Opaque {}\n'
        for text in ['const TEXT:&str="' + marker + '";', 'const TEXT:&str=r##"' + marker + '"##;', '/* ' + marker + ' */', 'fn f(){\n' + marker + '}']:
            self.assertEqual(compiler_owned_source_types(text), set())

    def test_compiler_owned_marker_prefix_lookalikes_never_grant_ownership(self):
        for prefix in ['//java2rust-source-owned-type: ', '// java2rust_source_owned_type: ',
                       '// java2rust-source-owned-type： ', '// java2rust-source-owned-type:']:
            with self.subTest(prefix=prefix):
                self.assertEqual(compiler_owned_source_types(prefix + 'Opaque\npub struct Opaque {}\n'), set())
        self.assertEqual(compiler_owned_source_types('pub struct Opaque {}\n'), set())
        marker = '// java2rust-source-owned-type: Opaque\n'
        self.assertEqual(compiler_owned_source_types(marker + '#[derive(Clone)]\npub(crate) struct Opaque<T> { value: T }\n'), {'Opaque'})
        for wrapper in ['const BYTES:&[u8]=br###"' + marker + 'pub struct Opaque {}\n"###;',
                        '/* outer /* ' + marker + ' */ inner */\npub struct Opaque {}\n']:
            self.assertEqual(compiler_owned_source_types(wrapper), set())

    def test_compiler_owned_marker_restores_actual_secondary_header_impl(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location('ownership_merge', Path(__file__).with_name('merge-shared-support-facades.py'))
        merger = importlib.util.module_from_spec(spec); spec.loader.exec_module(merger)
        with tempfile.TemporaryDirectory(prefix='new-java2rust-opaque-owner-') as directory:
            root = Path(directory); raw = root/'raw'/'00001_First.rs'; raw.parent.mkdir()
            raw.write_text('// java2rust-source-owned-type: Opaque\npub struct Opaque {}\nimpl Proof for std::rc::Rc<Opaque> {}\npub struct First {}\n')
            generated = root/'00001_First.rs'; generated.write_text('pub struct First {}\n')
            self.assertIn('Opaque', merger.prelude_source_owned_nested_types(raw))
            merger.restore_source_owned_wrapper_impls(generated, raw)
            self.assertIn('impl Proof for std::rc::Rc<Opaque>', generated.read_text())

    def test_manifest_only_conversion_target_restores_its_declaration(self):
        with tempfile.TemporaryDirectory(prefix='new-java2rust-conversion-manifest-', dir=os.environ.get('TMPDIR')) as directory:
            root = Path(directory)
            generated = root / 'generated'; generated.mkdir()
            module = generated / 'First.rs'
            module.write_text('''
pub struct Carrier { pub value: i32 }
impl Carrier {
    pub fn value(&self) -> i32 { self.value }
}
impl From<First> for Carrier {
    fn from(value: First) -> Self { Carrier { value: value.0 } }
}
pub struct First(pub i32);
''')
            shared = root / 'shared.rs'; shared.write_text('')
            types = root / 'types.tsv'; types.write_text('Carrier\n')
            result = subprocess.run([
                sys.executable, str(Path(__file__).with_name('merge-shared-support-facades.py')),
                '--generated-dir', str(generated), '--shared-support', str(shared),
                '--shared-types', str(types), '--conflicts', str(root / 'conflicts.tsv'),
            ], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            source = root / 'probe.rs'
            source.write_text(shared.read_text() + '\nuse first::First;\nmod first { use super::*;\n' + module.read_text()
                              + '\n}\nfn main() { let value: Carrier = first::First(17).into(); assert_eq!(value.value(), 17); }\n')
            result = subprocess.run(['rustc', '--edition=2021', str(source), '-o', str(root / 'probe')], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr + source.read_text())
            subprocess.run([str(root / 'probe')], check=True)

    def test_coherence_macro_keeps_private_helpers_and_their_storage_types(self):
        seed = 'pub trait Access { fn read(&self) -> i32; }\npub struct Anchor;\n'
        kernel = seed + '''
struct Hidden { value: i32 }
fn hidden() -> Hidden { Hidden { value: 17 } }
fn helper() -> i32 { hidden().value }
macro_rules! access_impl {
    ($ty:ty) => {
        impl Access for $ty { fn read(&self) -> i32 { helper() } }
    };
}
access_impl!(Anchor);
'''
        with tempfile.TemporaryDirectory(prefix='new-java2rust-macro-helper-', dir=os.environ.get('TMPDIR')) as directory:
            root = Path(directory)
            generated = root / 'generated'; generated.mkdir()
            (generated / 'First.rs').write_text(kernel + '\npub struct First;\n')
            shared = root / 'shared.rs'; shared.write_text(seed)
            types = root / 'types.tsv'; types.write_text('Access\nAnchor\n')
            result = subprocess.run([
                sys.executable, str(Path(__file__).with_name('merge-shared-support-facades.py')),
                '--generated-dir', str(generated), '--shared-support', str(shared),
                '--shared-types', str(types), '--conflicts', str(root / 'conflicts.tsv'),
            ], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            source = root / 'probe.rs'; source.write_text(shared.read_text() + '\nfn main() { assert_eq!(Anchor.read(), 17); }\n')
            result = subprocess.run(['rustc', '--edition=2021', str(source), '-o', str(root / 'probe')], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr + source.read_text())
            subprocess.run([str(root / 'probe')], check=True)

    def test_alias_factory_follows_a_target_discovered_by_dependency_closure(self):
        seed = '''
pub trait Access { type Slice; }
pub struct Anchor;
'''
        kernel = seed + '''
pub struct Carrier<S>(pub S);
pub struct LocalSource(pub i32);
pub type Local = Carrier<LocalSource>;
impl Local {
    pub fn from_source(value: i32) -> Self { Carrier(LocalSource(value)) }
}
impl Access for Anchor {
    type Slice = Carrier<LocalSource>;
}
'''
        with tempfile.TemporaryDirectory(prefix='new-java2rust-late-alias-', dir=os.environ.get('TMPDIR')) as directory:
            root = Path(directory)
            generated = root / 'generated'
            generated.mkdir()
            (generated / 'First.rs').write_text(kernel + '\npub struct First;\n')
            shared = root / 'shared.rs'
            shared.write_text(seed)
            types = root / 'types.tsv'
            types.write_text('Access\nAnchor\n')
            result = subprocess.run([
                sys.executable, str(Path(__file__).with_name('merge-shared-support-facades.py')),
                '--generated-dir', str(generated), '--shared-support', str(shared),
                '--shared-types', str(types), '--conflicts', str(root / 'conflicts.tsv'),
            ], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            text = shared.read_text()
            probe = root / 'probe.rs'
            probe.write_text(text + '\nfn main() { assert_eq!(Local::from_source(4).0.0, 4); }\n')
            result = subprocess.run(['rustc', '--edition=2021', str(probe), '-o', str(root / 'probe')], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr + text)
            subprocess.run([str(root / 'probe')], check=True)

    def test_manifest_only_alias_restores_its_nominal_owner_and_factory(self):
        kernel = '''
pub struct Holder<T>(pub T);
pub struct LocalSource(pub i32);
pub type Local = Holder<LocalSource>;
impl Local {
    pub fn from_source(value: i32) -> Self { Holder(LocalSource(value)) }
}
impl From<i32> for Local {
    fn from(value: i32) -> Self { Self::from_source(value) }
}
'''
        with tempfile.TemporaryDirectory(prefix='new-java2rust-manifest-alias-', dir=os.environ.get('TMPDIR')) as directory:
            root = Path(directory)
            generated = root / 'generated'
            generated.mkdir()
            (generated / 'First.rs').write_text(kernel + '\npub struct First;\n')
            shared = root / 'shared.rs'
            shared.write_text('')
            types = root / 'types.tsv'
            types.write_text('Local\n')
            result = subprocess.run([
                sys.executable, str(Path(__file__).with_name('merge-shared-support-facades.py')),
                '--generated-dir', str(generated), '--shared-support', str(shared),
                '--shared-types', str(types), '--conflicts', str(root / 'conflicts.tsv'),
            ], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            text = shared.read_text()
            probe = root / 'probe.rs'
            probe.write_text(text + '\nfn main() { assert_eq!(Local::from(4).0.0, 4); }\n')
            result = subprocess.run(['rustc', '--edition=2021', str(probe), '-o', str(root / 'probe')], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr + text)
            subprocess.run([str(root / 'probe')], check=True)

    def test_protected_aliases_reconcile_specialized_seed_and_raw_methods(self):
        seed = '''
pub struct Store<S> { pub value: i32, marker: std::marker::PhantomData<S> }
pub struct LocalProvider;
pub struct SyncProvider;
pub type Local = Store<LocalProvider>;
pub type Sync = Store<SyncProvider>;
impl Local { pub fn existing() -> i32 { 7 } }
'''.replace('impl Local { pub fn existing() -> i32 { 7 } }', '''impl Local {
    pub fn existing() -> i32 { 7 }
}''')
        surface = '''
impl Local {
    pub const SLOT: i32 = 1;
    pub fn from_source<T: Into<i32>>(value: T) -> Self { Store { value: value.into(), marker: std::marker::PhantomData } }
}
impl Sync {
    pub const SLOT: i32 = 2;
    pub fn from_sync(value: i32) -> Self { Store { value, marker: std::marker::PhantomData } }
}
impl From<Sync> for Local {
    fn from(value: Sync) -> Self { Self::from_source(value.value) }
}
'''
        with tempfile.TemporaryDirectory(prefix="new-java2rust-protected-alias-", dir=os.environ.get("TMPDIR")) as directory:
            root = Path(directory)
            generated = root / 'generated'
            generated.mkdir()
            for name in ['First', 'Second']:
                (generated / (name + '.rs')).write_text(seed + surface + '\npub struct ' + name + ';\n')
            (generated / 'Third.rs').write_text(seed.replace('Local = Store<LocalProvider>', 'Local = Store<SyncProvider>') + '''
impl Local {
    pub const WRONG: i32 = 9;
    pub fn wrong_domain() -> Self { Store { value: 9, marker: std::marker::PhantomData } }
}
pub struct Third;
''')
            shared = root / 'shared.rs'
            shared.write_text(seed)
            types = root / 'types.tsv'
            types.write_text('Store\nLocalProvider\nSyncProvider\nLocal\nSync\n')
            result = subprocess.run([
                sys.executable, str(Path(__file__).with_name('merge-shared-support-facades.py')),
                '--generated-dir', str(generated), '--shared-support', str(shared),
                '--shared-types', str(types), '--conflicts', str(root / 'conflicts.tsv'),
            ], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            text = shared.read_text()
            self.assertNotIn('wrong_domain', text)
            self.assertNotIn('WRONG:', text)
            probe = root / 'probe.rs'
            probe.write_text(text + '''
fn main() {
    assert_eq!(Local::existing(), 7);
    assert_eq!(Local::SLOT, 1);
    assert_eq!(Sync::SLOT, 2);
    assert_eq!(Local::from_source(3i8).value, 3);
    assert_eq!(Local::from(Sync::from_sync(4)).value, 4);
}
''')
            result = subprocess.run(['rustc', '--edition=2021', str(probe), '-o', str(root / 'probe')], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr + text)
            subprocess.run([str(root / 'probe')], check=True)

    def test_dyn_target_bounds_preserve_nominal_owner(self):
        for target in ["dyn View + '_", "dyn api::View + Send + Sync + 'static", "&'a mut dyn api::View<T> + Send + 'a"]:
            self.assertEqual(impl_target_name(target), "View")
        self.assertEqual(impl_header_parts("impl Identity for dyn View + '_ {"), ("Identity", "dyn View + '_"))
        for target in ["dyn View + '_", "&'a dyn api::View<T> + Send + 'a", "std::sync::Arc<std::sync::Mutex<dyn api::View + Send + '_>>"]:
            self.assertEqual(retained_carrier_target_name(target), "View")
        self.assertEqual(retained_carrier_target_name("std::rc::Rc<std::cell::RefCell<Payload<T>>>"), "Payload")
        self.assertEqual(retained_carrier_target_name("Other<Payload>"), "Other")

    def test_trait_only_aliases_and_private_contracts_follow_nominal_owner(self):
        kernel = r"""
pub struct Store<T>(pub T);
pub type Text = Store<Vec<u16>>;
pub type View = Text;
trait Units { fn units(&self) -> &[u16]; }
impl From<Vec<u16>> for View {
    fn from(value: Vec<u16>) -> Self { Store(value) }
}
impl Units for Text {
    fn units(&self) -> &[u16] { &self.0 }
}
impl<'a> Units for &'a View {
    fn units(&self) -> &[u16] { &self.0 }
}
"""
        with tempfile.TemporaryDirectory(prefix="new-java2rust-alias-traits-", dir=os.environ.get("TMPDIR")) as directory:
            root = Path(directory)
            generated = root / "generated"
            generated.mkdir()
            for name in ["First", "Second"]:
                (generated / f"{name}.rs").write_text(kernel + f"\npub struct {name};\n")
            shared = root / "shared.rs"
            result = subprocess.run([
                sys.executable, str(Path(__file__).with_name("merge-shared-support-facades.py")),
                "--generated-dir", str(generated), "--shared-support", str(shared),
                "--shared-types", str(root / "types.tsv"), "--conflicts", str(root / "conflicts.tsv"),
            ], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            text = shared.read_text()
            self.assertEqual(text.count("trait Units"), 1, text)
            self.assertEqual(text.count("impl From<Vec<u16>> for View"), 1, text)
            source = root / "probe.rs"
            source.write_text(text + '''
fn main() {
    let value = View::from(vec![0xd800, 65, 0xdc00]);
    assert_eq!(Units::units(&value), &[0xd800, 65, 0xdc00]);
    assert_eq!(Units::units(&&value), &[0xd800, 65, 0xdc00]);
}
''')
            binary = root / "probe"
            result = subprocess.run(["rustc", "--edition=2024", str(source), "-o", str(binary)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            subprocess.run([str(binary)], check=True)

    def test_promoted_trait_keeps_dyn_capability_and_rejects_bare_opaque_impl(self):
        kernel = r"""
pub trait Identity { fn token(&self) -> i32; }
pub trait View { fn read(&self) -> i32; }
impl Identity for View {
    fn token(&self) -> i32 { 0 }
}
impl Identity for dyn View + '_ {
    fn token(&self) -> i32 { self.read() }
}
"""
        with tempfile.TemporaryDirectory(prefix="new-java2rust-dyn-capability-", dir=os.environ.get("TMPDIR")) as directory:
            root = Path(directory)
            generated = root / "generated"
            generated.mkdir()
            for name in ["First", "Second"]:
                (generated / f"{name}.rs").write_text(kernel + f"\npub struct {name};\n")
            shared = root / "shared.rs"
            result = subprocess.run([
                sys.executable, str(Path(__file__).with_name("merge-shared-support-facades.py")),
                "--generated-dir", str(generated), "--shared-support", str(shared),
                "--shared-types", str(root / "types.tsv"), "--conflicts", str(root / "conflicts.tsv"),
            ], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            text = shared.read_text()
            self.assertEqual(text.count("impl Identity for dyn View + '_"), 1, text)
            self.assertNotIn("impl Identity for View {", text)
            source = root / "probe.rs"
            source.write_text(text + """
struct Item(i32);
impl View for Item { fn read(&self) -> i32 { self.0 } }
fn main() {
    let value: Box<dyn View> = Box::new(Item(17));
    assert_eq!(Identity::token(&*value), 17);
}
""")
            binary = root / "probe"
            result = subprocess.run(["rustc", "--edition=2024", str(source), "-o", str(binary)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            subprocess.run([str(binary)], check=True)

    def test_moved_items_keep_all_outer_attributes(self):
        lines = '''pub struct Earlier;

#[repr(transparent)]
#[derive(Clone, Copy)]
/// A unit retaining its representation.
#[cfg_attr(
    feature = "quoted ] [ braces { }",
    allow(dead_code)
)]
pub struct Unit(u16);
'''.splitlines(keepends=True)
        self.assertEqual(attached_outer_item_start(lines, len(lines) - 1), 2)
        self.assertEqual(attached_outer_item_start(["#![allow(dead_code)]\n", "pub struct Unit;\n"], 1), 1)
        self.assertEqual(attached_outer_item_start(["let value = [1, 2];\n", "pub struct Unit;\n"], 1), 1)

    def test_associated_contracts_survive_actual_trait_promotion(self):
        kernel = r"""
pub trait AllocationAccess {
    type Value;
    const TAG: &'static str;
    fn read(&self) -> Self::Value;
}
impl<T: Clone> AllocationAccess for std::rc::Rc<std::cell::RefCell<T>> {
    type Value = T;
    const TAG: &'static str = "associated;{}";
    fn read(&self) -> Self::Value { self.borrow().clone() }
}
"""
        self.assertTrue(has_associated_definitions(kernel.split("impl", 1)[1]))
        self.assertFalse(has_associated_definitions("""
impl Value {
    const fn empty() -> usize { 0 }
    fn method() {
        type Local = usize;
        const LOCAL: Local = 1;
    }
}
"""))
        with tempfile.TemporaryDirectory(prefix="new-java2rust-associated-", dir=os.environ.get("TMPDIR")) as directory:
            root = Path(directory)
            generated = root / "generated"
            generated.mkdir()
            for name in ["First", "Second"]:
                variant = kernel if name == "First" else kernel.replace("type Value;", "type Value; // same ABI, distinct declaration text")
                (generated / f"{name}.rs").write_text(variant + f"\npub struct {name};\n")
            shared = root / "shared.rs"
            types = root / "shared-types.tsv"
            shared.write_text("")
            types.write_text("")
            result = subprocess.run([
                sys.executable, str(Path(__file__).with_name("merge-shared-support-facades.py")),
                "--generated-dir", str(generated), "--shared-support", str(shared),
                "--shared-types", str(types), "--conflicts", str(root / "conflicts.tsv"),
            ], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            text = shared.read_text()
            self.assertEqual(text.count("type Value = T;"), 1, text)
            self.assertEqual(text.count('const TAG: &\'static str = "associated;{}";'), 1, text)
            source = root / "probe.rs"
            source.write_text(text + """
fn main() {
    let value = std::rc::Rc::new(std::cell::RefCell::new(17));
    assert_eq!(AllocationAccess::read(&value), 17);
    assert_eq!(<std::rc::Rc<std::cell::RefCell<i32>> as AllocationAccess>::TAG, "associated;{}");
}
""")
            binary = root / "probe"
            result = subprocess.run(["rustc", "--edition=2024", str(source), "-o", str(binary)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            subprocess.run([str(binary)], check=True)

    def test_expansion_preserves_applied_arguments_and_bounds(self):
        alias = "pub type Local<T> = Store<T, Backend<T>>;"
        self.assertEqual(
            expand_inherent_impl_alias("impl<U: Clone> Local<U> where U: Send", alias),
            "impl<U: Clone> Store<U, Backend<U>> where U: Send",
        )
        self.assertEqual(
            expand_inherent_impl_alias("impl<U> Local<U>\nwhere U: Send,", alias),
            "impl<U> Store<U, Backend<U>>\nwhere U: Send,",
        )
        self.assertEqual(
            expand_inherent_impl_alias(
                "impl<T, const N: usize> Local<T, N>",
                "pub type Local<T, const N: usize> = Store<[T; N], Backend<(T, T)>>;",
            ),
            "impl<T, const N: usize> Store<[T; N], Backend<(T, T)>>",
        )
        self.assertEqual(
            expand_inherent_impl_alias("impl Alias", "pub type Alias = Target;"),
            "impl Target",
        )
        self.assertEqual(
            expand_inherent_impl_alias(
                "impl<'x, T> View<'x, T>",
                "pub type View<'a, T> = Store<&'a T, Backend<T>>;",
            ),
            "impl<'x, T> Store<&'x T, Backend<T>>",
        )
        self.assertIsNone(expand_inherent_impl_alias(
            "impl View", "pub type View<T> = Store<T, Backend<T>>;",
        ))
        self.assertEqual(
            impl_header_parts("impl<F: Fn() -> Box<dyn Any>> Alias<F> {"),
            (None, "Alias<F>"),
        )

    def test_specialized_methods_and_constants_survive_the_actual_merger(self):
        kernel = r"""
pub struct Store<T, B> { pub values: Vec<T>, pub backing: B }
pub struct LocalBacking<T> { pub marker: std::marker::PhantomData<T> }
pub struct RemoteBacking<T> { pub marker: std::marker::PhantomData<T> }
pub type Local<T> = Store<T, LocalBacking<T>>;
pub type Remote<T> = Store<T, RemoteBacking<T>>;
impl<T, B> Store<T, B> {
    pub fn len(&self) -> usize { self.values.len() }
}
impl<T: Clone> Local<T> {
    pub const KIND: u8 = 1;
    pub fn local(value: T) -> Self {
        Self { values: vec![value.clone()], backing: LocalBacking { marker: std::marker::PhantomData } }
    }
}
impl<T> Remote<T>
where T: Default,
{
    pub const KIND: u8 = 2;
    pub fn remote() -> Self {
        Self { values: vec![T::default()], backing: RemoteBacking { marker: std::marker::PhantomData } }
    }
}
"""
        with tempfile.TemporaryDirectory(prefix="new-java2rust-alias-", dir=os.environ.get("TMPDIR")) as directory:
            root = Path(directory)
            generated = root / "generated"
            generated.mkdir()
            for index, name in enumerate(["First", "Second"], 1):
                (generated / f"{index:05}_{name}.rs").write_text(kernel + f"\npub struct {name};\n")
            shared = root / "shared.rs"
            types = root / "shared-types.tsv"
            shared.write_text("")
            types.write_text("")
            result = subprocess.run([
                sys.executable, str(Path(__file__).with_name("merge-shared-support-facades.py")),
                "--generated-dir", str(generated), "--shared-support", str(shared),
                "--shared-types", str(types), "--conflicts", str(root / "conflicts.tsv"),
            ], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            text = shared.read_text()
            self.assertIn("impl<T: Clone> Store<T, LocalBacking<T>>", text)
            self.assertIn("impl<T> Store<T, RemoteBacking<T>>\nwhere T: Default,", text)
            self.assertEqual(text.count("pub const KIND:"), 2, text)
            source = root / "probe.rs"
            source.write_text(text + """
fn main() {
    let local = Local::<u8>::local(7);
    let remote = Remote::<u8>::remote();
    assert_eq!(local.values, vec![7]);
    assert_eq!(remote.values, vec![0]);
    assert_eq!(Local::<u8>::KIND, 1);
    assert_eq!(Remote::<u8>::KIND, 2);
    assert_eq!(local.len(), remote.len());
}
""")
            binary = root / "probe"
            result = subprocess.run(["rustc", "--edition=2024", str(source), "-o", str(binary)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            subprocess.run([str(binary)], check=True)


if __name__ == "__main__":
    unittest.main()
