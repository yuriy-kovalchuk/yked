"""Tests of outdated.py: python3 -I -m unittest discover -s tools/grammars (make grammars-test)."""

import unittest

import outdated

PARSERS = """
return {
  c = {
    install_info = {
      revision = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
      url = 'https://github.com/tree-sitter/tree-sitter-c',
    },
    maintainers = { '@someone' },
  },
  dockerfile = {
    install_info = {
      revision = 'v1.0.0',
      url = 'https://github.com/camdencheek/tree-sitter-dockerfile',
    },
  },
  swift = {
    install_info = {
      generate = true,
      revision = 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
      url = 'https://github.com/alex-pinkus/tree-sitter-swift',
    },
  },
}
"""

A, B, C = 'a' * 40, 'b' * 40, 'c' * 40


class Outdated(unittest.TestCase):
    def test_nvim_treesitter_pins_are_read_with_their_repository(self):
        pins = outdated.nvim_pins(PARSERS)
        self.assertEqual(pins['c'], ('https://github.com/tree-sitter/tree-sitter-c', A))
        self.assertEqual(pins['dockerfile'][1], 'v1.0.0')
        self.assertEqual(pins['swift'][1], B)

    def test_each_grammar_shows_what_differs_from_its_pin(self):
        lock = {
            'query-sources': {'nvim-treesitter': {'url': 'u', 'revision': C}},
            'c': {'url': 'https://github.com/tree-sitter/tree-sitter-c.git', 'revision': C},
            'containerfile': {'url': 'https://github.com/x/tree-sitter-containerfile',
                              'revision': 'v0.9.2'},
            'nim': {'url': 'https://github.com/alaviss/tree-sitter-nim', 'revision': A},
        }
        heads = {'nvim-treesitter (queries)': (C, A), 'c': (C, C), 'containerfile': None,
                 'nim': (A, B)}
        self.assertEqual(outdated.rows(lock, outdated.nvim_pins(PARSERS), heads), [
            ('nvim-treesitter (queries)', 'cccccccccc', '-', 'aaaaaaaaaa', ''),
            ('c', 'cccccccccc', 'aaaaaaaaaa', '=', ''),
            ('containerfile', 'v0.9.2', 'v1.0.0',
             '?', 'nvim-treesitter uses https://github.com/camdencheek/tree-sitter-dockerfile; '
                  'git ls-remote failed'),
            ('nim', 'aaaaaaaaaa', '-', 'bbbbbbbbbb', 'not in nvim-treesitter'),
        ])

    def test_a_bump_follows_nvim_treesitter_and_the_newest_commit_where_it_does_not_say(self):
        pins = outdated.nvim_pins(PARSERS) | {
            'go': ('https://github.com/tree-sitter/tree-sitter-go', B),
            'swift': ('https://github.com/alex-pinkus/tree-sitter-swift', 'v2.0.0'),
        }
        lock = {
            'query-sources': {'nvim-treesitter': {'url': 'https://n', 'revision': A}},
            # nvim-treesitter pins another revision: that one
            'c': {'url': 'https://github.com/tree-sitter/tree-sitter-c', 'revision': C},
            # nvim-treesitter uses another grammar: this one's newest commit
            'containerfile': {'url': 'https://github.com/x/tree-sitter-containerfile',
                              'revision': 'v0.9.2'},
            # not in nvim-treesitter: its newest commit
            'nim': {'url': 'https://github.com/alaviss/tree-sitter-nim', 'revision': A},
            # already where nvim-treesitter pins it, as a tag: nothing to do
            'swift': {'url': 'https://github.com/alex-pinkus/tree-sitter-swift',
                      'revision': 'v2.0.0'},
            'go': {'url': 'https://github.com/tree-sitter/tree-sitter-go', 'revision': A},
        }
        heads = {'nvim-treesitter (queries)': (A, B), 'c': (C, C),
                 'containerfile': ('d' * 40, B), 'nim': (A, A), 'swift': (C, A), 'go': (A, C)}
        self.assertEqual(outdated.targets(lock, pins, heads), {
            'nvim-treesitter (queries)': ('https://n', B, 'its newest commit'),
            'c': ('https://github.com/tree-sitter/tree-sitter-c', A,
                  'the revision nvim-treesitter pins'),
            'containerfile': ('https://github.com/x/tree-sitter-containerfile', B,
                              'its newest commit'),
            'go': ('https://github.com/tree-sitter/tree-sitter-go', B,
                   'the revision nvim-treesitter pins'),
        })

    def test_a_bump_rewrites_only_the_entry_it_moves(self):
        text = (
            '# header\n\n[query-sources.nvim-treesitter]\nurl = "https://n"\nrevision = "1"\n'
            'sha256 = "x"\n\n[c]\n# the source of a crate\n# on two lines\nurl = "https://c"\n'
            'revision = "2"\nsha256 = "y"\nlicense = "MIT"\n\n[go]\nurl = "https://g"\n'
            'revision = "3"\nsha256 = "z"\n')
        text = outdated.rewrite(text, 'c', 'https://c2', '4', 'w',
                                'the revision nvim-treesitter pins')
        text = outdated.rewrite(text, 'nvim-treesitter (queries)', 'https://n', '5', 'v', '')
        self.assertEqual(text, (
            '# header\n\n[query-sources.nvim-treesitter]\nurl = "https://n"\nrevision = "5"\n'
            'sha256 = "v"\n\n[c]\n# the revision nvim-treesitter pins\nurl = "https://c2"\n'
            'revision = "4"\nsha256 = "w"\nlicense = "MIT"\n\n[go]\nurl = "https://g"\n'
            'revision = "3"\nsha256 = "z"\n'))


if __name__ == '__main__':
    unittest.main()
