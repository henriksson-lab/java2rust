#!/usr/bin/env python3
"""Python/shell-only structural item regressions; never calls rustc/Cargo."""
import ast
import importlib.util
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest
from unittest import mock
import rust_item_utils as rust_items

from rust_item_utils import (rust_semicolon_item_span, rust_type_alias_item_end,
    rust_semicolon_assembly_lines, rust_type_alias_line_extents,
    rust_structural_brace_lines)

SCRIPTS = Path(__file__).resolve().parent
ACTUAL = ('type JavaNumberErasedProjector = dyn Fn(&dyn std::any::Any) -> JavaNumberProjection<Box<dyn std::any::Any>>\n'
          '    + ::std::marker::Send\n    + ::std::marker::Sync;')


class MultilineAliasTests(unittest.TestCase):
    def assert_span(self, alias):
        text = alias + '\n#[derive(Clone)]\nstruct Adjacent;\n'
        lines = text.splitlines(keepends=True)
        line, column = rust_semicolon_item_span(lines, 0)
        captured = ''.join(lines[:line]) + lines[line][:column]
        self.assertEqual(captured, alias)
        self.assertEqual(rust_type_alias_item_end(lines, 0), line + 1)

    def test_actual_private_fn_send_sync_fragment_is_complete(self):
        self.assert_span(ACTUAL)

    def test_arrows_lifetimes_hrtb_and_tuple_nesting(self):
        self.assert_span("pub type Callback<'a> = dyn for<'b> Fn(&'b str, [u8; 4]) -> (&'a str, Box<dyn Any>)\n + Send + Sync;")

    def test_const_blocks_arrays_strings_char_and_nested_comments(self):
        self.assert_span('type Value = Outer<{\n const N: usize = [1, 2, 3].len();\n let s = "\\\"; }";\n let c = \'\\u{003b}\';\n /* outer ; { /* inner ; } */ still ; */\n N\n}, [u8; 7]>\n + Send;')

    def test_multiline_raw_byte_c_strings_do_not_supply_terminators(self):
        for literal in ['r###"\n ; { \"## not end\n"###', 'br##"\n; }\n"##', 'cr#"\n; {\n"#', '"escaped \\\n; }"']:
            with self.subTest(literal=literal):
                self.assert_span('type Value = Const<{ let _ = ' + literal + '; 2 }>\n + Send;')

    def test_line_comment_semicolon_and_brace_are_not_code(self):
        self.assert_span('type A = dyn Fn() // ; }\n -> i32 /* ; */\n + Send;')

    def test_adjacent_same_line_items_have_exact_exclusive_spans(self):
        text = 'type First = fn() -> [u8; 2]; type Second = (); pub struct Owner;\n'
        lines = [text]
        end, column = rust_semicolon_item_span(lines, 0)
        self.assertEqual(text[:column], 'type First = fn() -> [u8; 2];')
        _, second = rust_semicolon_item_span(lines, end, column)
        self.assertEqual(text[column:second], ' type Second = ();')
        normalized = rust_semicolon_assembly_lines(text)
        self.assertEqual(normalized, ['type First = fn() -> [u8; 2];\n', 'type Second = ();\n', 'pub struct Owner;\n'])
        self.assertEqual(rust_type_alias_line_extents(normalized), {0: (1, 'First'), 1: (2, 'Second')})

    def test_incomplete_item_fails_without_consuming_adjacent_declaration(self):
        for source in ['type Lost = dyn Fn() -> ()\n + Send\n', 'type Lost = ()\npub struct Owner;\n']:
            with self.subTest(source=source), self.assertRaisesRegex(ValueError, 'unterminated'):
                rust_semicolon_item_span(source.splitlines(keepends=True), 0)

    def test_normalization_does_not_change_files_without_aliases_or_alias_literal_bytes(self):
        source = 'fn value() {\n let text = r#"\ntype NotAnAlias = ();\n"#;\n}\n'
        self.assertEqual(''.join(rust_semicolon_assembly_lines(source)), source)
        self.assertEqual(rust_type_alias_line_extents(source.splitlines(keepends=True)), {})

    def test_nested_alias_is_not_top_level_stripping_metadata(self):
        source = 'fn value() {\n type Inner = fn() -> ();\n}\n' + ACTUAL + '\n'
        extents = rust_type_alias_line_extents(source.splitlines(keepends=True))
        self.assertEqual(list(extents.values()), [(6, 'JavaNumberErasedProjector')])

    def strip(self, source, shared):
        script = (SCRIPTS / 'translate-focused-package.sh').read_text()
        start = script.index('strip_shared_support_items() {')
        function = script[start:script.index('\nstrip_source_type_facade_stubs()', start)]
        with tempfile.TemporaryDirectory(prefix='alias-strip-', dir=os.environ.get('TMPDIR')) as directory:
            root = Path(directory)
            target = root / '00001_Owner.rs'
            target.write_text(source)
            owned = root / 'shared.tsv'
            owned.write_text(shared)
            harness = root / 'strip.sh'
            harness.write_text('set -eu\n' + function + '\nstrip_shared_support_items "$1" "$2" "$3"\n')
            result = subprocess.run(['bash', str(harness), str(target), str(owned), str(SCRIPTS)], text=True, capture_output=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            return target.read_text()

    def test_incomplete_alias_stops_real_stripper_even_when_called_in_and_list(self):
        script = (SCRIPTS / 'translate-focused-package.sh').read_text()
        start = script.index('strip_shared_support_items() {')
        function = script[start:script.index('\nstrip_source_type_facade_stubs()', start)]
        with tempfile.TemporaryDirectory(prefix='alias-fail-') as directory:
            root = Path(directory)
            target = root / '00001_Owner.rs'
            original = b'type Lost = dyn Fn()\n + Send\npub struct Owner;\n'
            target.write_bytes(original)
            types = root / 'shared.tsv'
            types.write_text('Shared\n')
            harness = root / 'strip.sh'
            harness.write_text('set -eu\n' + function + '\nif strip_shared_support_items "$1" "$2" "$3"; then exit 99; else exit 7; fi\n')
            result = subprocess.run(['bash', str(harness), str(target), str(types), str(SCRIPTS)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 7, result.stderr)
            self.assertIn('unterminated', result.stderr)
            self.assertEqual(target.read_bytes(), original)

    def test_real_stripper_keeps_full_private_alias_and_following_owner(self):
        source = ACTUAL + '\n#[derive(Clone)]\nenum State { Ready }\npub struct Owner;\n'
        stripped = self.strip(source, 'Shared\n')
        self.assertIn(ACTUAL, stripped)
        self.assertIn('enum State { Ready }', stripped)
        self.assertIn('pub struct Owner;', stripped)

    def test_real_stripper_removes_whole_shared_alias_preserves_same_line_next_item(self):
        source = ACTUAL + ' pub struct Owner;\n'
        stripped = self.strip(source, 'JavaNumberErasedProjector\n')
        self.assertNotIn('JavaNumberErasedProjector', stripped)
        self.assertNotIn('marker::Send', stripped)
        self.assertNotIn('marker::Sync', stripped)
        self.assertEqual(stripped, 'pub struct Owner;\n')

    def test_real_stripper_preserves_literal_comment_brace_alias_and_attributes(self):
        alias = 'type Local = Outer<{ /* ; } */ let text = r#"\n ; {{{\n"#; [1; 3].len() }>\n + Send;'
        self.assertIn(alias, self.strip(alias + '\n#[derive(Clone)]\npub struct Owner;\n', 'Shared\n'))

    def test_all_inline_and_merger_item_end_consumers_capture_complete_alias(self):
        script = (SCRIPTS / 'translate-focused-package.sh').read_text()
        functions = re.findall(r'^def item_end\([^\n]*\n(?:(?:[ \t]+[^\n]*|[ \t]*)\n)*', script, flags=re.M)
        self.assertEqual(len(functions), 4)
        lines = (ACTUAL + '\nstruct Adjacent;\n').splitlines(keepends=True)
        for source in functions:
            namespace = {'rust_type_alias_item_end': rust_type_alias_item_end, 'lines': lines}
            exec(compile(ast.parse(source), '<inline-item-end>', 'exec'), namespace)
            function = namespace['item_end']
            self.assertEqual(function(lines, 0) if function.__code__.co_argcount == 2 else function(0), 3)
        spec = importlib.util.spec_from_file_location('alias_merger_probe', SCRIPTS / 'merge-shared-support-facades.py')
        merger = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(merger)
        self.assertEqual(merger.item_end(lines, 0), 3)

    def test_unicode_before_semicolon_and_same_line_successor_uses_python_coordinates(self):
        alias = 'type Local = Outer<{ let text = r#"κ; ☃ 中文 {"#; 3 }> + Send;'
        source = alias + ' pub struct Owner;\n'
        normalized = rust_semicolon_assembly_lines(source)
        self.assertEqual(normalized[0].rstrip('\n').encode('utf-8'), alias.encode('utf-8'))
        self.assertEqual(normalized[1], 'pub struct Owner;\n')
        stripped = self.strip(source, 'Shared\n')
        self.assertIn(alias.encode('utf-8'), stripped.encode('utf-8'))
        self.assertIn('pub struct Owner;', stripped)

    def test_merger_alias_catalog_ignores_alias_looking_text_inside_raw_literals(self):
        spec = importlib.util.spec_from_file_location('alias_literal_catalog_probe', SCRIPTS / 'merge-shared-support-facades.py')
        merger = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(merger)
        source = 'static MESSAGE: &str = r#"\ntype Fake = dyn Fn();\n"#;\n' + ACTUAL + '\n'
        self.assertEqual([match.group(1) for match in merger.alias_matches_from_text(source)], ['JavaNumberErasedProjector'])
        items = merger.parse_shared_items_from_text(source, {'Fake', 'JavaNumberErasedProjector'})
        self.assertEqual([item['name'] for item in items], ['JavaNumberErasedProjector'])

    def test_merger_catalogs_and_duplicate_removal_use_whole_aliases(self):
        spec = importlib.util.spec_from_file_location('whole_alias_catalog_probe', SCRIPTS / 'merge-shared-support-facades.py')
        merger = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(merger)
        items = merger.parse_shared_items_from_text(ACTUAL + '\nstruct Adjacent;\n', {'JavaNumberErasedProjector'})
        self.assertEqual(len(items), 1)
        self.assertEqual(items[0]['text'].rstrip('\n'), ACTUAL)
        self.assertEqual(items[0]['end'], 3)
        with tempfile.TemporaryDirectory(prefix='alias-catalog-') as directory:
            target = Path(directory) / 'Owner.rs'
            target.write_text(ACTUAL + '\n' + ACTUAL + '\npub struct Owner;\n')
            merger.remove_duplicate_top_level_aliases(target)
            self.assertEqual(target.read_text(), ACTUAL + '\npub struct Owner;\n')

    def test_real_merger_promotes_private_multiline_alias_dependency_atomically(self):
        with tempfile.TemporaryDirectory(prefix='alias-merge-') as directory:
            root = Path(directory)
            generated = root / 'generated'
            generated.mkdir()
            module = generated / 'Owner.rs'
            module.write_text(ACTUAL + '\npub struct Shared { pub handler: std::sync::Arc<JavaNumberErasedProjector> }\npub struct Owner;\n')
            shared = root / 'shared.rs'
            shared.write_text('')
            types = root / 'types.tsv'
            types.write_text('Shared\n')
            result = subprocess.run(['python3', str(SCRIPTS / 'merge-shared-support-facades.py'), '--generated-dir', str(generated), '--shared-support', str(shared), '--shared-types', str(types), '--conflicts', str(root / 'conflicts.tsv')], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn(ACTUAL, shared.read_text())
            self.assertNotIn('type JavaNumberErasedProjector', module.read_text())
            self.assertIn('pub struct Owner;', module.read_text())

    def test_cleanup_without_owned_markers_or_duplicate_items_is_byte_exact(self):
        source = (ACTUAL + ' pub struct Owner;\n').encode('utf-8')
        with tempfile.TemporaryDirectory(prefix='alias-unchanged-') as directory:
            target = Path(directory) / 'Owner.rs'
            target.write_bytes(source)
            result = subprocess.run(['python3', str(SCRIPTS / 'merge-shared-support-facades.py'), '--cleanup-module', str(target)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(target.read_bytes(), source)

    def test_macro_parenthesis_bracket_and_nested_token_aliases_stay_unclassified(self):
        for opening, closing in [('(', ')'), ('[', ']')]:
            for inner in ['type Inner = u8;', 'type Inner = unknown_tokens']:
                with self.subTest(opening=opening, inner=inner):
                    prefix = 'macro_rules! ignore { ($($t:tt)*) => {} }\nignore!' + opening + '\n ' + inner + '\n' + closing + ';\n'
                    source = prefix + ACTUAL + '\npub struct Owner;\n'
                    normalized = rust_semicolon_assembly_lines(source)
                    self.assertEqual(''.join(normalized), source)
                    extents = rust_type_alias_line_extents(normalized)
                    self.assertEqual([value[1] for value in extents.values()], ['JavaNumberErasedProjector'])
                    spec = importlib.util.spec_from_file_location('macro_alias_probe', SCRIPTS / 'merge-shared-support-facades.py')
                    merger = importlib.util.module_from_spec(spec)
                    spec.loader.exec_module(merger)
                    items = merger.parse_shared_items_from_text(source, {'Inner', 'JavaNumberErasedProjector'})
                    self.assertEqual([item['name'] for item in items], ['JavaNumberErasedProjector'])
        nested = 'ignore!( [ { type Braced = unknown } ] (\n type Paren = unknown_tokens\n));\n' + ACTUAL + '\n'
        self.assertEqual(''.join(rust_semicolon_assembly_lines(nested)), nested)
        self.assertEqual([value[1] for value in rust_type_alias_line_extents(nested.splitlines(keepends=True)).values()], ['JavaNumberErasedProjector'])

    def test_stripper_has_no_text_only_type_fallback_for_macro_token_alias(self):
        # Top-level metadata excludes this zero-indentation token-tree input.
        # The legacy prelude policy may remove the macro, but must never mint
        # a standalone private type item from its raw token text.
        source = 'ignore!(\ntype Inner = unknown_tokens\n);\n' + ACTUAL + '\npub struct Owner;\n'
        stripped = self.strip(source, 'Shared\n')
        self.assertNotIn('type Inner', stripped)
        self.assertIn(ACTUAL, stripped)
        self.assertIn('pub struct Owner;', stripped)

    def test_same_line_alias_work_is_linear_by_counted_mask_and_coordinate_characters(self):
        measurements = []
        original_mask = rust_items._rust_code_mask_line
        original_masks = rust_items.rust_code_mask_lines
        for count in [20, 40, 80, 160]:
            source = ' '.join(f'type A{index} = fn() -> [u8; 3];' for index in range(count)) + '\n'
            work = {'mask': 0, 'coordinates': 0}
            class CountedMask(str):
                def __getitem__(self, key):
                    value = super().__getitem__(key)
                    work['coordinates'] += len(value) if isinstance(key, slice) else 1
                    return value
            def counted_mask(line, state):
                work['mask'] += len(line)
                return original_mask(line, state)
            def counted_masks(lines):
                for masked in original_masks(lines):
                    yield CountedMask(masked)
            with mock.patch.object(rust_items, '_rust_code_mask_line', side_effect=counted_mask), mock.patch.object(rust_items, 'rust_code_mask_lines', side_effect=counted_masks):
                normalized = rust_semicolon_assembly_lines(source)
                extents = rust_type_alias_line_extents(normalized)
            self.assertEqual(len(extents), count)
            self.assertLessEqual(work['mask'], 3 * len(source))
            self.assertLessEqual(work['coordinates'], 4 * len(source))
            measurements.append((len(source), work['mask'], work['coordinates']))
        for previous, current in zip(measurements, measurements[1:]):
            self.assertLess(current[1], previous[1] * 2.2)
            self.assertLess(current[2], previous[2] * 2.2)

    def test_trailing_comment_catalog_keeps_comments_but_parses_only_declaration(self):
        spec = importlib.util.spec_from_file_location('comment_alias_probe', SCRIPTS / 'merge-shared-support-facades.py')
        merger = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(merger)
        for comment in [' // keep κ; {', ' /* keep ; { /* nested ; */ } */']:
            with self.subTest(comment=comment):
                source = ACTUAL + comment + '\nstruct Adjacent;\n'
                matches = merger.alias_matches_from_text(source)
                self.assertEqual(len(matches), 1)
                self.assertEqual(matches[0].group(1), 'JavaNumberErasedProjector')
                self.assertNotIn(comment, matches[0].group(2))
                self.assertEqual(matches[0].group(0), ACTUAL + comment + '\n')
                items = merger.parse_shared_items_from_text(source, {'JavaNumberErasedProjector'})
                self.assertEqual(items[0]['text'].encode('utf-8'), (ACTUAL + comment + '\n').encode('utf-8'))
        # A continuing trailing block comment cannot be hoisted by moving its
        # opening physical line alone; this old unsupported boundary stays closed.
        continuing = ACTUAL + ' /* starts\n ends */\nstruct Adjacent;\n'
        self.assertEqual(merger.alias_matches_from_text(continuing), [])

    def test_existing_brace_counts_keep_raw_string_and_nested_comment_contract(self):
        lines = ['fn f() {\n', 'let s = br##"\n', '{{ ; }\n', '"##;\n', '/* { /* } */ } */\n', '}\n']
        self.assertEqual(list(rust_structural_brace_lines(lines)), [(1, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 1)])


def _legacy_advance_delimiters(masked, depths, start=0):
    closing = {")": "(", "]": "[", "}": "{"}
    for column in range(start, len(masked)):
        ch = masked[column]
        if ch in depths:
            depths[ch] += 1
        elif ch in closing:
            depths[closing[ch]] -= 1


class DelimiterBalanceOptimizationTests(unittest.TestCase):
    def assert_legacy_equal(self, text, initial, start, standard=True):
        actual, legacy = dict(initial), dict(initial)
        failures = []
        selected = (rust_items._rust_advance_standard_delimiters if standard
                    else rust_items._rust_advance_delimiters)
        for advance, depths in [(selected, actual),
                                (_legacy_advance_delimiters, legacy)]:
            try:
                value = advance(text, depths, start)
                failures.append((None, value))
            except Exception as error:
                failures.append((type(error), None))
        self.assertEqual(actual, legacy, (text, initial, start))
        self.assertEqual(failures, failures[:1] * 2, (text, initial, start))

    def test_balance_fast_path_matches_legacy_all_offsets_and_intermediate_negatives(self):
        import random
        randomizer = random.Random(331)
        texts = ["", ")(", "][", "}{", ")]}([{", "type A=fn()->();type B=();",
                 "λ🦀([{]})", " " * 4096, "([{ " * 200 + "]})" * 200]
        texts += ["".join(randomizer.choice("()[]{} xyzλ🦀;\n")
                          for _ in range(randomizer.randrange(40))) for _ in range(200)]
        for text in texts:
            for initial in [{"(":0,"[":0,"{":0}, {"(":3,"[":-2,"{":1}]:
                for start in range(len(text) + 2):
                    self.assert_legacy_equal(text, initial, start)

    def test_unusual_values_offsets_and_keys_preserve_legacy_fallback(self):
        class StrSubclass(str):
            def count(self, *args):
                raise AssertionError("subclass must not enter count fast path")
        for text in ["()[]{}", StrSubclass("()[]{}")]:
            for initial in [{"(":True,"[":False,"{":0}, {"(":0}, {"x":0},
                            {"(":0,"[":0,"{":0,")":0}]:
                for start in [-20, -1, False, True, 0, 2, 30]:
                    self.assert_legacy_equal(text, initial, start, standard=False)
        class TrackedDict(dict):
            def __setitem__(self, key, value):
                self.writes.append((key, value))
                super().__setitem__(key, value)
        for advance in [rust_items._rust_advance_delimiters, _legacy_advance_delimiters]:
            depths=TrackedDict({"(":0,"[":0,"{":0});depths.writes=[]
            advance(")([{}])",depths)
            if advance is rust_items._rust_advance_delimiters:
                actual_writes=depths.writes
            else:
                self.assertEqual(actual_writes,depths.writes)

    def test_advance_consumes_masked_cross_line_literals_and_comments(self):
        lines = ['fn f(){\n', 'let raw=r##"([{;\n', '})]"##; /* outer { /* ] */ } */\n',
                 "let ch='}'; // ] )\n", 'const C:[i32;2]=[1,2];}\n']
        masks=list(rust_items.rust_code_mask_lines(lines))
        actual,legacy={"(":0,"[":0,"{":0},{"(":0,"[":0,"{":0}
        for masked in masks:
            rust_items._rust_advance_standard_delimiters(masked,actual)
            _legacy_advance_delimiters(masked,legacy)
            self.assertEqual(actual,legacy)
        self.assertEqual(actual,{"(":0,"[":0,"{":0})

    def test_cached_delta_is_incoming_depth_independent_and_offset_sensitive(self):
        rust_items._rust_masked_delimiter_delta.cache_clear()
        text="([{  ]}) ["
        for initial in [{"(":0,"[":0,"{":0},{"(":4,"[":7,"{":-3}]:
            self.assert_legacy_equal(text,initial,0)
        self.assertEqual(rust_items._rust_masked_delimiter_delta.cache_info().misses,1)
        self.assertEqual(rust_items._rust_masked_delimiter_delta.cache_info().hits,1)
        self.assert_legacy_equal(text,{"(":0,"[":0,"{":0},3)
        self.assertEqual(rust_items._rust_masked_delimiter_delta.cache_info().misses,2)

    def test_internal_standard_calls_receive_only_parser_minted_preconditions(self):
        original=rust_items._rust_advance_standard_delimiters
        seen=[]
        def checked(masked,depths,start=0):
            self.assertIs(type(masked),str)
            self.assertIs(type(depths),dict)
            self.assertEqual(set(depths),{"(","[","{"})
            self.assertTrue(all(type(value)is int for value in depths.values()))
            self.assertIs(type(start),int)
            self.assertGreaterEqual(start,0)
            seen.append(start)
            return original(masked,depths,start)
        text='macro_rules! m { () => {[type Fake=();]} }\n'+ACTUAL+' type Next=();\nstruct Real;\n'
        with mock.patch.object(rust_items,'_rust_advance_standard_delimiters',side_effect=checked):
            lines=rust_semicolon_assembly_lines(text)
            spans=rust_type_alias_line_extents(lines)
        self.assertGreaterEqual(len(seen),4)
        self.assertEqual({name for _,name in spans.values()},
                         {"JavaNumberErasedProjector","Next"})

    def test_repeated_support_line_cost_is_one_delta_computation_not_character_loops(self):
        rust_items._rust_masked_delimiter_delta.cache_clear()
        line=" " * 16384 + "[{(x)}]"
        for count in range(300):
            depths={"(":count,"[":0,"{":-count}
            rust_items._rust_advance_standard_delimiters(line,depths)
            self.assertEqual(depths,{"(":count,"[":0,"{":-count})
        self.assertEqual(rust_items._rust_masked_delimiter_delta.cache_info().misses,1)
        self.assertEqual(rust_items._rust_masked_delimiter_delta.cache_info().hits,299)


if __name__ == '__main__':
    unittest.main()
