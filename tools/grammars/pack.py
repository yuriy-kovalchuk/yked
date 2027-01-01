"""Packs the tree-sitter grammars listed in grammars/grammars.toml into grammars/<name>/.

For every grammar: download its repository at the pinned revision (checked against the lock
file's SHA-256), copy what yked compiles, and take the big tables out of each parser.c into a
zstd blob next to it, which yked unpacks the first time the language is used
(docs/compressed-grammars.md, section 5.4). Nothing from a grammar is ever run: parser.c is
compiled, and the tables are read out of the object file.

usage: python3 -I tools/grammars/pack.py [--out DIR] [NAME ...]    (make grammars)
needs: Python 3.11+, a C compiler that writes ELF objects ($CC, default cc; on macOS
       CC="zig cc -target aarch64-linux-musl"), zstd at exactly ZSTD_VERSION
"""

import argparse
import hashlib
import os
import re
import shlex
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
LOCK = os.path.join(ROOT, 'grammars', 'grammars.toml')
CACHE = os.path.join(ROOT, 'target', 'grammar-sources')

# the tables moved out of parser.c (section 5.3); others stay as generated
MOVED = ['ts_parse_table', 'ts_small_parse_table', 'ts_small_parse_table_map',
         'ts_parse_actions', 'ts_lex_modes', 'ts_primary_state_ids']
# tables smaller than this stay in parser.c: not worth a blob
THRESHOLD = 4096
# the ABI versions the tree-sitter runtime in Cargo.toml (0.27) loads
ABI = range(13, 16)
FLAGS = ['-O2', '-std=c11', '-fdata-sections', '-ffunction-sections', '-w']
LICENCE = re.compile(r'(LICEN[CS]E|COPYING)([.-].*)?', re.I)
# the zstd that packed grammars/: another version may compress the same tables to other
# bytes, and CI checks that packing again changes nothing (.github/workflows/ci.yml pins it too)
ZSTD_VERSION = '1.6.0'


def read(path, mode='rb'):
    with open(path, mode, **({} if 'b' in mode else {'encoding': 'utf8'})) as f:
        return f.read()


def write(path, data):
    with open(path, 'wb' if isinstance(data, bytes) else 'w',
              **({} if isinstance(data, bytes) else {'encoding': 'utf8'})) as f:
        f.write(data)


class Refused(Exception):
    """A grammar the tool will not pack, and why: it never guesses."""


# ---- reading an ELF object (64-bit, little-endian: every yked target) ----

class Section:
    def __init__(self, name, kind, size, data, link, info):
        self.name, self.kind, self.size, self.data = name, kind, size, data
        self.link, self.info = link, info


def sections(path):
    """The sections of an object file, in order."""
    raw = read(path)
    if raw[:4] != b'\x7fELF' or raw[4] != 2 or raw[5] != 1:
        raise Refused(f'{path}: not a 64-bit little-endian ELF object; set CC to a compiler '
                      'that writes one, e.g. CC="zig cc -target aarch64-linux-musl"')
    offset, = struct.unpack_from('<Q', raw, 0x28)
    entry, count, names = struct.unpack_from('<HHH', raw, 0x3A)
    headers = [struct.unpack_from('<IIQQQQIIQQ', raw, offset + i * entry) for i in range(count)]

    def bytes_of(header):
        return None if header[1] == 8 else raw[header[4]:header[4] + header[5]]  # 8: NOBITS

    table = bytes_of(headers[names])
    name = lambda at: table[at:table.index(b'\0', at)].decode()
    return [Section(name(h[0]), h[1], h[5], bytes_of(h), h[6], h[7]) for h in headers]


def relocations(all_sections, rela):
    """A relocation section's entries as (offset, type, symbol name, addend)."""
    symbols = all_sections[rela.link]
    strings = all_sections[symbols.link].data
    out = []
    for at in range(0, len(rela.data), 24):
        offset, info, addend = struct.unpack_from('<QQq', rela.data, at)
        st_name, st_info, _, st_shndx, _, _ = struct.unpack_from('<IBBHQQ', symbols.data,
                                                                 (info >> 32) * 24)
        if st_info & 0xF == 3:  # a section's own symbol: name it by the section
            symbol = canonical(all_sections[st_shndx].name)
        else:
            symbol = strings[st_name:strings.index(b'\0', st_name)].decode()
        out.append((offset, info & 0xFFFFFFFF, symbol, addend))
    return out


def canonical(name):
    """A moved table's section is named for the table, whatever section kind it is in."""
    for table in MOVED:
        if name.endswith('.' + table) and name.split('.')[1] in ('rodata', 'data', 'bss'):
            return 'table:' + table
    return name


# ---- packing one parser.c ----

def compile_c(source, include, out):
    cc = shlex.split(os.environ.get('CC', 'cc'))
    run(cc + FLAGS + ['-I', include, '-c', source, '-o', out])


def strip(text, sizes):
    """parser.c with each table in `sizes` (name: bytes) declared empty and writable, and the
    accessor yked fills them through. Returns (text, [moved names in order])."""
    language = re.search(r'const TSLanguage \*tree_sitter_(\w+)\(void\) \{', text)
    if not language:
        raise Refused('no tree_sitter_<name>(void) in parser.c')
    moved = []
    for name in MOVED:
        size = sizes.get(name)
        if size is None or size < THRESHOLD:
            continue
        declaration = re.compile(r'^static (?:const )?(\w+) ' + name +
                                 r'((?:\[[^\]\n]*\])+) = \{\n.*?^\};\n', re.S | re.M)
        found = declaration.search(text)
        if not found:
            raise Refused(f'{name}: its declaration is not in a form this tool knows')
        element, dims = found.group(1), found.group(2)
        dims = dims.replace('[]', f'[{size} / sizeof({element})]', 1)
        text = (text[:found.start()] + f'static {element} {name}{dims};\n'
                f'_Static_assert(sizeof({name}) == {size}, "{name}");\n' + text[found.end():])
        moved.append(name)
    lang = language.group(1)
    entries = ''.join(f'  {{ {name}, sizeof {name} }},\n' for name in moved) or '  { 0, 0 },\n'
    text += (f'\n/* yked: the tables packed into tables.zst, in order; filled before first use '
             f'(tools/grammars/pack.py) */\n'
             f'struct yked_table {{ void *data; unsigned long len; }};\n'
             f'const struct yked_table yked_tables_{lang}[] = {{\n{entries}}};\n'
             f'const unsigned long yked_tables_{lang}_count = {len(moved)};\n')
    return text, moved


def pack_parser(src, out, work):
    """Packs src/parser.c into out/parser.c + out/tables.zst. Returns a summary line."""
    text = read(os.path.join(src, 'parser.c'), 'r')
    abi = re.search(r'#define LANGUAGE_VERSION (\d+)', text)
    if not abi or int(abi.group(1)) not in ABI:
        raise Refused(f'ABI {abi and abi.group(1)} is not one tree-sitter 0.27 loads')
    original = os.path.join(work, 'original.o')
    compile_c(os.path.join(src, 'parser.c'), src, original)
    before = sections(original)

    sizes, data = {}, {}
    for section in before:
        name = canonical(section.name)
        if not name.startswith('table:'):
            continue
        table = name[len('table:'):]
        if section.data is None:
            raise Refused(f'{table}: not initialised in parser.c')
        if any(s.kind == 4 and before[s.info] is section for s in before):
            raise Refused(f'{table}: holds pointers, cannot move')
        sizes[table], data[table] = section.size, section.data
    for name in MOVED:
        if re.search(r'\b' + name + r'\[', text) and name not in sizes:
            raise Refused(f'{name}: no section of its own')

    stripped, moved = strip(text, sizes)
    stripped_path = os.path.join(out, 'parser.c')
    write(stripped_path, stripped)
    after_path = os.path.join(work, 'stripped.o')
    compile_c(stripped_path, src, after_path)
    verify(before, sections(after_path), moved)

    blob = b''.join(data[name] for name in moved)
    raw = os.path.join(work, 'tables.bin')
    write(raw, blob)
    run(['zstd', '-19', '-q', '-f', raw, '-o', os.path.join(out, 'tables.zst')])
    packed = os.path.getsize(os.path.join(out, 'tables.zst'))
    return (f'{len(moved)} tables, {len(blob) / 2**20:.2f} MB -> {packed / 2**20:.2f} MB; '
            f'parser.c {len(text.encode()) / 2**20:.2f} -> {len(stripped.encode()) / 2**20:.2f} MB')


def verify(before, after, moved):
    """The stripped parser.c compiles to the original object, except that the moved tables are
    empty, writable and of the same size, and the accessor is added. The tables' bytes come
    from the original object, so the grammar yked builds is the original."""

    def by_name(all_sections):
        out = {}
        for section in all_sections:
            if section.kind in (2, 3, 4) or 'yked_tables_' in section.name:
                continue  # symbol and string tables, relocations (compared below), accessor
            relocated = [relocations(all_sections, s) for s in all_sections
                         if s.kind == 4 and all_sections[s.info] is section]
            out[canonical(section.name)] = (section, relocated)
        return out

    old, new = by_name(before), by_name(after)
    if old.keys() != new.keys():
        raise Refused(f'stripping changed the sections: {sorted(old.keys() ^ new.keys())}')
    for name, (section, relocated) in old.items():
        other, other_relocated = new[name]
        if name.startswith('table:') and name[len('table:'):] in moved:
            if other.data is not None or other.size != section.size:
                raise Refused(f'{name}: not an empty table of {section.size} bytes after strip')
        elif (section.data, section.size, relocated) != (other.data, other.size, other_relocated):
            raise Refused(f'{name}: differs after strip')


# ---- a grammar: download, copy, pack ----

def run(command):
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode:
        raise Refused(f'{shlex.join(command)} failed:\n{done.stderr.strip()}')


def download(name, url, revision, cache):
    """GitHub's archive of the repository at `revision`, kept in the cache: its path."""
    os.makedirs(cache, exist_ok=True)
    archive = os.path.join(cache, f'{name}-{revision}.tar.gz')
    if not os.path.exists(archive):
        try:
            with urllib.request.urlopen(f'{url}/archive/{revision}.tar.gz') as response:
                body = response.read()
        except urllib.error.URLError as error:
            raise Refused(f'{url}/archive/{revision}.tar.gz: {error}') from error
        write(archive + '.part', body)
        os.replace(archive + '.part', archive)
    return archive


def sha256_of(path):
    return hashlib.sha256(read(path)).hexdigest()


# the archives this run has unpacked
UNPACKED = set()


def fetch(name, url, revision, sha256, cache):
    """The repository at `revision`, unpacked into the cache; its archive must match sha256."""
    archive = download(name, url, revision, cache)
    digest = sha256_of(archive)
    if digest != sha256:
        if not sha256:
            raise Refused(f'{name}: no sha256 in the lock file; its archive has '
                          f'sha256 = "{digest}"')
        raise Refused(f'{name}: {archive} has sha256 {digest}, the lock file says {sha256}')
    folder = archive[:-len('.tar.gz')]
    # only what this run unpacked is known to be what the archive holds
    if folder not in UNPACKED:
        for old in (folder, folder + '.part'):
            shutil.rmtree(old, ignore_errors=True)
        with tarfile.open(archive) as tar:
            tar.extractall(folder + '.part', filter='data')
        os.replace(folder + '.part', folder)
        UNPACKED.add(folder)
    tops = os.listdir(folder)
    if len(tops) != 1:
        raise Refused(f'{archive}: expected one top folder, found {tops}')
    return os.path.join(folder, tops[0])


def inside(path, root):
    return os.path.commonpath([os.path.realpath(path), os.path.realpath(root)]) == \
        os.path.realpath(root)


def copy_sources(repo, location, out):
    """Copies what compiling location/src needs, at the same paths: every file of src/ but
    parser.c and the JSON (with their REUSE .license notes), and any file a quoted #include
    reaches outside it."""
    src = os.path.join(repo, location, 'src')
    wanted = []
    for folder, _, files in os.walk(src):
        wanted += [os.path.join(folder, f) for f in files
                   if f != 'parser.c' or folder != src
                   if not f.endswith(('.json', '.json.license'))]
    seen = set()
    while wanted:
        path = wanted.pop()
        if path in seen:
            continue
        seen.add(path)
        if not inside(path, repo):
            raise Refused(f'{os.path.relpath(path, repo)} is outside the repository')
        target = os.path.join(out, os.path.relpath(path, repo))
        os.makedirs(os.path.dirname(target), exist_ok=True)
        shutil.copyfile(path, target)
        if path.endswith(('.c', '.h', '.cc')):
            for include in re.findall(r'^\s*#\s*include\s+"([^"]+)"',
                                      read(path).decode('utf8', 'replace'), re.M):
                for base in (os.path.dirname(path), src):
                    candidate = os.path.normpath(os.path.join(base, include))
                    if os.path.isfile(candidate):
                        wanted.append(candidate)
                        break
    if os.path.exists(os.path.join(src, 'scanner.cc')):
        raise Refused('a C++ scanner: yked compiles C only')


def copy_licences(repo, out, prefix=''):
    os.makedirs(out, exist_ok=True)
    for entry in os.listdir(repo):
        path = os.path.join(repo, entry)
        if entry == 'LICENSES' and os.path.isdir(path):
            shutil.copytree(path, os.path.join(out, prefix + entry), dirs_exist_ok=True)
        elif LICENCE.fullmatch(entry) and os.path.isfile(path):
            shutil.copyfile(path, os.path.join(out, prefix + entry))


def pack(name, entry, lock, out_root, cache):
    """Packs one grammar of the lock file into out_root/name. Returns summary lines."""
    repo = fetch(name, entry['url'], entry['revision'], entry['sha256'], cache)
    final = os.path.join(out_root, name)
    os.makedirs(out_root, exist_ok=True)
    out = tempfile.mkdtemp(prefix=f'.{name}-', dir=out_root)
    try:
        lines = []
        for location in entry['parsers']:
            copy_sources(repo, location, out)
            with tempfile.TemporaryDirectory() as work:
                summary = pack_parser(os.path.join(repo, location, 'src'),
                                      os.path.join(out, location, 'src'), work)
            lines.append(f'{name}/{location}: {summary}' if location != '.' else
                         f'{name}: {summary}')
        copy_licences(repo, out)
        for query in entry.get('queries', []):
            source, _, path = query.rpartition(':')
            if source:
                found = lock.get('query-sources', {}).get(source)
                if not found:
                    raise Refused(f'query source {source} is not in [query-sources]')
                origin = fetch(source, found['url'], found['revision'], found['sha256'], cache)
                # nvim-treesitter's are runtime/queries/<language>/<file>: keep the language
                target = os.path.join(out, 'queries', os.path.basename(os.path.dirname(path)),
                                      os.path.basename(path))
                copy_licences(origin, os.path.join(out, 'queries'), prefix=f'{source}.')
            else:
                origin, target = repo, os.path.join(out, path)
            if not os.path.isfile(os.path.join(origin, path)):
                raise Refused(f'query {query} not found')
            os.makedirs(os.path.dirname(target), exist_ok=True)
            shutil.copyfile(os.path.join(origin, path), target)
        shutil.rmtree(final, ignore_errors=True)
        os.replace(out, final)
        return lines
    finally:
        shutil.rmtree(out, ignore_errors=True)


def zstd_version(banner):
    """The version `zstd --version` names in `banner`, or None."""
    found = re.search(r'\bv(\d+\.\d+\.\d+)\b', banner)
    return found and found.group(1)


def check_zstd():
    """Refuses to pack with any zstd but ZSTD_VERSION."""
    try:
        banner = subprocess.run(['zstd', '--version'], capture_output=True, text=True).stdout
    except FileNotFoundError:
        sys.exit(f'zstd is not installed; packing needs zstd {ZSTD_VERSION}')
    if zstd_version(banner) != ZSTD_VERSION:
        sys.exit(f'packing needs zstd {ZSTD_VERSION} (the version that packed grammars/), '
                 f'not {zstd_version(banner) or banner.strip()!r}: another one may write '
                 'different bytes')


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('names', nargs='*', help='grammars to pack (default: all)')
    parser.add_argument('--out', default=os.path.join(ROOT, 'grammars'))
    parser.add_argument('--lock', default=LOCK)
    parser.add_argument('--cache', default=CACHE)
    args = parser.parse_args(argv)
    lock = tomllib.loads(read(args.lock, 'r'))
    grammars = {k: v for k, v in lock.items() if k != 'query-sources'}
    for name in args.names:
        if name not in grammars:
            sys.exit(f'{name}: not in {args.lock}')
    check_zstd()
    failed = False
    for name in args.names or grammars:
        try:
            for line in pack(name, grammars[name], lock, args.out, args.cache):
                print(line)
        except Refused as refused:
            print(f'{name}: REFUSED: {refused}', file=sys.stderr)
            failed = True
    sys.exit(1 if failed else 0)


if __name__ == '__main__':
    main(sys.argv[1:])
