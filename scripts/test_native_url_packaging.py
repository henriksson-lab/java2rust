#!/usr/bin/env python3
"""Native java.net.URL and a SOURCE URL must keep independent Rust owners."""
import importlib.util
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))
spec = importlib.util.spec_from_file_location("url_packaging_items", SCRIPTS / "merge-shared-support-facades.py")
items = importlib.util.module_from_spec(spec)
spec.loader.exec_module(items)


class NativeUrlPackagingTests(unittest.TestCase):
    def test_native_inventory_does_not_capture_the_source_leaf(self):
        script = (SCRIPTS / "translate-focused-package.sh").read_text()
        self.assertNotIn('name == "URL"', script)
        self.assertNotIn('impl_name == "URL"', script)
        self.assertNotIn('impl_target == "URL"', script)
        self.assertNotIn('pub struct URL {', script)
        self.assertIn('pub struct JavaNetURL {', script)
        self.assertIn('ClassLoader\\nJavaNetURL\\n', script)
        self.assertIn('URI\\nJavaNetURL\\nURLConnection\\n', script)
        self.assertIn("grep -R -q '^pub struct JavaNetURL'", script)

    def test_source_url_and_classloader_native_url_coexist_without_other_platform_facades(self):
        script = (SCRIPTS / "translate-focused-package.sh").read_text()
        begin = script.index("strip_shared_support_items() {")
        end = script.index("\nstrip_source_type_facade_stubs()", begin)
        classloader = script.index("# The root JavaClass facade uses ClassLoader.")
        start = script.index("<<'RUST'\n", classloader) + len("<<'RUST'\n")
        classloader = script[start:script.index("\nRUST\n", start)]
        self.assertIn("-> JavaNetURL", classloader)
        self.assertIn("-> Option<JavaNetURL>", classloader)
        native = '''#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct JavaNetURL { value: String }
impl JavaNetURL {
    pub fn new<S: Into<String>>(value:S)->Self { Self { value:value.into() } }
    pub fn get_file(&self)->String { self.value.clone() }
}
'''
        source = '''#[derive(Clone, PartialEq)]
pub struct URL { count:i32 }
impl URL {
    pub fn new(value:&str)->Self { Self { count:value.len() as i32 } }
    pub fn run()->i32 { Self::new("abc").count }
}
'''
        with tempfile.TemporaryDirectory(prefix="java2rust-native-url-package-") as temporary:
            work = Path(temporary)
            raw = work / "raw"; raw.mkdir()
            generated = work / "generated"; generated.mkdir()
            module = generated / "00001_URL.rs"
            (raw / module.name).write_text(native + source)
            module.write_text(native + source)
            shared = work / "shared.rs"
            shared.write_text("#[derive(Default)] pub struct InputStream;\n" + classloader)
            names = work / "shared.tsv"
            names.write_text("InputStream\nClassLoader\nJavaNetURL\n")
            harness = work / "strip.sh"
            harness.write_text('set -eu\n' + script[begin:end] + '\nstrip_shared_support_items "$1" "$2" "$3"\n')
            env = dict(os.environ, RUST_MIN_STACK="8388608", PYTHONDONTWRITEBYTECODE="1")
            commands = [
                ["bash", str(harness), str(module), str(names), str(SCRIPTS)],
                [sys.executable, str(SCRIPTS / "merge-shared-support-facades.py"),
                 "--generated-dir", str(generated), "--merge-input-dir", str(raw),
                 "--shared-support", str(shared), "--shared-types", str(names),
                 "--conflicts", str(work / "conflicts.tsv")],
            ]
            for command in commands:
                result = subprocess.run(command, capture_output=True, text=True, env=env)
                self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("pub struct URL { count:i32 }", module.read_text())
            self.assertIn('Self::new("abc").count', module.read_text())
            self.assertNotIn("pub struct JavaNetURL", module.read_text())
            self.assertIn("pub struct JavaNetURL", shared.read_text())
            self.assertNotIn("pub struct URL", shared.read_text())
            host = work / "host.rs"
            host.write_text(shared.read_text() + "\nmod translated {\n" + module.read_text() + '''
}
fn main() {
    assert_eq!(translated::URL::run(),3);
    assert_eq!(ClassLoader::get_system_resource("native").get_file(),"native");
    assert_eq!(ClassLoader.get_resource("other").unwrap().get_file(),"other");
}
''')
            for command in [["rustc", "--edition=2024", str(host), "-o", str(work / "host")], [str(work / "host")]]:
                result = subprocess.run(command, capture_output=True, text=True, env=env)
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_runtime_prelude_after_native_url_keeps_alias_trait_and_tls_inventory(self):
        with tempfile.TemporaryDirectory(prefix="java2rust-native-url-inventory-") as temporary:
            path = Path(temporary) / "00001_URL.rs"
            path.write_text('''pub struct JavaNetURL;
type PrivateAlias = i32;
trait PrivateDisplay { fn value(&self)->i32; }
thread_local! {
    static LOCAL_FLAG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub struct URL;
''')
            self.assertIn("PrivateDisplay", items.prelude_support_types(path))
            self.assertIn("PrivateAlias", {name for name, _ in items.prelude_alias_declarations(path)})
            values = items.parse_top_level_values(path)
            self.assertIn("LOCAL_FLAG", {item["name"] for item in values})
            self.assertTrue(any("thread_local!" in item["text"] for item in values))


if __name__ == "__main__":
    unittest.main()
