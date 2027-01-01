"""Tests of pack.py: python3 -I -m unittest discover -s tools/grammars (make grammars-test)."""

import io
import os
import shutil
import subprocess
import tarfile
import tempfile
import unittest

import pack

# a parser.c in the generator's shape: a 2-D const table and a 1-D writable one (ABI 13) big
# enough to move, a small one that stays, and the language pointing at all three
PARSER = '''#include <stdint.h>
#define LANGUAGE_VERSION 14
typedef struct { uint16_t state; uint16_t external; } TSLexMode;
typedef struct { const void *parse; const void *modes; const void *map; } TSLanguage;

static const uint16_t ts_parse_table[40][64] = {
  [0] = {[1] = 7, [63] = 9},
  [39] = {[0] = 5},
};

static TSLexMode ts_lex_modes[] = {
  [0] = {.state = 1, .external = 2},
  [1099] = {.state = 3},
};

static const uint32_t ts_small_parse_table_map[] = {
  [0] = 11,
  [1] = 12,
};

const TSLanguage *tree_sitter_fake(void) {
  static const TSLanguage language = {
    .parse = &ts_parse_table[0][0],
    .modes = ts_lex_modes,
    .map = ts_small_parse_table_map,
  };
  return &language;
}
'''


def writes_elf():
    """Whether $CC writes the objects the tool reads (Linux, or zig on macOS)."""
    if not shutil.which('zstd'):
        return False
    with tempfile.TemporaryDirectory() as folder:
        source = os.path.join(folder, 'a.c')
        pack.write(source, 'int a = 1;\n')
        try:
            pack.compile_c(source, folder, os.path.join(folder, 'a.o'))
            pack.sections(os.path.join(folder, 'a.o'))
            return True
        except (pack.Refused, OSError):
            return False


ELF = writes_elf()


class Folder(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix='yked-pack-')
        self.addCleanup(shutil.rmtree, self.folder)

    def write(self, path, text):
        path = os.path.join(self.folder, path)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        pack.write(path, text)
        return path


@unittest.skipUnless(ELF, 'needs zstd and a C compiler that writes ELF objects ($CC)')
class PackingAParser(Folder):
    def packed(self, text):
        self.write('src/parser.c', text)
        out, work = os.path.join(self.folder, 'out'), os.path.join(self.folder, 'work')
        os.makedirs(out)
        os.makedirs(work)
        pack.pack_parser(os.path.join(self.folder, 'src'), out, work)
        return out

    def test_the_big_tables_move_to_the_blob_and_the_small_ones_stay(self):
        out = self.packed(PARSER)
        stripped = pack.read(os.path.join(out, 'parser.c'), 'r')
        self.assertIn('static uint16_t ts_parse_table[40][64];\n', stripped)
        self.assertIn('static TSLexMode ts_lex_modes[4400 / sizeof(TSLexMode)];\n', stripped)
        self.assertIn('_Static_assert(sizeof(ts_lex_modes) == 4400, "ts_lex_modes");', stripped)
        self.assertIn('ts_small_parse_table_map[] = {\n  [0] = 11,', stripped)
        self.assertIn('{ ts_parse_table, sizeof ts_parse_table },\n'
                      '  { ts_lex_modes, sizeof ts_lex_modes },\n};', stripped)
        self.assertIn('yked_tables_fake_count = 2;', stripped)

        blob = subprocess.run(['zstd', '-d', '-c', os.path.join(out, 'tables.zst')],
                              capture_output=True, check=True).stdout
        self.assertEqual(len(blob), 5120 + 4400)
        parse_table, modes = blob[:5120], blob[5120:]
        self.assertEqual(parse_table[2:4], (7).to_bytes(2, 'little'))  # [0][1]
        self.assertEqual(parse_table[39 * 128:39 * 128 + 2], (5).to_bytes(2, 'little'))
        self.assertEqual(modes[:4], bytes([1, 0, 2, 0]))
        self.assertEqual(modes[1099 * 4:], bytes([3, 0, 0, 0]))

    def test_a_table_in_a_form_it_does_not_know_is_refused(self):
        unknown = PARSER.replace('static TSLexMode ts_lex_modes[] = {',
                                 'static TSLexMode ts_lex_modes[] =\n{')
        with self.assertRaisesRegex(pack.Refused, 'ts_lex_modes: its declaration'):
            self.packed(unknown)

    def test_an_abi_the_runtime_does_not_load_is_refused(self):
        with self.assertRaisesRegex(pack.Refused, 'ABI 12'):
            self.packed(PARSER.replace('LANGUAGE_VERSION 14', 'LANGUAGE_VERSION 12'))

    def test_a_strip_that_changes_anything_else_is_caught(self):
        objects = []
        for name, text in (('a', PARSER), ('b', PARSER.replace('[0] = 11', '[0] = 13'))):
            source = self.write(f'{name}.c', text)
            pack.compile_c(source, self.folder, source + '.o')
            objects.append(pack.sections(source + '.o'))
        pack.verify(objects[0], objects[0], [])
        with self.assertRaisesRegex(pack.Refused, 'ts_small_parse_table_map: differs'):
            pack.verify(objects[0], objects[1], [])


class Fetching(Folder):
    def archive(self, revision):
        """A GitHub-like archive of one file at file://<folder>/archive/<revision>.tar.gz."""
        path = os.path.join(self.folder, 'archive', f'{revision}.tar.gz')
        os.makedirs(os.path.dirname(path))
        with tarfile.open(path, 'w:gz') as tar:
            body = b'grammar'
            info = tarfile.TarInfo(f'repo-{revision}/src/parser.c')
            info.size = len(body)
            tar.addfile(info, io.BytesIO(body))
        return 'file://' + self.folder, path

    def test_an_archive_is_unpacked_when_its_sha256_matches(self):
        url, path = self.archive('abc')
        digest = subprocess.run(['sha256sum', path], capture_output=True, text=True,
                                check=True).stdout.split()[0]
        repo = pack.fetch('x', url, 'abc', digest, os.path.join(self.folder, 'cache'))
        self.assertEqual(pack.read(os.path.join(repo, 'src', 'parser.c')), b'grammar')

    def test_what_another_run_unpacked_is_not_trusted(self):
        url, path = self.archive('abc')
        digest = subprocess.run(['sha256sum', path], capture_output=True, text=True,
                                check=True).stdout.split()[0]
        cache = os.path.join(self.folder, 'cache')
        repo = pack.fetch('x', url, 'abc', digest, cache)
        parser = os.path.join(repo, 'src', 'parser.c')
        with open(parser, 'w') as out:
            out.write('changed since')
        pack.UNPACKED.clear()
        pack.fetch('x', url, 'abc', digest, cache)
        self.assertEqual(pack.read(parser), b'grammar')

    def test_an_archive_of_another_sha256_is_refused(self):
        url, _ = self.archive('abc')
        with self.assertRaisesRegex(pack.Refused, 'the lock file says 00'):
            pack.fetch('x', url, 'abc', '00', os.path.join(self.folder, 'cache'))

    def test_a_missing_sha256_is_refused_with_the_archives(self):
        url, _ = self.archive('abc')
        with self.assertRaisesRegex(pack.Refused, 'its archive has sha256 = "[0-9a-f]{64}"'):
            pack.fetch('x', url, 'abc', '', os.path.join(self.folder, 'cache'))


class ZstdVersion(unittest.TestCase):
    def test_the_version_is_read_from_the_banner(self):
        banner = '*** Zstandard CLI (64-bit) v1.6.0, by Yann Collet ***'
        self.assertEqual(pack.zstd_version(banner), '1.6.0')
        self.assertEqual(pack.zstd_version('*** zstd command line interface 64-bits v1.5.5, by '
                                           'Yann Collet ***'), '1.5.5')
        self.assertIsNone(pack.zstd_version('no version here'))


class CopyingSources(Folder):
    def test_files_an_include_reaches_outside_src_come_along_at_their_path(self):
        self.write('repo/tsx/src/parser.c', '')
        self.write('repo/tsx/src/grammar.json', '{}')
        self.write('repo/tsx/src/scanner.c', '#include "../../common/scanner.h"\n')
        self.write('repo/common/scanner.h', '#include "tree_sitter/parser.h"\n')
        self.write('repo/tsx/src/tree_sitter/parser.h', '')
        out = os.path.join(self.folder, 'out')
        pack.copy_sources(os.path.join(self.folder, 'repo'), 'tsx', out)
        copied = sorted(os.path.relpath(os.path.join(f, n), out)
                        for f, _, names in os.walk(out) for n in names)
        self.assertEqual(copied, ['common/scanner.h', 'tsx/src/scanner.c',
                                  'tsx/src/tree_sitter/parser.h'])

    def test_an_include_outside_the_repository_is_refused(self):
        self.write('repo/src/parser.c', '')
        self.write('repo/src/scanner.c', '#include "../../secret.h"\n')
        self.write('secret.h', '')
        with self.assertRaisesRegex(pack.Refused, 'outside the repository'):
            pack.copy_sources(os.path.join(self.folder, 'repo'), '.',
                              os.path.join(self.folder, 'out'))


if __name__ == '__main__':
    unittest.main()
