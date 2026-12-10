"""Original-source metadata tests; never execute scanned Java or a translator."""
import copy
import hashlib
import importlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True


EDGE_SOURCE = r'''package edge;
class Edge {
    int a=one(),b=two(); static int seed=one();
    static {seed++;} {a++;}
    Edge(){} Edge(int a){this.a=a;}
    private int method(int value){class Local{int own;} return value;}
    String method(String value){return value;}
    static int one(){return 1;} static int two(){return 2;}
    static class Defaulted {int field;}
    <T extends Number> T generic(T value){return value;}
    static class Parameterized<T> {Parameterized(T value){}}
    interface Call {default void call(){} void absent(); int FIELD=1;}
    Object anon=new Object(){int member;};
    // Supplementary character before the declaration: 😀
    String unicode="\u03bb😀";
    static final double NAN=0.0/0.0, INF=1.0/0.0;
    enum Choice {
        FIRST, SECOND(2);
        final int code;
        Choice(){this(1);} Choice(int code){this.code=code;}
    }
    interface ImplicitModifiers {
        int LIMIT=3;
        void abstractCall();
        default void defaultCall(){}
        static void staticCall(){}
    }
}
'''


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class SourceDeclarationCensusTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temporary = tempfile.TemporaryDirectory(
            prefix="java2rust-declaration-census-tests-", dir="/tmp")
        cls.addClassCleanup(cls.temporary.cleanup)
        cls.workspace = Path(cls.temporary.name)
        cls.jdk = Path(os.environ.get(
            "JAVA2RUST_ORIGINAL_ANALYSIS_JDK", "/usr/lib/jvm/java-19-openjdk-amd64"))
        release = (cls.jdk / "release").read_text()
        if 'JAVA_VERSION="19.' not in release:
            raise RuntimeError("Declaration metadata tests require the pinned JDK19 recipe")
        cls.environment = {
            key: value for key, value in os.environ.items()
            if key not in {
                "JAVA_TOOL_OPTIONS", "JDK_JAVA_OPTIONS", "JDK_JAVAC_OPTIONS",
                "_JAVA_OPTIONS", "CLASSPATH", "LD_PRELOAD", "LD_AUDIT"}}
        cls.environment.update(
            JAVA_HOME=str(cls.jdk), LC_ALL="C.UTF-8", LANG="C.UTF-8", TZ="UTC")
        cls.classes = cls.workspace / "helper-classes"
        helper = Path(__file__).with_name("SourceDeclarationCensus.java")
        cls.run_process([
            str(cls.jdk / "bin/javac"), "-encoding", "UTF-8", "-proc:none",
            "-d", str(cls.classes), str(helper)])

        cls.source_root = cls.workspace / "source"
        cls.source_root.mkdir()
        (cls.source_root / "Edge.java").write_text(EDGE_SOURCE, encoding="utf-8")
        (cls.source_root / "package-info.java").write_text(
            "/** Package metadata, no executable type. */ package edge;\n", encoding="utf-8")
        cls.report = cls.scan(cls.source_root, "edge.json")
        cls.expected = cls.input_hashes(cls.source_root)

        cls.latin_root = cls.workspace / "latin1"
        cls.latin_root.mkdir()
        (cls.latin_root / "Encoded.java").write_bytes(
            'class Encoded {String café="é"; String text(){return café;}}'.encode("iso-8859-1"))
        cls.latin_report = cls.scan(cls.latin_root, "latin1.json", encoding="ISO-8859-1")

        cls.invalid_root = cls.workspace / "invalid"
        cls.invalid_root.mkdir()
        (cls.invalid_root / "Broken.java").write_text(
            "class Broken {Unknown field; Unknown method(Unknown value){return value;}}",
            encoding="utf-8")
        cls.invalid_report = cls.scan(cls.invalid_root, "invalid.json", expected_exit=2)

    @classmethod
    def run_process(cls, command, expected_exit=0):
        result = subprocess.run(
            command, cwd=cls.workspace, env=cls.environment, text=True,
            capture_output=True, timeout=120)
        if result.returncode != expected_exit:
            raise AssertionError({"command": command, "expected_exit": expected_exit,
                                  "exit": result.returncode, "stdout": result.stdout,
                                  "stderr": result.stderr})
        return result

    @classmethod
    def scan(cls, source_root, output_name, encoding=None, expected_exit=0, release=None):
        output = cls.workspace / output_name
        command = [str(cls.jdk / "bin/java"), "-cp", str(cls.classes),
                   "SourceDeclarationCensus", str(source_root), str(output)]
        if encoding is not None:
            command.append(encoding)
        if release is not None:
            empty = cls.workspace / "empty-java-path"
            empty.mkdir(exist_ok=True)
            command.extend([str(release), str(empty)])
        cls.run_process(command, expected_exit)
        return json.loads(output.read_text(encoding="utf-8"))

    def test_explicit_release_limits_the_javac_api_surface(self):
        source_root = self.workspace / "jdk19-api"
        source_root.mkdir()
        (source_root / "Versioned.java").write_text(
            "class Versioned { long id() { return Thread.currentThread().threadId(); } }",
            encoding="utf-8")
        self.assertTrue(self.scan(source_root, "jdk19-api.json")["analyze_success"])
        self.assertFalse(self.scan(source_root, "jdk17-api.json", encoding="UTF-8",
                                   expected_exit=2, release=17)["analyze_success"])

    @staticmethod
    def input_hashes(root):
        return {path.relative_to(root).as_posix(): digest(path)
                for path in root.rglob("*.java")}

    def validate(self, report=None, **changes):
        # Imported only when tests run, after Root has created its owned module.
        module = importlib.import_module("source_declaration_census")
        arguments = dict(report=self.report if report is None else report,
                         source_root=self.source_root, expected_inputs=self.expected,
                         production_paths=set(self.expected), source_encoding="UTF-8")
        arguments.update(changes)
        return module.validate_census(**arguments)

    def replay_span_hashes(self, report, root, encoding):
        for row in report["explicit_rows"]:
            original = (root / row["relative_path"]).read_bytes().decode(encoding)
            utf16 = original.encode("utf-16-le")
            for key in ["span", "body_or_initializer_span"]:
                span = row[key]
                if span is None:
                    continue
                self.assertTrue(span["valid"], (row, key))
                selected = utf16[2 * span["start_utf16"]:2 * span["end_utf16"]]
                self.assertEqual(
                    hashlib.sha256(selected.decode("utf-16-le").encode("utf-8")).hexdigest(),
                    span["sha256_utf8"], (row, key))

    def test_original_parse_members_keep_owners_overloads_and_derived_defaults_separate(self):
        self.assertTrue(self.report["analyze_success"])
        self.assertTrue(self.report["metadata_valid"])
        self.assertEqual(self.report["row_validation_issues"], [])
        rows = self.report["explicit_rows"]
        self.assertEqual(len({row["id_sha256"] for row in rows}), len(rows))
        overloads = [row for row in rows
                     if row["owner_binary"] == "edge.Edge" and row["name"] == "method"]
        self.assertEqual({row["erased_descriptor"] for row in overloads},
                         {"(I)I", "(Ljava/lang/String;)Ljava/lang/String;"})
        self.assertIn("private", next(row for row in overloads
                                      if row["erased_descriptor"] == "(I)I")["effective_modifiers"])
        generic = next(row for row in rows
                       if row["owner_binary"] == "edge.Edge" and row["name"] == "generic")
        self.assertEqual(generic["type_parameters"], ["T extends Number"])
        self.assertEqual(generic["erased_descriptor"],
                         "(Ljava/lang/Number;)Ljava/lang/Number;")
        parameterized = next(row for row in rows
                             if row["owner_binary"] == "edge.Edge$Parameterized"
                             and row["kind"] == "type")
        self.assertEqual(parameterized["type_parameters"], ["T"])
        generic_constructor = next(row for row in rows
                                   if row["owner_binary"] == "edge.Edge$Parameterized"
                                   and row["kind"] == "constructor")
        self.assertEqual(generic_constructor["erased_descriptor"], "(Ljava/lang/Object;)V")
        self.assertTrue(any("$1Local" in row["owner_binary"] for row in rows))
        self.assertTrue(any(row["kind"] == "type" and row.get("written_name") == ""
                            for row in rows))
        self.assertFalse(any(row["owner_binary"] == "edge.Edge$Defaulted"
                             and row["kind"] == "constructor" for row in rows))
        self.assertTrue(any(row["owner_binary"] == "edge.Edge$Defaulted"
                            and row["kind"] == "CONSTRUCTOR"
                            and row["erased_descriptor"] == "()V"
                            for row in self.report["derived_analyzed_members"]))
        self.assertEqual(self.report["inputs"][1]["unit_disposition"], "no_source_type_declarations")
        self.assertEqual(self.report["inputs"][1]["top_level_declaration_count"], 0)
        self.assertIsInstance(self.validate(), dict)

    def test_initialization_sites_multifields_enum_and_effective_modifiers_preserve_source_roles(self):
        rows = self.report["explicit_rows"]
        self.assertEqual(sum(row["kind"] == "static_initializer" for row in rows), 1)
        self.assertEqual(sum(row["kind"] == "instance_initializer" for row in rows), 1)
        fields = [row for row in rows if row["owner_binary"] == "edge.Edge"
                  and row["kind"] == "field" and row["name"] in {"a", "b"}]
        self.assertEqual(len(fields), 2)
        self.assertNotEqual(fields[0]["id_sha256"], fields[1]["id_sha256"])
        self.assertNotEqual(fields[0]["body_or_initializer_span"]["sha256_utf8"],
                            fields[1]["body_or_initializer_span"]["sha256_utf8"])
        implicit = next(row for row in rows if row["owner_binary"] == "edge.Edge$ImplicitModifiers"
                        and row["name"] == "LIMIT")
        self.assertEqual(implicit["parse_tree_modifier_flags"], [])
        self.assertEqual(set(implicit["effective_modifiers"]), {"public", "static", "final"})
        constants = [row for row in rows if row["element_kind"] == "ENUM_CONSTANT"]
        self.assertEqual({row["name"] for row in constants}, {"FIRST", "SECOND"})
        first = next(row for row in constants if row["name"] == "FIRST")
        self.assertTrue(first["enum_constant_initialization_anchor"]["valid"])
        self.assertIsNone(first["body_or_initializer_span"])
        self.assertFalse(first["javac_initializer_tree_span"]["valid"])

    def test_unicode_nonfinite_constants_and_explicit_encoding_preserve_valid_json_and_spans(self):
        self.replay_span_hashes(self.report, self.source_root, "utf-8")
        constants = {row["name"]: row["constant_value"] for row in self.report["explicit_rows"]
                     if row["kind"] == "field" and row["name"] in {"NAN", "INF"}}
        self.assertEqual(constants["NAN"]["nonfinite_java_constant"], "NaN")
        self.assertEqual(constants["INF"]["nonfinite_java_constant"], "Infinity")
        self.assertTrue(constants["NAN"]["raw_bits_hex"])
        self.assertEqual(self.latin_report["source_encoding"], "ISO-8859-1")
        self.assertTrue(self.latin_report["metadata_valid"])
        self.replay_span_hashes(self.latin_report, self.latin_root, "iso-8859-1")
        self.assertIsInstance(self.validate(
            self.latin_report, source_root=self.latin_root,
            expected_inputs=self.input_hashes(self.latin_root), production_paths={"Encoded.java"},
            source_encoding="ISO-8859-1"), dict)
        self.assertEqual(list(self.source_root.rglob("*.class")), [])
        self.assertEqual(list(self.latin_root.rglob("*.class")), [])

    def test_unresolved_type_metadata_is_rejected_instead_of_reporting_complete_census(self):
        self.assertFalse(self.invalid_report["analyze_success"])
        self.assertFalse(self.invalid_report["metadata_valid"])
        self.assertTrue(self.invalid_report["row_validation_issues"])
        with self.assertRaises(RuntimeError):
            self.validate(self.invalid_report, source_root=self.invalid_root,
                          expected_inputs=self.input_hashes(self.invalid_root),
                          production_paths={"Broken.java"})

    def test_validator_independently_rejects_tampered_span_foreign_input_and_missing_typed_metadata(self):
        tampered = copy.deepcopy(self.report)
        tampered["explicit_rows"][0]["span"]["sha256_utf8"] = "0" * 64
        with self.assertRaises(RuntimeError):
            self.validate(tampered)
        foreign = copy.deepcopy(self.report)
        foreign["inputs"][0]["relative_path"] = "../Foreign.java"
        with self.assertRaises(RuntimeError):
            self.validate(foreign)
        missing = copy.deepcopy(self.report)
        row = next(row for row in missing["explicit_rows"] if row["kind"] == "method")
        row["element_resolved"] = False
        row["erased_descriptor"] = None
        with self.assertRaises(RuntimeError):
            self.validate(missing)


if __name__ == "__main__":
    unittest.main()
