"""Which grammars in grammars/grammars.toml have newer versions: what nvim-treesitter pins today
(what LazyVim uses, so the one yked follows) and the newest commit of each grammar's own
repository. With --bump, also moves them in the lock file (revision, sha256, and the repository
when nvim-treesitter moved it); then `make grammars` packs them and `make check` tests them.

Where --bump moves a grammar:
- nvim-treesitter pins it from the same repository: to that pin;
- nvim-treesitter pins the same language from another repository (it moved): there;
- nvim-treesitter uses another grammar for it (NVIM_NAMES), or does not have it: to the
  repository's newest commit;
- a query source (nvim-treesitter's rules): to its newest commit.

usage: python3 -I tools/grammars/outdated.py [--bump] [NAME ...]
       (make grammars-outdated, make grammars-bump [GRAMMAR=name])
needs: git, network
"""

import argparse
import concurrent.futures
import os
import re
import subprocess
import sys
import tomllib
import urllib.request

# python3 -I leaves this folder out of the import path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pack  # noqa: E402

PARSERS = ('https://raw.githubusercontent.com/nvim-treesitter/nvim-treesitter/main/'
           'lua/nvim-treesitter/parsers.lua')
# lock entries nvim-treesitter knows by another name
NVIM_NAMES = {'containerfile': 'dockerfile'}


def nvim_pins(text):
    """nvim-treesitter's parsers.lua as {name: (url, revision)}."""
    pins = {}
    for found in re.finditer(r'\n  (\w+) = \{\n    install_info = \{(.*?)\n    \}', text, re.S):
        fields = dict(re.findall(r"(\w+) = '([^']*)'", found.group(2)))
        if 'url' in fields and 'revision' in fields:
            pins[found.group(1)] = (fields['url'], fields['revision'])
    return pins


def same_repository(a, b):
    def bare(url):
        return url.lower().removesuffix('/').removesuffix('.git')
    return bare(a) == bare(b)


def short(revision):
    return revision[:10] if re.fullmatch(r'[0-9a-f]{40}', revision) else revision


def rows(lock, pins, heads):
    """One row per lock entry: (name, pinned, nvim-treesitter's pin, newest commit, note);
    a column is "=" when it is the pinned revision. heads maps a name to (the pinned
    revision's commit, the repository's newest commit), or to None when git could not say."""
    out = []
    entries = dict(lock)
    sources = entries.pop('query-sources', {})
    for name, entry in [(f'{source} (queries)', e) for source, e in sources.items()] + \
            list(entries.items()):
        revision = entry['revision']
        notes = []
        pin = pins.get(NVIM_NAMES.get(name, name.removesuffix(' (queries)')))
        if name.endswith(' (queries)'):
            nvim = '-'
        elif pin is None:
            nvim = '-'
            notes.append('not in nvim-treesitter')
        elif not same_repository(pin[0], entry['url']):
            nvim = short(pin[1])
            notes.append(f'nvim-treesitter uses {pin[0]}')
        else:
            nvim = '=' if pin[1] == revision else short(pin[1])
        head = heads.get(name)
        if head is None:
            newest = '?'
            notes.append('git ls-remote failed')
        else:
            commit, newest_commit = head
            newest = '=' if commit == newest_commit else short(newest_commit)
        out.append((name, short(revision), nvim, newest, '; '.join(notes)))
    return out


def targets(lock, pins, heads):
    """{name: (url, revision, why)} for every lock entry --bump would move; `name` as in rows."""
    out = {}
    entries = dict(lock)
    sources = entries.pop('query-sources', {})
    for name, entry in [(f'{source} (queries)', e) for source, e in sources.items()] + \
            list(entries.items()):
        head = heads.get(name)
        newest = (entry['url'], head[1], 'its newest commit') if head else None
        pin = None if name.endswith(' (queries)') else pins.get(NVIM_NAMES.get(name, name))
        if pin is None or name in NVIM_NAMES:
            target = newest
        else:
            target = (pin[0], pin[1], 'the revision nvim-treesitter pins')
        if target and (target[0], target[1]) != (entry['url'], entry['revision']) and not (
                head and target[1] == head[0] and same_repository(target[0], entry['url'])):
            out[name] = target
    return out


def rewrite(text, name, url, revision, sha256, why):
    """The lock file with entry `name` moved: its comment, url, revision and sha256."""
    header = (f'[query-sources.{name.removesuffix(" (queries)")}]' if name.endswith(' (queries)')
              else f'[{name}]')
    entry = re.compile(r'(\n' + re.escape(header) + r'\n)(?:#[^\n]*\n)*url = "[^"]*"\n'
                       r'revision = "[^"]*"\nsha256 = "[^"]*"\n')
    if not entry.search(text):
        raise ValueError(f'{name}: its entry is not in the expected shape')
    comment = '' if name.endswith(' (queries)') else f'# {why}\n'
    return entry.sub(lambda found: f'{found.group(1)}{comment}url = "{url}"\n'
                     f'revision = "{revision}"\nsha256 = "{sha256}"\n', text, count=1)


def ls_remote(url, revision):
    """(the commit `revision` is, the newest commit on the default branch), or None."""
    refs = ['HEAD']
    if not re.fullmatch(r'[0-9a-f]{40}', revision):
        refs += [f'refs/tags/{revision}', f'refs/tags/{revision}^{{}}']
    try:
        done = subprocess.run(['git', 'ls-remote', url, *refs], capture_output=True,
                              text=True, timeout=60, check=True)
    except (subprocess.SubprocessError, OSError):
        return None
    found = dict(reversed(line.split('\t')) for line in done.stdout.splitlines() if '\t' in line)
    head = found.get('HEAD')
    commit = found.get(f'refs/tags/{revision}^{{}}') or found.get(f'refs/tags/{revision}') \
        or revision
    return (commit, head) if head else None


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('names', nargs='*', help='with --bump: only these (default: all)')
    parser.add_argument('--bump', action='store_true', help='move them in the lock file')
    args = parser.parse_args(argv)
    lock = tomllib.loads(pack.read(pack.LOCK, 'r'))
    with urllib.request.urlopen(PARSERS) as response:
        pins = nvim_pins(response.read().decode())
    entries = {name: entry for name, entry in lock.items() if name != 'query-sources'}
    entries |= {f'{source} (queries)': entry
                for source, entry in lock.get('query-sources', {}).items()}
    with concurrent.futures.ThreadPoolExecutor(16) as pool:
        heads = dict(zip(entries, pool.map(lambda e: ls_remote(e['url'], e['revision']),
                                           entries.values())))
    table = [('grammar', 'pinned', 'nvim-treesitter', 'newest', '')] + rows(lock, pins, heads)
    widths = [max(len(row[i]) for row in table) for i in range(4)]
    for row in table:
        print('  '.join(cell.ljust(width) for cell, width in zip(row, widths)) + '  ' + row[4])
    behind = [row[0] for row in table[1:] if row[2] not in ('=', '-')]
    print(f'\n"=": the pinned revision. {len(behind)} differ from nvim-treesitter: '
          f'{" ".join(behind) or "none"}.')
    if not args.bump:
        return 0
    moves = {name: target for name, target in targets(lock, pins, heads).items()
             if not args.names or name.removesuffix(' (queries)') in args.names}
    text = pack.read(pack.LOCK, 'r')
    for name, (url, revision, why) in moves.items():
        archive = pack.download(name.removesuffix(' (queries)'), url, revision, pack.CACHE)
        text = rewrite(text, name, url, revision, pack.sha256_of(archive), why)
        print(f'bumped {name} to {short(revision)} ({why})')
    pack.write(pack.LOCK, text)
    print(f'{len(moves)} bumped. Next: make grammars, then make check.')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
