#!/usr/bin/env python3
"""Compare fixed Ranking/RNG/Codec/Text callers against an authenticated corpus.

Diagnostic selected behavior only: no declaration/body admission or whole API claim.
"""
import argparse
import difflib
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys


def sha(path):
    digest = hashlib.sha256()
    with Path(path).open('rb') as stream:
        for part in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(part)
    return digest.hexdigest()


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def tree(root):
    rows = {}
    for folder, dirs, files in os.walk(root, followlinks=False):
        for name in dirs + files:
            require(not (Path(folder) / name).is_symlink(), 'Guarded symlink')
        for name in files:
            path = Path(folder) / name
            require(path.is_file(), 'Guarded nonregular file')
            rows[path.relative_to(root).as_posix()] = sha(path)
    return rows


PROBES = {
    'matrix': ('RankingOracle', 'ranking_oracle.rs', 'RANKING207'),
    'functional': ('RankingFunctionalBoundaryOracle', 'ranking_functional_boundary.rs', 'RANKING_FUNCTIONAL'),
    'random': ('RankingRandomBoundaryOracle', 'ranking_random_boundary.rs', 'RANKING_RANDOM'),
    'boundary': ('RankingBoundary', 'ranking_boundary.rs', 'RANKING_BOUNDARY'),
    'reentry': ('RankingReentry', 'ranking_reentry.rs', 'RANKING_REENTRY'),
    'rng-scalar': ('ClientApiScalarOracle', 'client_api_scalar.rs', 'RNG_CLIENT_API_SCALAR'),
    'rng-stream': ('org.apache.commons.rng.ClientApiStreamOracle', 'client_api_stream.rs', 'RNG_CLIENT_API_STREAM'),
    'rng-provider': ('ClientApiProviderOracle', 'client_api_provider.rs', 'RNG_CLIENT_API_PROVIDER'),
    'text-levenshtein': ('CommonsTextLevenshteinOracle', 'commons_text_levenshtein.rs', 'TEXT_LEVENSHTEIN2293'),
    'text-diff': ('CommonsTextDiffOracle', 'commons_text_diff.rs', 'TEXT_DIFF337'),
    'codec-binary': ('org.apache.commons.codec.binary.CodecBinaryOracle', 'codec_binary.rs', 'CODEC_BINARY6633'),
    'io-charset': ('acceptance.IoCharsetOracle', 'io_charset.rs', 'IO_CHARSET9'),
    'lang-fluent-bit-set': ('acceptance.LangFluentBitSetOracle', 'lang_fluent_bit_set.rs', 'LANG_FLUENT_BIT_SET19'),
    'codec-crc': ('CodecCrcOracle', 'codec_crc.rs', 'CODEC_CRC326'),
    'lang-mutable-object': ('acceptance.LangMutableObjectOracle', 'lang_mutable_object.rs', 'LANG_MUTABLE_OBJECT10'),
    'text-double-format': ('acceptance.TextDoubleFormatOracle', 'text_double_format.rs', 'TEXT_DOUBLE_FORMAT16'),
    'codec-hex': ('org.apache.commons.codec.binary.CodecHexOracle', 'codec_hex.rs', 'CODEC_HEX15935'),
    'codec-hex-successful-charset': (
        'CodecHexSuccessfulCharsetOracle', 'codec_hex_successful_charset.rs', 'CODEC_HEX_SUCCESSFUL_CHARSET3',
    ),
    'codec-hex-throwing-charset': (
        'CodecHexKnownCharsetOracle', 'codec_hex_known_charset.rs', 'CODEC_HEX_THROWING_CHARSET7',
    ),
}

CODEC_CRC_SOURCES = {
    'src/main/java/org/apache/commons/codec/digest/' + name + '.java'
    for name in ('PureJavaCrc32', 'PureJavaCrc32C', 'package-info')
}
CODEC_CRC_CALLERS = {
    'CodecCrcOracle.java': 'dde490c817a98a6ec2778933e6d79e083a9ae038c188ae88dce4ae2924bc03c8',
    'codec_crc.rs': '79ffbfc0b6afabb454dace3741b9026b0b85d309edc9e2a27e922bf5f52bf8b7',
}
CODEC_CRC_OUTPUT_SHA256 = '426c7db8ebd1a2847683b856f2189c04ddf9d1153751dd5a537bee31e07f8aea'

IO_CHARSET_SOURCES = {
    'src/main/java/org/apache/commons/io/charset/' + name + '.java'
    for name in ('CharsetDecoders', 'CharsetEncoders', 'package-info')
}
IO_CHARSET_CALLERS = {
    'IoCharsetOracle.java': 'eac55e8b60fe6072fa213efb50a528409b4d91543c08d95e8ff9609f157958b1',
    'io_charset.rs': '7e7fb4d9af349310db1a8f21dc7223a70f28d90339921507b1712e521a3b51a0',
}
IO_CHARSET_OUTPUT_SHA256 = 'bceb2ed102bcd8079eb1508acbe4be16861b424a63a04a9425db21ccd355d4ac'

LANG_FLUENT_BIT_SET_SOURCES = {
    'src/main/java/org/apache/commons/lang3/util/' + name + '.java'
    for name in ('FluentBitSet', 'package-info')
}
LANG_FLUENT_BIT_SET_CALLERS = {
    'LangFluentBitSetOracle.java': 'aa4ef7ef57943f3404363e71e5e48f371b085c3ae06315a44905ac764475e8fa',
    'lang_fluent_bit_set.rs': 'eaa7731b546851fba9cc1113e62d3dd9e46fd151e4c5127358305ecafeda83f1',
}
LANG_FLUENT_BIT_SET_OUTPUT_SHA256 = '640a3a39aa9b25440b7ce6d3246ca044712b7f524be38af00eacd351cb92c555'

TEXT_LEVENSHTEIN_SOURCES = {
    'src/main/java/org/apache/commons/text/similarity/' + name + '.java'
    for name in ('EditDistance', 'LevenshteinDetailedDistance', 'LevenshteinDistance',
                 'LevenshteinResults', 'SimilarityScore', 'package-info')
}
TEXT_LEVENSHTEIN_CALLERS = {
    'CommonsTextLevenshteinOracle.java': '479aab6f2d10c7122faaf045c8086741c2adbaa160e6a233536ca5b6d5bd6263',
    'commons_text_levenshtein.rs': '94720aa22073c363712f43b120345f9aa6e270024332d25539c324dacfa73562',
}
TEXT_LEVENSHTEIN_OUTPUT_SHA256 = 'd69b7d587b9bfc1495aeaa4b92730f82bce8995ad06e7b1152b2aeb56b9d47c0'

TEXT_DIFF_SOURCES = {
    'src/main/java/org/apache/commons/text/diff/' + name + '.java'
    for name in ('CommandVisitor', 'DeleteCommand', 'EditCommand', 'EditScript', 'InsertCommand',
                 'KeepCommand', 'ReplacementsFinder', 'ReplacementsHandler', 'StringsComparator', 'package-info')
}
TEXT_DIFF_CALLERS = {
    'CommonsTextDiffOracle.java': '2e8211fa29c208b2025c65f59bf69c009c363b421f7110286f1597cb4a38e20e',
    'commons_text_diff.rs': 'be3c032459b52cfdfb1dccba43840f3c0cf8e623d771fc6aaec3f0be77aa0f6c',
}
TEXT_DIFF_OUTPUT_SHA256 = '3dfbcb817390e4258f08cfb33c5b3ab9d1bfb0cd36e504cef42fb46a8095d458'
COMMONS_TEXT_PROBES = {'text-levenshtein', 'text-diff'}

CODEC_BINARY_SOURCES = {
    'src/main/java/org/apache/commons/codec/' + name
    for name in ('BinaryDecoder.java', 'BinaryEncoder.java', 'Decoder.java', 'DecoderException.java',
                 'Encoder.java', 'EncoderException.java', 'package-info.java',
                 'binary/BinaryCodec.java', 'binary/package-info.java')
}
CODEC_HEX_SOURCES = (CODEC_BINARY_SOURCES - {
    'src/main/java/org/apache/commons/codec/binary/BinaryCodec.java',
}) | {
    'src/main/java/org/apache/commons/codec/CharEncoding.java',
    'src/main/java/org/apache/commons/codec/binary/Hex.java',
}
CODEC_HEX_OBSERVERS = {
    'CodecHexOracle.java': '77815c63ad311a132fdb8a6b19c2eabce39990d95b38a455d82833b960b2b068',
    'CodecHexSuccessfulCharsetOracle.java': '7feb6a54334edd5e5693b31b47dcf07c8831d72aabc2020c241878ca0ce755b8',
    'CodecHexKnownCharsetOracle.java': 'd5293a9d0177ac61c9f15b697066706e244003a03f50e1a312f14417d4870a07',
}
CODEC_HEX_CHARSET_OUTPUT = (
    b'delegate=true\n'
    b'source-coder-and-retained-array=true\n'
    b'null-factory-order=true\n'
)
CODEC_HEX_THROWING_CHARSET_OUTPUT = (
    b'identity=true\n'
    b'empty-decode=0,0\n'
    b'empty-encode=signal,1\n'
    b'byte-and-string-encode=signal,4\n'
    b'byte-decode=signal,1\n'
    b'buffer-decode=signal,2,2\n'
    b'buffer-encode=signal,5,1\n'
)
LANG_MUTABLE_OBJECT_SOURCES = {
    'src/main/java/org/apache/commons/lang3/mutable/' + name + '.java'
    for name in ('Mutable', 'MutableObject', 'package-info')
}
LANG_MUTABLE_OBJECT_CALLERS = {
    'LangMutableObjectOracle.java': '875e10d02e6d0a9c7d03934f18fbba3646ab9ad1eae459978b5cff5d5bc20519',
    'lang_mutable_object.rs': 'a95d14d941da26ed0cc844fbc3f32a365e596ccbbe7c992be19c5287cf4add15',
}
LANG_MUTABLE_OBJECT_OUTPUT_SHA256 = 'b2930e3b4c9be2841be06682f34e77c01a0654324ae464f8f237d6dc06ea2e2f'

TEXT_DOUBLE_FORMAT_SOURCES = {
    'src/main/java/org/apache/commons/text/numbers/' + name + '.java'
    for name in ('DoubleFormat', 'ParsedDecimal', 'package-info')
}
TEXT_DOUBLE_FORMAT_CALLERS = {
    'TextDoubleFormatOracle.java': '3be890dde93c28cd63d32a2826feaef53c00679db6e4a73f071424c279225f89',
    'text_double_format.rs': '7f3940847b69395a9324707cdab1554b234cdfe6e0aefbedfc693c81afe3ce3f',
}
TEXT_DOUBLE_FORMAT_OUTPUT_SHA256 = 'ee18958c19772c84abdbf997cb25538c568e6ba991bd57f061382936aba2a4a2'

CODEC_HEX_PROBES = {'codec-hex', 'codec-hex-successful-charset', 'codec-hex-throwing-charset'}
CODEC_HEX_OBSERVER_COUNTS = {
    'CodecHexOracle.java': {'field': 1, 'method': 38, 'type': 2},
    'CodecHexSuccessfulCharsetOracle.java': {'constructor': 4, 'field': 12, 'method': 11, 'type': 5},
    'CodecHexKnownCharsetOracle.java': {'constructor': 1, 'field': 3, 'method': 5, 'type': 2},
}


def probe_inputs(repo, base, baseline, probe):
    require(probe in PROBES, 'Unknown Ranking probe')
    name, rust_name, label = PROBES[probe]
    rng = probe in ('rng-scalar', 'rng-stream', 'rng-provider')
    hex_probe = probe in CODEC_HEX_PROBES
    crc = probe == 'codec-crc'
    charset = probe == 'io-charset'
    bit_set = probe == 'lang-fluent-bit-set'
    codec = hex_probe or crc or probe == 'codec-binary'
    levenshtein = probe == 'text-levenshtein'
    diff = probe == 'text-diff'
    small_closure = probe in {'lang-mutable-object', 'text-double-format'}
    if codec or charset or small_closure or bit_set or probe in COMMONS_TEXT_PROBES:
        directory = repo / 'scripts/corpus-observers'
    else:
        directory = repo / ('tests/corpus/rng/client-api-acceptance' if rng else
                            'tests/corpus/statistics/ranking-acceptance')
    java_source, rust_source = directory / (name.rsplit('.', 1)[-1] + '.java'), directory / rust_name
    production_count = 2 if bit_set else 3 if crc or charset or small_closure else (6 if levenshtein else (10 if hex_probe or diff else (9 if codec else (8 if rng else 5))))
    require(len(baseline['sources']) == production_count and not baseline['resources'], 'Exact production closure required')
    if probe == 'codec-binary':
        require(set(baseline['sources']) == CODEC_BINARY_SOURCES, 'Exact nine-file BinaryCodec source selection required')
    elif crc:
        require(set(baseline['sources']) == CODEC_CRC_SOURCES, 'Exact three-file CRC source selection required')
        for caller in (java_source, rust_source):
            require(sha(caller) == CODEC_CRC_CALLERS[caller.name], 'Fixed CRC caller bytes differ')
    elif bit_set:
        require(set(baseline['sources']) == LANG_FLUENT_BIT_SET_SOURCES, 'Exact two-file FluentBitSet source selection required')
        for caller in (java_source, rust_source):
            require(sha(caller) == LANG_FLUENT_BIT_SET_CALLERS[caller.name], 'Fixed FluentBitSet caller bytes differ')
    elif charset:
        require(set(baseline['sources']) == IO_CHARSET_SOURCES, 'Exact three-file IO Charset source selection required')
        for caller in (java_source, rust_source):
            require(sha(caller) == IO_CHARSET_CALLERS[caller.name], 'Fixed IO Charset caller bytes differ')
    elif hex_probe:
        require(set(baseline['sources']) == CODEC_HEX_SOURCES, 'Exact ten-file Hex source selection required')
    elif levenshtein:
        require(set(baseline['sources']) == TEXT_LEVENSHTEIN_SOURCES, 'Exact six-file Levenshtein source selection required')
        for caller in (java_source, rust_source):
            require(sha(caller) == TEXT_LEVENSHTEIN_CALLERS[caller.name], 'Fixed Levenshtein caller bytes differ')
    elif diff:
        require(set(baseline['sources']) == TEXT_DIFF_SOURCES, 'Exact ten-file diff source selection required')
        for caller in (java_source, rust_source):
            require(sha(caller) == TEXT_DIFF_CALLERS[caller.name], 'Fixed diff caller bytes differ')
    elif probe == 'lang-mutable-object':
        require(set(baseline['sources']) == LANG_MUTABLE_OBJECT_SOURCES, 'Exact lang-mutable-object source selection required')
        for caller in (java_source, rust_source):
            require(sha(caller) == LANG_MUTABLE_OBJECT_CALLERS[caller.name], 'Fixed observer bytes differ')
    elif probe == 'text-double-format':
        require(set(baseline['sources']) == TEXT_DOUBLE_FORMAT_SOURCES, 'Exact text-double-format source selection required')
        for caller in (java_source, rust_source):
            require(sha(caller) == TEXT_DOUBLE_FORMAT_CALLERS[caller.name], 'Fixed observer bytes differ')
    extensions = baseline['extensions']
    if probe == 'matrix':
        require(not extensions, 'Matrix requires production-only output')
        input_count = 5
    else:
        relative = 'acceptance/' + java_source.name
        allowed = {relative}
        if hex_probe:
            allowed = {'acceptance/' + filename for filename in CODEC_HEX_OBSERVERS}
        require(relative in extensions and set(extensions) <= allowed, 'Selected observer extension required')
        for path, row in extensions.items():
            original = directory / Path(path).name
            staged = base / 'staged' / path
            digest = sha(original)
            if hex_probe:
                require(digest == CODEC_HEX_OBSERVERS[original.name], 'Fixed Hex observer bytes differ')
            original_input = Path(row['path'])
            if crc or charset or bit_set:
                # A guarded baseline may use a byte-exact observer copy
                # while the component source snapshot is frozen.
                caller_hashes = (CODEC_CRC_CALLERS if crc else IO_CHARSET_CALLERS if charset
                                 else LANG_FLUENT_BIT_SET_CALLERS)
                require(original_input.is_file() and not original_input.is_symlink()
                        and sha(original_input) == caller_hashes[original.name],
                        'Fixed baseline observer bytes differ')
            elif small_closure:
                caller_hashes = {'lang-mutable-object': LANG_MUTABLE_OBJECT_CALLERS, 'text-double-format': TEXT_DOUBLE_FORMAT_CALLERS}[probe]
                require(original_input.is_file() and not original_input.is_symlink()
                        and sha(original_input) == caller_hashes[original.name],
                        'Fixed baseline observer bytes differ')
            else:
                require(original_input.resolve() == original.resolve(), 'Observer original path differs')
            require(row['sha256'] == digest, 'Observer original hash differs')
            require(staged.is_file() and not staged.is_symlink() and sha(staged) == digest, 'Observer staged bytes differ')
        input_count = production_count + len(extensions)
    require(baseline['original_declarations']['input_count'] == input_count, 'Original declaration census missing')
    require(baseline['pipeline_summary']['files'] == str(input_count), 'Complete input/status census differs')
    expected_counts = ({'type': 8, 'field': 13, 'constructor': 12, 'method': 32} if hex_probe else
                       {'type': 7, 'field': 13, 'constructor': 8, 'method': 15} if codec else
                       {'type': 12, 'field': 15, 'constructor': 6, 'method': 85} if rng else
                       {'type': 6, 'field': 26, 'constructor': 9, 'method': 19})
    if bit_set:
        expected_counts = {'type': 1, 'field': 2, 'constructor': 3, 'method': 41}
    elif charset:
        expected_counts = {'type': 2, 'constructor': 2, 'method': 3}
    elif crc:
        expected_counts = {'type': 2, 'field': 12, 'constructor': 2, 'method': 9}
    elif levenshtein:
        expected_counts = {'type': 5, 'field': 8, 'constructor': 5, 'method': 20}
    elif diff:
        expected_counts = {'type': 10, 'field': 15, 'constructor': 8, 'method': 25}
    elif probe == 'lang-mutable-object':
        expected_counts = {'method': 7, 'type': 2, 'field': 2, 'constructor': 2}
    elif probe == 'text-double-format':
        expected_counts = {'method': 74, 'type': 9, 'field': 54, 'constructor': 8}
    require(baseline['original_declarations']['counts']['production'] == expected_counts,
            'Production declaration census differs')
    if hex_probe:
        expected_observers = {}
        for path in extensions:
            for kind, count in CODEC_HEX_OBSERVER_COUNTS[Path(path).name].items():
                expected_observers[kind] = expected_observers.get(kind, 0) + count
        require(baseline['original_declarations']['counts'].get('observer') == expected_observers,
                'Hex observer declaration census differs')
    elif bit_set:
        require(baseline['original_declarations']['counts'].get('observer')
                == {'type': 1, 'method': 5}, 'FluentBitSet observer declaration census differs')
    elif charset:
        require(baseline['original_declarations']['counts'].get('observer')
                == {'type': 1, 'method': 4}, 'IO Charset observer declaration census differs')
    elif crc:
        require(baseline['original_declarations']['counts'].get('observer')
                == {'type': 5, 'field': 9, 'method': 16}, 'CRC observer declaration census differs')
    elif levenshtein:
        require(baseline['original_declarations']['counts'].get('observer')
                == {'type': 2, 'field': 5, 'constructor': 1, 'method': 10},
                'Levenshtein observer declaration census differs')
    elif diff:
        require(baseline['original_declarations']['counts'].get('observer')
                == {'type': 6, 'field': 14, 'constructor': 3, 'method': 17},
                'Diff observer declaration census differs')
    elif probe != 'matrix':
        require(bool(baseline['original_declarations']['counts'].get('observer')), 'Observer declaration census missing')
    return name, java_source, rust_source, label


def probe_corpus(probe):
    require(probe in PROBES, 'Unknown Ranking probe')
    if probe == 'text-levenshtein':
        return 'commons-text-levenshtein-1.12.0', '2c2d0818b0540c59f055f5174db51d0574af46da'
    if probe == 'text-diff':
        return 'commons-text-diff-1.12.0', '2c2d0818b0540c59f055f5174db51d0574af46da'
    if probe == 'lang-fluent-bit-set':
        return 'commons-lang-fluent-bit-set-3.17.0', '29ccc7665f3bc5d84155a3092ab2209a053324e6'
    if probe == 'io-charset':
        return 'commons-io-charset-2.16.1', '290d72eda9152d1e11b79d48453908ff3f6b9897'
    if probe == 'codec-crc':
        return 'commons-codec-crc-1.17.1', '965109705c5236b05011e1c45f47d991abfa521e'
    if probe == 'lang-mutable-object':
        return 'commons-lang-mutable-object-3.17.0', '29ccc7665f3bc5d84155a3092ab2209a053324e6'
    if probe == 'text-double-format':
        return 'commons-text-double-format-1.12.0', '2c2d0818b0540c59f055f5174db51d0574af46da'
    if probe == 'codec-binary':
        return 'commons-codec-binary-1.17.1', '965109705c5236b05011e1c45f47d991abfa521e'
    if probe in CODEC_HEX_PROBES:
        return 'commons-codec-hex-1.17.1', '965109705c5236b05011e1c45f47d991abfa521e'
    if probe in ('rng-scalar', 'rng-stream', 'rng-provider'):
        return 'commons-rng-client-api-1.6', '618490cf3f072ddc327de90109fac04f404831cb'
    return 'commons-statistics-ranking-1.3', '2937eb2e711483d8ea9dc216af45c16fd0066b77'


def probe_launches(probe):
    """Fixed cases only; production entry arguments are never caller supplied."""
    require(probe in PROBES, 'Unknown Ranking probe')
    if probe == 'reentry':
        return (('primitive', ('primitive',)), ('ranking', ('ranking',)))
    return (('default', ()),)


def verify_case_outputs(outputs, probe):
    expected = dict(probe_launches(probe))
    require(set(outputs) == set(expected), 'Incomplete or extra Ranking launch cases')
    original, native = [], []
    for case, arguments in expected.items():
        row = outputs[case]
        require(tuple(row['arguments']) == arguments, 'Ranking launch arguments differ: ' + case)
        require(row['original'] == row['native'], 'Ranking case output differs: ' + case)
        require(row['original_stderr'] == row['native_stderr'], 'Ranking case stderr differs: ' + case)
        require(row['original_stderr'] == b'', 'Ranking case stderr must be empty: ' + case)
        if probe in {'codec-binary', 'codec-crc', 'io-charset', 'lang-fluent-bit-set', 'lang-mutable-object', 'text-double-format'} or probe in COMMONS_TEXT_PROBES or probe in CODEC_HEX_PROBES:
            verify_probe_output(row['original'], row['native'], probe)
        elif probe != 'matrix':
            require(row['original'] == b'0\n', 'Ranking case must report exactly zero: ' + case)
        original.append(row['original'])
        native.append(row['native'])
    return b''.join(original), b''.join(native)


def verify_probe_output(original, native, probe):
    require(probe in PROBES, 'Unknown Ranking probe')
    require(original == native, 'Exact Ranking output differs')
    if probe == 'matrix':
        require(len(original.splitlines()) == 207, 'Exact207 Ranking rows differ')
    elif probe == 'text-levenshtein':
        require(original.endswith(b'\n') and len(original.splitlines()) == 2293
                and hashlib.sha256(original).hexdigest() == TEXT_LEVENSHTEIN_OUTPUT_SHA256,
                'Exact independent 2293-row Levenshtein oracle differs')
    elif probe == 'text-diff':
        require(original.endswith(b'\n') and len(original.splitlines()) == 337
                and hashlib.sha256(original).hexdigest() == TEXT_DIFF_OUTPUT_SHA256,
                'Exact independent 337-row diff oracle differs')
    elif probe == 'lang-fluent-bit-set':
        require(original.endswith(b'\n') and len(original.splitlines()) == 19
                and hashlib.sha256(original).hexdigest() == LANG_FLUENT_BIT_SET_OUTPUT_SHA256,
                'Exact independent nineteen-row FluentBitSet oracle differs')
    elif probe == 'io-charset':
        require(original.endswith(b'\n') and len(original.splitlines()) == 9
                and hashlib.sha256(original).hexdigest() == IO_CHARSET_OUTPUT_SHA256,
                'Exact independent nine-row IO Charset oracle differs')
    elif probe == 'codec-crc':
        require(original.endswith(b'\n') and len(original.splitlines()) == 326
                and hashlib.sha256(original).hexdigest() == CODEC_CRC_OUTPUT_SHA256,
                'Exact independent 326-row CRC oracle differs')
    elif probe == 'codec-binary':
        require(original.endswith(b'\n') and len(original.splitlines()) == 6633,
                'Exactly6633 complete Codec observation rows required')
    elif probe == 'lang-mutable-object':
        require(original.endswith(b'\n') and len(original.splitlines()) == 10
                and hashlib.sha256(original).hexdigest() == LANG_MUTABLE_OBJECT_OUTPUT_SHA256,
                'Exact independent 10-row oracle differs')
    elif probe == 'text-double-format':
        require(original.endswith(b'\n') and len(original.splitlines()) == 16
                and hashlib.sha256(original).hexdigest() == TEXT_DOUBLE_FORMAT_OUTPUT_SHA256,
                'Exact independent 16-row oracle differs')
    elif probe == 'codec-hex':
        rows = original.splitlines()
        require(original.endswith(b'\n') and len(rows) == 15935,
                'Exactly15935 complete Hex observation rows required')
        require(all(label and separator and value
                    for label, separator, value in (row.partition(b'=') for row in rows)),
                'Hex observation rows require nonempty labels and values')
    elif probe == 'codec-hex-successful-charset':
        require(original == CODEC_HEX_CHARSET_OUTPUT, 'Exactly three reviewed custom Charset rows required')
    elif probe == 'codec-hex-throwing-charset':
        require(original == CODEC_HEX_THROWING_CHARSET_OUTPUT, 'Exactly seven reviewed throwing Charset rows required')
    else:
        expected = b'0\n' * len(probe_launches(probe))
        require(original == expected, 'Observer must report exactly one successful zero row per fixed case')
    return len(original.splitlines())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--baseline', type=Path, required=True)
    parser.add_argument('--component', type=Path, required=True, help='Exact normal producer checkpoint')
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument('--jdk-home', type=Path, required=True)
    parser.add_argument('--rust-tools', type=Path, required=True, help='Directory containing real Cargo/Rustc, not rustup proxies')
    parser.add_argument('--probe', choices=PROBES, default='matrix')
    parser.add_argument('--expected-cli-sha256', required=True)
    parser.add_argument('--expected-regular-sha256', required=True)
    args = parser.parse_args()
    repo, base, out = args.repo.resolve(), args.baseline.resolve(), args.out.absolute()
    sys.path.insert(0, str(repo / 'scripts'))
    from checkpoint_process import run_child
    from checkpoint_support import lifecycle_ok, source_paths, relative_rows, check_frozen_tree, producer_source_view, guard_producer_source_view
    baseline = json.loads((base / 'RESULT.json').read_text())
    require(baseline['status'] not in ('PREPARING', 'RUNNING') and baseline['final_guards_equal'] is True
            and baseline['all_started_children_reaped'] is True, 'Terminal guarded baseline required')
    corpus = baseline['corpus']
    expected_corpus, expected_pin = probe_corpus(args.probe)
    require(corpus['id'] == expected_corpus and corpus['commit'] == expected_pin, 'Wrong complete corpus pin')
    java_main, java_source, rust_source, probe_label = probe_inputs(repo, base, baseline, args.probe)
    require(baseline['pipeline_status_census_valid'] is True
            and baseline['pipeline_summary']['cargo_check'] == 'ok', 'Complete generated Rustcheck required')
    for key in ('translate_failed_files', 'parse_failures', 'cargo_check_errors', 'unsupported_statements',
                'unsupported_members', 'unsupported_expressions', 'stubbed_constants', 'invalid_pattern_files'):
        require(baseline['pipeline_summary'][key] == '0', 'Rejected generated packet: ' + key)
    require(not list((base / 'translation').rglob('diagnostic-output-selection.json')), 'Partial output forbidden')
    require(baseline.get('pipeline_summary_producer_matches_roles_cli') is True, 'Pipeline producer/CLI role mismatch')
    roles = baseline['producer_roles']
    require(all(re.fullmatch('[0-9a-f]{64}', x) for x in [args.expected_cli_sha256, args.expected_regular_sha256]), 'Explicit SHA256 required')
    require(roles['cli']['sha256'] == args.expected_cli_sha256
            and roles['regular-rlib']['sha256'] == args.expected_regular_sha256, 'Producer epoch mismatch')
    generated = Path(baseline['generated_evidence']['path'])
    expected_generated = baseline['generated_evidence']['files']
    require(generated.resolve() == (base / 'translation/generated-crate').resolve()
            and tree(generated) == expected_generated, 'Final generated manifest mismatch')
    require('java2rust-jvm' not in (generated / 'Cargo.toml').read_text()
            and not any('java2rust_jvm::' in p.read_text() for p in generated.rglob('*.rs')), 'JVM backend forbidden')
    # Copied independent oracle tests are retained inputs, not library code.
    # Keep the complete marker census and verify exclusion from native .d below.
    oracle_test_paths = {
        'java-runtime-java-text-case/runtime/java-text-case/tests/defaults_oracle.rs',
        'java-runtime-java-text-case/runtime/java-text-case/tests/locale_oracle.rs',
        'java-runtime-java-text-case/runtime/java-text-case/tests/oracle.rs',
    }
    process_pattern = re.compile(r'\b(?:std::process::Command|Command::new|JNIEnv|JavaVM|libjvm)\b')
    process_markers = []
    for path in generated.rglob('*.rs'):
        relative = path.relative_to(generated).as_posix()
        for number, line in enumerate(path.read_text().splitlines(), 1):
            for hit in process_pattern.finditer(line):
                process_markers.append(dict(path=relative, line=number, marker=hit.group(),
                    sha256=expected_generated[relative], source_role=(
                        'independent_java_oracle_test' if relative in oracle_test_paths else 'production_or_unknown')))
    require(all(row['source_role'] == 'independent_java_oracle_test' for row in process_markers),
            'Native source process/JNI marker outside exact declared oracle tests')
    jdk, tools = args.jdk_home.resolve(), args.rust_tools.resolve()
    require(re.search(r'^JAVA_VERSION="19(?:[.+-][^"]*)?"$', (jdk / 'release').read_text(), re.M), 'Explicit JDK19 required')
    guarded = dict(baseline['guarded_inputs_sha256'])
    for role in roles.values():
        guarded[role['path']] = role['sha256']
    for relative, row in {**baseline['sources'], **baseline['extensions']}.items():
        guarded[row['path']] = row['sha256']
        guarded[str(base / 'staged' / relative)] = row['sha256']
    guarded[baseline['original_declarations']['path']] = baseline['original_declarations']['sha256']
    for path in [base / 'RESULT.json', java_source, rust_source, Path(__file__),
                 jdk / 'bin/java', jdk / 'bin/javac', jdk / 'lib/modules', jdk / 'release',
                 tools / 'cargo', tools / 'rustc', Path('/usr/bin/readelf')]:
        guarded[str(path)] = sha(path)
    source = Path(baseline['producer_source'])
    component = args.component.resolve()
    component_result = json.loads((component / 'RESULT.json').read_text())
    require(component_result['status'].startswith('PASS_')
            and component_result['final_guards_equal'] is True
            and component_result['all_started_children_reaped'] is True, 'Guarded passing component required')
    component_roles = json.loads((component / 'ROLES.json').read_text())
    require(all(component_roles[key]['path'] == roles[key]['path'] and component_roles[key]['sha256'] == roles[key]['sha256']
                for key in ('cli', 'regular-rlib')), 'Component/baseline roles differ')
    proof = json.loads((component / 'DEP-INFO-PROOF.json').read_text())
    producer_view = producer_source_view(component, component_result, component_roles, proof)
    require(str(source) == producer_view['source'], 'Baseline/component producer source differs')
    if 'producer_source_view' in baseline:
        require(baseline['producer_source_view'] == producer_view, 'Baseline/component provenance view differs')
    for path in [component / name for name in ('RESULT.json', 'ROLES.json', 'SOURCE-ROWS.json', 'DEP-INFO-PROOF.json')]:
        guarded[str(path)] = sha(path)
    live = relative_rows(repo, source_paths(repo))
    def guard():
        require(relative_rows(repo, source_paths(repo)) == live, 'Root source drift')
        require(relative_rows(repo, baseline['compiled_live_source_rows']) == baseline['compiled_live_source_rows'], 'Compiled producer source drift')
        guard_producer_source_view(producer_view)
        require(all(sha(Path(p)) == value for p, value in guarded.items()), 'Input/tool/role drift')
        require(tree(generated) == expected_generated, 'Generated output drift')
    guard()
    out.mkdir(parents=True, exist_ok=False)
    (out / 'classes').mkdir()
    (out / 'probe/src').mkdir(parents=True)
    (out / 'callers').mkdir()
    shutil.copyfile(java_source, out / 'callers' / java_source.name)
    shutil.copyfile(rust_source, out / 'probe/src/main.rs')
    cargo_header = """[package]
name="statistics-ranking-core-probe"
version="0.0.0"
edition="2024"
[dependencies]
"""
    (out / 'probe/Cargo.toml').write_text(cargo_header + 'translated={package="new-java2rust-focused-output",path=' + json.dumps(str(generated)) + '}\n')
    for path in [out / 'callers' / java_source.name, out / 'probe/src/main.rs', out / 'probe/Cargo.toml']:
        guarded[str(path)] = sha(path)
    env = dict(baseline['environment'])
    for key in list(env):
        if key.startswith(('JAVA2RUST_', 'NEW_JAVA2RUST_', 'CARGO_', 'RUST', 'JDK_')) or key in (
                'JAVA_TOOL_OPTIONS', '_JAVA_OPTIONS', 'CLASSPATH', 'LD_PRELOAD', 'LD_AUDIT'):
            env.pop(key)
    # The authenticated baseline selects the offline cache; never fall back
    # to ambient HOME/.cargo after stripping inherited Cargo options.
    selected_cargo_home = component_result['environment'].get('CARGO_HOME')
    require(isinstance(selected_cargo_home, str) and bool(selected_cargo_home),
            'Authenticated component must declare its offline CARGO_HOME')
    cargo_home = Path(selected_cargo_home).resolve()
    require(cargo_home.is_dir(), 'Baseline offline CARGO_HOME missing')
    env['CARGO_HOME'] = str(cargo_home)
    env.update(CARGO_TARGET_DIR=str(out / 'target'), CARGO_NET_OFFLINE='true', CARGO_INCREMENTAL='0',
               CARGO_BUILD_JOBS='2', CARGO_PROFILE_DEV_OPT_LEVEL='0', CARGO_PROFILE_DEV_DEBUG='0',
               CARGO_PROFILE_DEV_DEBUG_ASSERTIONS='true', CARGO_PROFILE_DEV_OVERFLOW_CHECKS='true',
               CARGO=str(tools / 'cargo'), RUSTC=str(tools / 'rustc'), RUST_MIN_STACK='8388608', JAVA_HOME=str(jdk))
    result = dict(status='RUNNING_DIAGNOSTIC', scope=probe_label + '_DIAGNOSTIC_NOT_BODY_ADMISSION',
                  probe=args.probe, original_main=java_main, observer_extensions=baseline['extensions'],
                  launch_cases=[dict(name=name, arguments=list(arguments))
                                for name, arguments in probe_launches(args.probe)],
                  baseline=str(base), roles=roles, guarded_inputs=guarded, environment=env,
                  offline_cargo_home=dict(selected=selected_cargo_home, resolved=str(cargo_home),
                      source='authenticated baseline environment; cache directory required, no ambient fallback'),
                  generated_manifest=expected_generated, process_marker_inventory=process_markers,
                  declared_oracle_test_inputs={name: expected_generated[name] for name in oracle_test_paths
                                               if name in expected_generated},
                  commands=[], native_translation_accepted=False)
    def save():
        (out / 'RESULT.json').write_text(json.dumps(result, indent=2) + '\n')
    def run(label, command, launch_env=env, timeout=300):
        guard()
        outcome = run_child(command, out, launch_env, out / (label + '.stdout'), out / (label + '.stderr'), timeout)
        result['commands'].append(dict(label=label, command=command, environment=launch_env, outcome=outcome))
        save(); guard()
        require(lifecycle_ok(outcome), label + ' failed: ' + repr(outcome))
    try:
        require(shutil.disk_usage(repo).free >= 2 * 1024**3 and shutil.disk_usage(out).free >= 3100 * 1024**2, 'Build reserves insufficient')
        sources = [str(base / 'staged' / name) for name in baseline['sources']]
        require(all(sha(path) == baseline['sources'][name]['sha256'] for name, path in zip(baseline['sources'], sources)), 'Staged source drift')
        javac_source = (['--release', '8', '-encoding', 'ISO-8859-1'] if args.probe in COMMONS_TEXT_PROBES or args.probe in {'lang-mutable-object', 'text-double-format'}
                        else ['-encoding', 'UTF-8'])
        run('javac', [str(jdk / 'bin/javac'), '-proc:none', *javac_source,
                      '-d', str(out / 'classes'), *sources, str(out / 'callers' / java_source.name)])
        class_rows = tree(out / 'classes')
        for name, value in class_rows.items():
            guarded[str(out / 'classes' / name)] = value
        result['java_classes'] = class_rows
        for case, arguments in probe_launches(args.probe):
            label = 'original' if case == 'default' else 'original-' + case
            encoding_options = ['-Dfile.encoding=UTF-8'] if args.probe in {'lang-mutable-object', 'text-double-format'} else []
            run(label, [str(jdk / 'bin/java'), '-Xss8m', *encoding_options,
                        '-cp', str(out / 'classes'), java_main, *arguments])
        run('native-lock', [str(tools / 'cargo'), 'generate-lockfile', '--offline', '--manifest-path', str(out / 'probe/Cargo.toml')])
        guarded[str(out / 'probe/Cargo.lock')] = sha(out / 'probe/Cargo.lock')
        run('native-build', [str(tools / 'cargo'), 'build', '--offline', '--locked', '--manifest-path', str(out / 'probe/Cargo.toml')], timeout=600)
        from jvm_component_dep_info import make_rules
        dep_info_rows = {}
        production_dependencies = set()
        for dep_info in sorted((out / 'target').rglob('*.d')):
            require(not dep_info.is_symlink(), 'Symlink Cargo dep-info')
            rules, _environment = make_rules(dep_info.read_bytes())
            dep_info_rows[str(dep_info)] = sha(dep_info)
            for _targets, dependencies in rules:
                for dependency in dependencies:
                    candidate = Path(dependency)
                    # Absolute Cargo source paths can be compared exactly.
                    if candidate.is_absolute():
                        production_dependencies.add(str(candidate.resolve()))
                    else:
                        # Cargo cwd can be workspace/probe/target; test ALL
                        # plausible roots, conservatively rejecting a match.
                        for cwd in (out, out / 'probe', generated, dep_info.parent):
                            production_dependencies.add(str((cwd / candidate).resolve()))
        require(bool(dep_info_rows), 'Native build has no source dep-info')
        forbidden = {str((generated / name).resolve()) for name in oracle_test_paths}
        require(not production_dependencies.intersection(forbidden),
                'Independent Java oracle source entered production native dependency graph')
        result['native_dep_info'] = dict(files=dep_info_rows,
            oracle_test_paths_absent=True, declared_oracle_tests=sorted(forbidden),
            dependency_path_count=len(production_dependencies))
        binary = out / 'target/debug/statistics-ranking-core-probe'
        guarded[str(binary)] = sha(binary)
        run('native-linkage', ['/usr/bin/readelf', '-d', str(binary)])
        needed = re.findall(r'\(NEEDED\).*?\[([^]]+)\]', (out / 'native-linkage.stdout').read_text())
        result['needed'] = needed
        require(not any(re.search(r'^lib(?:jvm|java|jni)(?:[.\-_]|$)', x.lower()) for x in needed), 'JVM linkage')
        outputs = {}
        result['verified_cases'] = []
        for case, arguments in probe_launches(args.probe):
            original_label = 'original' if case == 'default' else 'original-' + case
            native_label = 'native' if case == 'default' else 'native-' + case
            run(native_label, [str(binary), *arguments], dict(env, PATH='', JAVA_HOME='/__native_ranking_no_jvm__'))
            outputs[case] = dict(arguments=list(arguments),
                original=(out / (original_label + '.stdout')).read_bytes(),
                native=(out / (native_label + '.stdout')).read_bytes(),
                original_stderr=(out / (original_label + '.stderr')).read_bytes(),
                native_stderr=(out / (native_label + '.stderr')).read_bytes())
        # Retain the diff even when a per-case output guard rejects the run.
        original = b''.join(outputs[case]['original'] for case, _ in probe_launches(args.probe))
        native = b''.join(outputs[case]['native'] for case, _ in probe_launches(args.probe))
        if args.probe == 'reentry':
            (out / 'original.stdout').write_bytes(original)
            (out / 'native.stdout').write_bytes(native)
        (out / 'diff.txt').write_text(''.join(difflib.unified_diff(original.decode().splitlines(True), native.decode().splitlines(True), 'Java', 'Native')))
        verify_case_outputs(outputs, args.probe)
        exact_rows = verify_probe_output(original, native, args.probe)
        result['verified_cases'] = [dict(name=case, arguments=list(arguments), exact_rows=len(outputs[case]['original'].splitlines()),
                                       stdout_sha256=hashlib.sha256(outputs[case]['original']).hexdigest(),
                                       stderr_sha256=hashlib.sha256(outputs[case]['original_stderr']).hexdigest())
                                    for case, arguments in probe_launches(args.probe)]
        result.update(status='PASS_' + probe_label + '_DIAGNOSTIC_NOT_BODY_ADMISSION', exact_rows=exact_rows)
    except BaseException as error:
        result.update(status='FAIL_RANKING_DIAGNOSTIC_PRESERVED', error=repr(error))
    finally:
        result['all_started_children_reaped'] = all(c['outcome']['direct_child_reaped']
            and all(row.get('terminal_reaped') is True for row in c['outcome']['cleanup']) for c in result['commands'])
        try:
            guard(); result['final_guards_equal'] = True
        except BaseException as error:
            result.update(status='FAIL_RANKING_DIAGNOSTIC_PRESERVED', final_guards_equal=False, guard_error=repr(error))
        save()
    print(result['status'])
    return 0 if result['status'].startswith('PASS_') else 1


if __name__ == '__main__':
    raise SystemExit(main())
