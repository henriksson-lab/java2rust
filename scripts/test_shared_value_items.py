#!/usr/bin/env python3
"""Shared runtime values retain complete Rust initializers during assembly."""
import hashlib
import importlib.util
from pathlib import Path
import re
import unittest

SCRIPTS = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location(
    'shared_value_items', SCRIPTS / 'merge-shared-support-facades.py')
items = importlib.util.module_from_spec(spec)
spec.loader.exec_module(items)


class SharedValueItemsTests(unittest.TestCase):
    def test_native_identifier_bitmap_survives_actual_shared_value_extraction(self):
        source = (SCRIPTS.parent / 'src/java_text.rs').read_text()
        selected = [item for item in items.parse_top_level_values_from_text(source)
                    if item['name'] == 'JAVA19_IDENTIFIER_PART_CHAR_BITS']
        self.assertEqual(len(selected), 1)
        text = selected[0]['text']
        self.assertTrue(text.rstrip().endswith('];'))
        payload = bytes(int(value, 16) for value in re.findall(r'0x([0-9a-f]{2})\b', text))
        oracle = (SCRIPTS.parent / 'runtime/java-character/data/jdk19-identifier-part-char.bin').read_bytes()
        self.assertEqual(payload, oracle)
        self.assertEqual(hashlib.sha256(payload).hexdigest(),
                         '4139375572c911fc60e56a047ae250dfa8540c30494730a7133f5c479e491fe4')

    def test_nested_semicolons_and_literal_trivia_do_not_end_shared_values(self):
        source = '''const ARRAY: [u8; 3] = [
    1, 2, 3,
];
static REPEAT: [[u8; 2]; 3] = [
    [1; 2]; 3
];
const TEXT: &str = r##";
unbalanced [ { ( ;
"##;
const BLOCK: usize = {
    /* outer ; [ /* nested ; } */ ] */
    let values = [3; 2];
    values[0]
};
pub fn after() -> usize { BLOCK }
'''
        selected = items.parse_top_level_values_from_text(source)
        self.assertEqual([item['name'] for item in selected],
                         ['ARRAY', 'REPEAT', 'TEXT', 'BLOCK'])
        boundaries = [source.index('const ARRAY'), source.index('static REPEAT'),
                      source.index('const TEXT'), source.index('const BLOCK'), source.index('pub fn after')]
        self.assertEqual([item['text'] for item in selected],
                         [source[start:end] for start, end in zip(boundaries, boundaries[1:])])


if __name__ == '__main__':
    unittest.main()
