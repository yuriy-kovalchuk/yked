# Compressed grammars: many languages in one small binary

**Status: phases 0–2 done, phase 4's first batch done and phase 3 partly (results in section
9).** Resume at section 9, phase 3: move the 15 older languages to nvim-treesitter's rules. Measurements were taken on 2026-12-06 on Linux arm64 (the numbers are close
on every target: the data is the same).
Delete this file when the work is finished, as `PLAN.md` says for finished items.

## 1. The problem

Every language yked highlights is a tree-sitter grammar compiled into the binary. Grammars are
large, and the binary grows with each one:

| Build | Size |
|---|---:|
| yked today, 14 languages | 15.6 MB |
| the same build without any `lang-*` feature | 8.0 MB |
| **the 14 grammars** | **7.6 MB** |

Adding the ~46 most common languages the same way would make yked about **72 MB**. Some useful
languages have no grammar crate at all (Nim), so today they cannot be added.

## 2. Constraints (decided, not to reopen)

- **One binary, nothing loaded at runtime.** The user ruled out downloading or building
  grammars on the user's machine and loading them as shared libraries (the Neovim /
  nvim-treesitter way). The Linux releases are fully static musl binaries
  (`.github/workflows/ci.yml`, cargo-zigbuild), and a static binary cannot `dlopen` anyway.
- **Keep tree-sitter.** Its ecosystem (342 grammars in nvim-treesitter) is the reason to use it;
  syntax objects (`if` / `ic`), folds and injections depend on its trees.
- **No new dependency without the user's OK** (AGENTS.md rule 7). Section 7 lists the ones
  this needs.

## 3. The finding that makes it possible

A grammar is mostly **parse tables**: big C arrays, stored uncompressed so the parser can index
them directly. They are almost all zeros and repeated rows, so they compress extremely well.
Only the lexer (`ts_lex`, `ts_lex_keywords`) and the external scanner are code, and they are
small.

Measured on 46 of the most common grammars (section 11 has the method), compiled at the
revisions nvim-treesitter pins (commit `1a4f47b`, 2026-10-10):

| | MB |
|---|---:|
| code (lexers, scanners) | 2.36 |
| table data | 61.19 |
| **raw total** | **63.55** |
| code + tables compressed with deflate (level 9) | 7.16 |
| code + tables compressed with zstd (level 19) | 5.45 |

So all 46 languages fit in about **15 MB total yked with deflate, 13.5 MB with zstd**, about
what yked weighs today with 14.

Per grammar (MB; "deflate" and "zstd" are code + compressed tables):

| Grammar | Code | Tables | Raw | Deflate | Zstd |
|---|---:|---:|---:|---:|---:|
| sql | 0.05 | 10.50 | 10.55 | 0.79 | 0.45 |
| nim | 0.09 | 5.44 | 5.53 | 0.48 | 0.28 |
| kotlin | 0.13 | 5.38 | 5.52 | 0.48 | 0.30 |
| cpp | 0.13 | 5.19 | 5.32 | 0.51 | 0.35 |
| c_sharp | 0.08 | 5.00 | 5.08 | 0.36 | 0.25 |
| ocaml | 0.08 | 4.50 | 4.58 | 0.43 | 0.30 |
| scala | 0.18 | 3.67 | 3.85 | 0.57 | 0.46 |
| haskell | 0.04 | 3.63 | 3.67 | 0.29 | 0.21 |
| julia | 0.10 | 2.42 | 2.52 | 0.31 | 0.24 |
| ruby | 0.07 | 1.94 | 2.01 | 0.20 | 0.16 |
| tsx | 0.03 | 1.35 | 1.38 | 0.15 | 0.12 |
| typescript | 0.03 | 1.32 | 1.35 | 0.14 | 0.11 |
| elixir | 0.08 | 1.26 | 1.34 | 0.20 | 0.17 |
| bash | 0.16 | 1.13 | 1.29 | 0.30 | 0.27 |
| dart | 0.03 | 1.08 | 1.10 | 0.12 | 0.10 |
| rust | 0.03 | 1.04 | 1.07 | 0.12 | 0.10 |
| php | 0.04 | 0.99 | 1.03 | 0.13 | 0.10 |
| groovy | 0.06 | 0.75 | 0.82 | 0.14 | 0.12 |
| zig | 0.02 | 0.64 | 0.66 | 0.06 | 0.05 |
| c | 0.07 | 0.53 | 0.60 | 0.12 | 0.11 |
| r | 0.01 | 0.45 | 0.46 | 0.05 | 0.04 |
| python | 0.02 | 0.42 | 0.44 | 0.07 | 0.06 |
| erlang | 0.07 | 0.35 | 0.42 | 0.10 | 0.09 |
| java | 0.02 | 0.38 | 0.40 | 0.05 | 0.05 |
| javascript | 0.03 | 0.37 | 0.39 | 0.06 | 0.05 |
| markdown | 0.14 | 0.22 | 0.36 | 0.16 | 0.16 |
| markdown_inline | 0.15 | 0.20 | 0.36 | 0.18 | 0.18 |
| go | 0.01 | 0.20 | 0.21 | 0.04 | 0.04 |
| yaml | 0.02 | 0.16 | 0.19 | 0.05 | 0.04 |
| make | 0.03 | 0.11 | 0.14 | 0.05 | 0.05 |
| scss | 0.07 | 0.05 | 0.13 | 0.08 | 0.08 |
| css | 0.07 | 0.05 | 0.12 | 0.08 | 0.08 |
| hcl | 0.01 | 0.08 | 0.09 | 0.02 | 0.02 |
| nix | 0.02 | 0.06 | 0.08 | 0.03 | 0.02 |
| proto | 0.05 | 0.03 | 0.08 | 0.06 | 0.05 |
| cmake | 0.01 | 0.06 | 0.07 | 0.02 | 0.02 |
| graphql | 0.02 | 0.03 | 0.05 | 0.03 | 0.03 |
| lua | 0.01 | 0.04 | 0.05 | 0.01 | 0.01 |
| diff | 0.04 | 0.01 | 0.05 | 0.04 | 0.04 |
| dockerfile | 0.02 | 0.03 | 0.05 | 0.02 | 0.02 |
| xml | 0.02 | 0.03 | 0.05 | 0.02 | 0.02 |
| svelte | 0.01 | 0.03 | 0.04 | 0.02 | 0.02 |
| vue | 0.01 | 0.02 | 0.03 | 0.01 | 0.01 |
| toml | 0.01 | 0.01 | 0.02 | 0.01 | 0.01 |
| html | 0.01 | 0.01 | 0.02 | 0.01 | 0.01 |
| json | 0.00 | 0.00 | 0.01 | 0.00 | 0.00 |

Not measured: **Swift and Perl**. Their repositories ship no generated `parser.c`; making one
runs the grammar's `grammar.js` (`tree-sitter generate`), which was not done. Guess: 0.5–1 MB
compressed together.

Other measurements:

- **Decompressing on first use** (zlib, same order as `miniz_oxide`): SQL 10.5 MB in 15.6 ms,
  Nim 6.6 ms, C++ 7.3 ms, Rust 1.4 ms, Python 0.6 ms. Once per language per run.
- **Repo weight.** The 46 grammars' `parser.c` files are **370 MB** (19 MB gzipped), too much to
  commit. Without the moved tables (section 5.3) they are **9.6 MB** (1.0 MB gzipped).
- **The calibration holds:** TypeScript (2.73 MB), Bash (1.29 MB) and Rust (1.07 MB) measured
  here match the sizes measured from yked's own build.

## 4. Alternatives considered and rejected

| Alternative | Why not |
|---|---|
| Grammars as shared libraries, built or downloaded on the user's machine (Neovim, Helix) | Breaks the one-binary rule; static musl binaries cannot load them. |
| WASM grammars (Zed) | Needs the wasmtime runtime, far larger than the grammars it would save. |
| Lezer (CodeMirror) | Compact by design, but JavaScript only, and every grammar must be rewritten; its tree-sitter importer only works for trivial grammars. |
| TextMate / sublime-syntax regex grammars (syntect) | Small, but they only colour text: no tree, so no syntax objects, folds by structure or correct nesting. |
| Hand-written parsers | Months per language. |
| Compressing the whole executable (UPX) | Unreliable on macOS arm64, triggers antivirus false positives, and decompresses everything at every start. |
| Optimising grammars for size (`opt-level = "s"`) | The size is data, not code; it barely changes. |
| `tree-sitter-nim` 0.1.0 on crates.io | Not the real grammar: 100 KB `parser.c` against 41 MB, no external scanner (Nim's indentation cannot parse without one), no highlight query. |

Prior art for this design: **gotreesitter** (Go, 2026) extracts the tables from upstream
`parser.c` files, stores them as compressed blobs and loads them on first use; it ships 206
grammars that way. Tree-sitter itself compressed its tables once already (PR #334, the
"small parse table": 50–75 % smaller), so the remaining redundancy is in what it still stores
plainly.

## 5. Design

### 5.1 Overview

```
            maintainer, when a grammar is added or bumped              every cargo build
 ┌───────────────────────────────────────────────────────────┐   ┌──────────────────────────┐
 grammar repo @ pinned rev                                        build.rs (cc)
   src/parser.c ──► dump: compile a harness that #includes   ─┐     compiles each enabled
   src/scanner.c      parser.c and writes each big table's    │     grammar's stripped
                      bytes                                   │     parser.c + scanner.c
                   ──► strip: the same tables become          │
                      uninitialised arrays (no file space)    │   yked binary
                   ──► compress the dumped bytes ─────────────┤     include_bytes!(tables.zst)
                   ──► check: fill + compare round trip       │     first use of a language:
   committed: grammars/<lang>/{parser.c, scanner.c,           │       inflate into the arrays,
              tables.zst, LICENSE, queries/...}  ◄──────────────┘       then hand tree-sitter
                                                                      the language
```

Two separate steps, on purpose:

1. **Packing** (a maintainer tool, run rarely) does everything fragile: fetching, running the
   C dump harness, rewriting `parser.c`, compressing, checking. Its output is committed.
2. **Building** (`cargo build`) stays simple and offline: compile small C files, embed blobs.
   It runs no downloaded code, needs no network, and cross-compiles as it does today.

### 5.2 How a generated grammar is laid out (what the tools rely on)

From a real `parser.c` (Nim, ABI 14; checked against 46 grammars):

- `#define LANGUAGE_VERSION 14`, `STATE_COUNT`, `LARGE_STATE_COUNT`, `SYMBOL_COUNT`, ...
- Enums for symbols (`sym_identifier`, ...), fields and external tokens.
- Tables, each declared at column 0 and ended by a line that is exactly `};`:
  - `static const uint16_t ts_parse_table[LARGE_STATE_COUNT][SYMBOL_COUNT] = {` (Nim: lines
    34,661–759,740, the largest by far)
  - `static const uint16_t ts_small_parse_table[] = {` (lines 759,740–980,520)
  - `static const uint32_t ts_small_parse_table_map[] = {`
  - `static const TSParseActionEntry ts_parse_actions[] = {`
  - `static const TSLexMode ts_lex_modes[STATE_COUNT] = {` (ABI 15: `TSLexerMode`)
  - `static const TSStateId ts_primary_state_ids[STATE_COUNT] = {`
  - smaller ones: `ts_symbol_names` (strings: pointers), `ts_field_names` (pointers),
    `ts_symbol_metadata`, `ts_field_map_slices`, `ts_field_map_entries`, `ts_alias_sequences`,
    `ts_non_terminal_alias_map`, `ts_external_scanner_states`, `ts_external_scanner_symbol_map`.
- Code: `static bool ts_lex(TSLexer *lexer, TSStateId state)`, `ts_lex_keywords`.
- The entry point builds a `static const TSLanguage language = { ... .parse_table =
  &ts_parse_table[0][0], .small_parse_table = ts_small_parse_table, ... }` and returns it from
  `TS_PUBLIC const TSLanguage *tree_sitter_nim(void)`.
- Variants to handle:
  - **ABI 13 grammars declare tables without `const`** (`static uint16_t ts_parse_table[...]`:
    seen in scss and graphql);
  - ABI 15 renames some types and adds fields (`TSLexerMode`, reserved words, metadata);
  - the parse table is two-dimensional, the others one-dimensional, some with `[]` sizes.

### 5.3 Which tables move

Move a table only when **all** hold:

1. It is in the list: `ts_parse_table`, `ts_small_parse_table`, `ts_small_parse_table_map`,
   `ts_parse_actions`, `ts_lex_modes`, `ts_primary_state_ids` (add others only after measuring).
2. Its element type holds no pointers (all of these are fixed-width integers or structs of them).
3. It is larger than a threshold (start with 4 KB): tiny grammars (JSON) keep theirs, so their
   code path stays the plain one.

Everything else stays as generated. In the measurement, cutting these six out of the 46
`parser.c` files leaves 9.6 of their 370 MB of source (section 3).

### 5.4 The packing tool

`tools/grammars/pack.py`, run with `make grammars` (all) or `make grammars GRAMMAR=nim` (one;
not `LANG`, the shell's locale), which first runs its tests (`make grammars-test`). It is not
part of yked's build or binary. Python with its standard library only (`tomllib`, `tarfile`,
`hashlib`, `urllib`), so it adds no dependency: a Rust tool would have needed crates for TOML,
HTTP and tar. It reads ELF object files itself, so it needs no `readelf` or `objcopy`; on
macOS, `CC="zig cc -target aarch64-linux-musl"` gives it ELF objects. Steps per grammar in the
lock file:

1. **Fetch** the grammar repository archive at the pinned revision into a cache folder outside
   the repo (`target/grammar-sources/`), and check its SHA-256 against the lock file.
2. **Locate and copy** every file of `src/` under each of the lock file's `parsers` folders
   (TypeScript: `typescript/`, `tsx/`; Markdown: `tree-sitter-markdown/`,
   `tree-sitter-markdown-inline/`) but `parser.c` and the JSON, plus any file a quoted
   `#include` reaches outside `src/` (TypeScript's `../../common/scanner.h`), at the same paths
   as in the repository, so every relative include keeps working; one outside the repository
   is refused. YAML's scanner includes `schema.core.c` through a macro, which is why all of
   `src/` is copied. A C++ scanner (`scanner.cc`) is refused: yked compiles C.
   No `parser.c` (Swift, Perl): stop with a message; generating it runs the grammar's own
   JavaScript, which needs a separate decision (section 10).
3. **Dump, without running anything.** Compile `parser.c` with the host C compiler and
   `-fdata-sections`: each table then gets a section of its own (`.rodata.ts_parse_table`, or
   `.data.ts_parse_table` for ABI 13), and `objcopy -O binary --only-section=...` reads its
   bytes out. The C compiler evaluates every macro, enum and designated initializer, so no C
   parsing is needed, and no code from the grammar is executed. A table whose section has
   relocations holds pointers and is refused. (`tools/grammars/pack.py` does this; an earlier idea,
   compiling and running a harness that `#include`s `parser.c`, would execute downloaded code.)
   Layout: every yked target (macOS arm64, Linux arm64 and x86_64) is little-endian with the
   same sizes and alignment for these types, so the host's bytes are every target's bytes. The
   tool refuses to run on a big-endian host.
4. **Strip.** Copy `parser.c`, and replace each moved table's declaration up to its closing
   `};` with an uninitialised, writable array of the same element type, its size written so the
   C compiler works out the count, and an assertion that it matches the dump:
   `static uint16_t ts_small_parse_table[583352 / sizeof(uint16_t)];` and
   `_Static_assert(sizeof(ts_small_parse_table) == 583352, "...");`. It is zero-initialised (`.bss`): no space in
   the binary and, until it is written, none in memory either. Then append an accessor that
   tells the loader where each table lives:
   ```c
   struct yked_table { void *data; unsigned long len; };
   const struct yked_table yked_tables_nim[] = {
       { ts_parse_table, sizeof ts_parse_table },
       { ts_small_parse_table, sizeof ts_small_parse_table },
       /* ... same order as the dump ... */
   };
   const unsigned long yked_tables_nim_count = 6;
   ```
   The `TSLanguage` initializer is untouched: it already points at these arrays.
   Accept both `static const T name` and `static T name` (ABI 13), and refuse a grammar whose
   moved tables are not found (a new generator format): never guess.
5. **Compress** the concatenated dump into `tables.zst` (`zstd -19`; section 7).
6. **Check:** compile the stripped `parser.c` too, and compare the two objects section by
   section: every section's bytes and relocations (by symbol name) must be identical, except
   that the moved tables are now empty (`.bss`) and of the same size, and the accessor is new.
   With the tables' bytes taken from the original object, the grammar yked builds is then the
   original, which is stronger than comparing parse trees and runs no grammar code. The
   `_Static_assert`s also catch a size at compile time, and `fill` refuses a blob whose length
   is not the tables' total. All 17 parsers of phase 1 pass it at `-O2`: the compiler did not
   fold any value of the `const` tables into the code.
7. **Write** `grammars/<lang>/`: the stripped `parser.c`, `scanner.c`, the `tree_sitter/`
   headers, `tables.zst`, the grammar's `LICENSE`, and the queries (section 5.7).

### 5.5 The lock file

`grammars/grammars.toml`, the only place a grammar's origin is written. One entry per
repository (its header explains the fields):

```toml
[query-sources.nvim-treesitter]          # where "nvim-treesitter:<path>" queries come from
url = "https://github.com/nvim-treesitter/nvim-treesitter"
revision = "1a4f47b03dfe92d28de7d5654c67327ef008c9e6"
sha256 = "..."

[nim]
url = "https://github.com/alaviss/tree-sitter-nim"
revision = "ac72ba30d16edf0be021588a9301ede4accd6cf4"   # the same pin as nvim-treesitter
sha256 = "..."                                          # of GitHub's archive; empty: printed
license = "MPL-2.0"
parsers = ["."]                                         # folders holding src/parser.c
queries = ["nvim-treesitter:runtime/queries/nim/highlights.scm"]
```

The ABI is read from `parser.c` and checked against what tree-sitter 0.27 loads (13–15).

The 14 languages yked had as crates are pinned to the commit each crate was published from (its
`.cargo_vcs_info.json`), with the query files the crate's constants read, so phase 2 swaps in
exactly the same grammars. Two exceptions, noted in the lock file: tree-sitter-rust 0.24.2
records a commit that is not on GitHub, so it is pinned to its tag `v0.24.2` (its files are
identical to the crate's); tree-sitter-containerfile 0.9.2's crate has a `parser.c` generated
again for ABI 15 when it was published, while its tag has the ABI 14 one of the same grammar.
Every other file of the 13 is byte-identical to its crate. New languages start from
nvim-treesitter's pins (`lua/nvim-treesitter/parsers.lua`; section 11's script reads them).

### 5.6 Building and loading

**`build.rs`** (yked's, new): for each `lang-*` feature that is on
(`CARGO_FEATURE_LANG_NIM`, ...), compile `grammars/<lang>/parser.c` and its scanner with the
`cc` crate, with `grammars/<lang>/` as include path, into one static library. Symbols cannot
collide: everything is `static` except `tree_sitter_<lang>`,
`tree_sitter_<lang>_external_scanner_*` and the new `yked_tables_<lang>*`, which carry the
language's name. Stripped files compile much faster than today's crates (no giant
initializers).

**Rust side**, a new `src/syntax/grammars.rs` (names illustrative):

```rust
extern "C" {
    fn tree_sitter_nim() -> *const ();
    static yked_tables_nim: [Table; 0];   // read with the count
    static yked_tables_nim_count: c_ulong;
}

#[repr(C)]
struct Table { data: *mut u8, len: c_ulong }

/// Nim's grammar: its tables are inflated into place the first time.
pub fn nim() -> tree_sitter::Language {
    static FILLED: Once = Once::new();
    FILLED.call_once(|| unsafe {
        fill(include_bytes!("../../grammars/nim/tables.zst"), tables(&yked_tables_nim, yked_tables_nim_count))
    });
    unsafe { tree_sitter_language::LanguageFn::from_raw(tree_sitter_nim) }.into()
}
```

- `fill` inflates the blob straight into each table in order (no intermediate buffer), and
  panics if the total length does not match the sum of the tables' `len`: the blob and the
  stripped C come from the same packing run, so a mismatch is a build mistake, caught by tests.
- A macro writes one such function per language; `language.rs` gets
  `grammar: grammars::nim`.
- `Once` makes the first use thread-safe; after it the arrays are only read.
- Memory: a language never opened costs nothing (its `.bss` pages are never touched); one opened
  costs its raw table size, as today.
- First-use delay: 0.6–16 ms (section 3). `Grammar::shared` in `src/syntax/mod.rs` already
  caches the compiled grammar per run.

### 5.7 Highlight queries

Today each language's rules come from its crate (`tree_sitter_rust::HIGHLIGHTS_QUERY`), which is
the grammar repository's own `queries/highlights.scm`. Without the crates they must be vendored.
Two sources:

1. **The grammar repository's own queries.** Same behaviour as today
   (`later_rules_win: false` for most). Some grammars have none, or poor ones.
2. **nvim-treesitter's queries** (Apache-2.0; 5 MB for all languages, text, compresses well).
   What LazyVim shows, so the colours match it (`later_rules_win: true`). They need features
   yked does not have yet; counted over all of nvim-treesitter's `highlights.scm` files:
   - `; inherits: ecma, jsx` first lines (34 languages): concatenate the parents' rules first.
   - predicates: `#any-of?` 361 uses, `#eq?` 245, `#match?` 44 (the `tree-sitter` crate handles
     these), **`#lua-match?` 302** (Lua patterns: translate to regex when packing, or implement
     the matcher), `#set!` 158 (mostly `priority`: use `property_settings`, as injections
     already do in `src/syntax/mod.rs`), `#has-ancestor?` 19, `#not-has-parent?` 6,
     `#not-has-ancestor?` 6, `#has-parent?` 2, `#contains?` 1 (general predicates: implement),
     `#offset!` 15 (a directive: ranges, mostly in injections).
   - capture names like `@variable.member`, `@keyword.function`, `@function.method.call`: check
     each against `STYLES` in `src/ui/theme.rs` (the longest prefix wins, so most already map).

Plan: phase 2 keeps option 1 (no behaviour change while the mechanism changes); phase 3
switches language by language to option 2. Queries live in `grammars/<lang>/queries/` and are
embedded with `include_str!`, compressed too if their total matters (measure; probably not).

### 5.8 What changes in the code

- `Cargo.toml`: the 14 `tree-sitter-*` grammar dependencies go; `lang-*` features stay (now
  empty, read by `build.rs`); `cc` as a build-dependency; the decompressor (section 7).
  `tree-sitter` and `tree-sitter-language` stay.
- `build.rs`: new (section 5.6).
- `src/syntax/language.rs`: `grammar:` points at the new functions, `highlights:` at the
  vendored queries; the header's "Adding one" note changes.
- `src/syntax/grammars.rs`: new (section 5.6).
- `grammars/`: new; `tools/grammars/`: new; `Makefile`: `make grammars`, `make grammars-test`.
- AGENTS.md section 6.4 ("Add syntax highlighting for a language"): rewritten for the new way:
  add an entry to `grammars.toml`, run `make grammars`, add the `lang-*` feature and the
  `language.rs` entry, icon, test.
- `make check-features` keeps building each `lang-*` alone.

## 6. Repository layout after the change

```
grammars/
  grammars.toml              lock file (5.5)
  LICENSES.md                which license covers which folder (8)
  nim/                       written by `make grammars`, at the repository's own paths
    src/parser.c             stripped (5.4 step 4)
    src/tables.zst           compressed tables
    src/scanner.c, src/tree_sitter/{parser.h, alloc.h, array.h}
    LICENSE.txt, LICENSES/   the grammar's licence files
    queries/highlights.scm, queries/nvim-treesitter.LICENSE
  typescript/
    typescript/src/..., tsx/src/..., common/scanner.h, queries/..., LICENSE
  rust/ ...
tools/grammars/pack.py       the packing tool (5.4), test_pack.py its tests
build.rs
src/syntax/grammars.rs
```

Expected weight for 46 grammars: about 9.6 MB of stripped C (1 MB in git) plus 5–7 MB of blobs
(they are compressed already, so git stores them as they are).

## 7. Dependencies to approve

| Crate | Why | Note |
|---|---|---|
| `cc` (build-dependency) | compile the vendored C | Already compiled today: every grammar crate and `tree-sitter` use it. |
| `ruzstd` 0.9.1, `default-features = false, features = ["std"]` (zstd, pure Rust) | unpack the tables | **Chosen in phase 0** over `miniz_oxide` (deflate): Nim's blob is 195 KB against 395 KB, and the binary grew 0.44 MB against 0.56 MB, for 6.5 ms against 4.5 ms on first use. On 46 languages zstd saves about 1.5 MB. Without its `hash` feature it does not verify zstd's checksum; the blob is compiled into the binary, and `fill` checks its length. |
| `tree-sitter-language` 0.1.9 | turn `tree_sitter_<lang>` into a `tree_sitter::Language` | Already compiled through every grammar crate; `tree_sitter` does not re-export `LanguageFn`. |
| removed: 14 `tree-sitter-*` grammar crates | replaced by `grammars/` | Fewer dependencies in the end. |

The packing tool's own dependencies (an HTTP client or `curl`, `sha2`, `toml`) belong to the
tool only, not to yked's binary; it can also shell out to `curl` and `sha256sum`, as yked
shells out to `git`.

## 8. Licences

Grammars are MIT or Apache-2.0, a few MPL-2.0 (Nim). MPL-2.0 is per file: the files stay under
it, unmodified apart from the table stripping (state that in `grammars/LICENSES.md`; the
stripped file is a modification and stays MPL-2.0). nvim-treesitter's queries are Apache-2.0:
keep its `LICENSE` with them. Today's grammar crates carry the same notice obligations, so
shipping licences does not get harder; consider listing them in the release notes or an
`yked --licenses` output (decide in section 10).

## 9. Phases

Each phase ends with `make check` green and is usable on its own.

### Phase 0: prototype with Nim (answers the open numbers)

1. By hand (no tool yet): download alaviss/tree-sitter-nim at `ac72ba3`, dump, strip, compress,
   following 5.4.
2. Put it in `grammars/nim/`, add `build.rs`, `grammars.rs` with `fill`, and a `lang-nim`
   entry in `language.rs` using the grammar's own `queries/highlights.scm` (186 lines) or
   nvim-treesitter's (926 lines; needs 5.7's features, so probably the grammar's own first).
3. Measure and write down here: binary size with and without `lang-nim` (expected: +0.5 MB with
   deflate, against +5.8 MB uncompressed), first-use time in a release build, memory after
   opening a `.nim` file.
4. Test: a `.nim` file highlights keywords and strings (AGENTS.md 6.4 step 7).
5. Go / no-go with the user.

**Results (done 2026-12-06):**

- `grammars/nim/` packed by hand (the script phase 1 grew into `tools/grammars/pack.py`): `parser.c` 41 MB → 276 KB, six tables
  (5,683,632 bytes) → `tables.zst` 199,181 bytes. They sit in `.bss`: no file space.
- Release binary: 15.13 MB without Nim, **15.57 MB with it (+0.44 MB, zstd)**; with deflate it
  was 15.69 MB (+0.56 MB). Uncompressed, Nim would have added about 5.6 MB.
- First use (release; the Nim grammar's tables unpacked and copied): **6.5 ms** with zstd,
  4.5 ms with deflate; free afterwards.
- Memory: the grammar's 5.4 MB of tables once a `.nim` file is opened, none before (they are
  `.bss` pages never touched); unpacking briefly holds a second copy.
- Highlighting: nvim-treesitter's `highlights.scm`, `later_rules_win: true`. Checked on screen:
  keywords, procs, types, strings, numbers, constants and comments. Its two `#has-ancestor?`
  rules apply everywhere until phase 3 implements the predicate. A module's first-line `##`
  doc comment is not coloured as one (the one inside a `proc` is): look at the query in
  phase 3.
- Code: `build.rs`, `src/syntax/grammars.rs` (`fill`, `unpack`, `nim()`), the `language.rs`
  entry, the icon, `grammars/LICENSES.md`. Tests: `fill` order and size check, Nim parses
  without errors, Nim highlighting.
- Not checked yet: the release cross-builds (cargo-zigbuild compiles the C for the musl
  targets with zig's `cc`, as it does the grammar crates today; CI will show).
- The same packing on the 14 crate grammars (exact crate versions, measured): their tables
  6.67 MB → 0.55 MB with zstd, their code 0.72 MB stays, their queries 27 KB (not worth
  compressing). Expected yked after phase 2: about **9.5 MB** with Nim, from 15.57 MB.
### Phase 1: the packing tool and the lock file

1. `tools/grammars/pack.py` doing 5.4 steps 1–7 from `grammars/grammars.toml`; `make grammars`
   (all) and `make grammars GRAMMAR=nim` (one).
2. Lock entries for the 14 current languages (pinned to their crates, 5.5) plus Nim.
3. The tool's own tests: a strip of a small fake `parser.c` (const and non-const tables, 1-D
   and 2-D); refusing a table in an unknown form and an ABI the runtime does not load; the
   object check catching a strip that changed anything else.

**Results (done 2026-12-06):**

- The tool and its 9 tests (`make grammars-test`): the above, plus a wrong or missing sha256,
  includes outside `src/` copied, and one outside the repository refused.
- `grammars/nim/` is now written by the tool, in the new layout (`nim/src/...`); its
  `tables.zst` is byte-identical to phase 0's hand-packed one.
- All 15 entries (17 parsers) pack and pass the object check, in 25 s from a warm cache;
  only Nim is committed: the 14 others are phase 2's first step. Their tables, as packed:
  6.34 MB → 0.49 MB.

### Phase 2: move the current 14 languages off their crates

1. `make grammars`, commit `grammars/`.
2. `language.rs` uses the vendored grammars and the grammars' own queries (unchanged rules).
3. Remove the 14 crates from `Cargo.toml`.
4. Every existing syntax test must pass unchanged (`every_language_parses_and_its_rules_compile`,
   the per-language highlight tests). Measure the binary: expected about 9.5 MB with Nim, from
   15.57 (the 14 grammars' tables 6.67 MB → 0.55 MB with zstd; their 0.72 MB of code stays).
5. `make check-features`; CI's three release targets build (cross-compiling the stripped C is
   the same as today).

**Results (done 2026-12-06):**

- Release binary **9.76 MB**, from 15.57 MB (15 languages in both). The 14 crates are gone from
  `Cargo.lock`; `tree-sitter` and `tree-sitter-language` remain.
- `grammars/`: 5.2 MB (3.4 MB of stripped `parser.c`, 0.7 MB of blobs).
- All 723 tests pass unchanged, Dockerfile's included (its grammar is the ABI 14 one, 5.5).
  Checked on screen: Rust, Markdown and a Rust block inside it.
- Every `lang-*` feature builds alone (`cargo check --no-default-features --features
  lang-X`, one by one: `cargo-hack` was not installed), and with none, clippy is clean.
- AGENTS.md's recipe for adding a language (6.4) now goes through `grammars.toml`.
- Not checked yet: CI's three release targets.

### Phase 3: nvim-treesitter queries

1. Implement what 5.7 lists: `inherits`, `#lua-match?`, `#set! priority`, the ancestor/parent
   predicates, `#offset!`.
2. Switch languages one at a time, each checked against LazyVim's colours on a sample file.

**Done with phase 4's batch (2026-12-06):** `#lua-match?` / `#not-lua-match?` (Lua patterns
translated to regexes when the rules load), Vim's `\c` in `#match?`, `#has-ancestor?`,
`#has-parent?` and their `not-` forms (checked while highlighting and finding injections),
`inherits` (the parent's files listed first in `language.rs`), `@spell` / `@nospell` /
`@_private` captures not drawn, and a capture-scoped `#set!` dropped. All in
`src/syntax/mod.rs`. Left: `#set! priority` (later rules winning approximates it), `#offset!`,
and moving the 15 older languages (Nim already uses these rules).

**Done (2026-12-06):** the older languages moved to these rules (Nim already used them). No
`#offset!` was needed: the only rules using it are commented out or on `@conceal`, which yked
does not draw; `#set! priority` stays approximated by later rules winning, and every query
compiles and its language's highlighting tests pass.

### Phase 4: more languages

Batches from section 3's table (most used first: C, C++, C#, Java, Kotlin, Ruby, PHP, Lua, SQL,
Zig, Elixir, Haskell, ...). Per language: lock entry, `make grammars`, `lang-*` feature,
`language.rs` entry (extensions, file names, aliases, `comment` as Neovim's `commentstring`),
icon (`src/ui/icons.rs`), a highlight test. Decide per language whether it is in `default`.

**First batch (done 2026-12-06):** C, C++, C#, Java, Kotlin, PHP, Ruby, Lua, SQL, Dart, Scala,
Zig, Elixir, Haskell, R, SCSS, Vue, Svelte, XML, GraphQL, HCL and Terraform, Protobuf, CMake,
Nix, Diff, Go templates, Jinja (Ansible's templates), INI, Java properties, SSH config, the git
files (config, commit message, ignore, attributes, rebase list), nginx, Starlark (Bazel), Just,
Hyprland's config, EditorConfig, Jsonnet, JSON5, pip requirements; `.env` is Bash (as in
LazyVim). All in `default`, pinned to the local nvim-treesitter's revisions, with its rules.

- Release binary **16.46 MB**, from 9.76 MB. The tables compress (2.6 MB of blobs for all 58
  parsers), but the lexers are code: 5.55 MB for all grammars. gitcommit alone is 1.66 MB (its
  lexer knows the text git writes in every language git is translated into); kept in
  `default` by decision.
- `grammars/`: 20 MB on disk (13.9 MB of stripped `parser.c`), 4.9 MB gzipped.
- Left out: Helm (its templates are `.yaml` files in a chart's `templates/`; yked picks a
  language by file name or extension only), Swift and Perl (no generated parser, section 10).
- Ansible playbooks and Kubernetes manifests are YAML, already highlighted.
- `make grammars-outdated` (`tools/grammars/outdated.py`) reports nvim-treesitter's current pins
  and each repository's newest commit: on the day, 23 grammars differed from nvim-treesitter's
  `main`. Updating is a separate step.

## 10. Open decisions

1. ~~deflate or zstd~~: zstd (`ruzstd`), decided in phase 0 (section 7).
2. **Which queries** per language (5.7), and when to switch.
3. **Swift and Perl:** generating their `parser.c` runs the grammar's `grammar.js` with
   `tree-sitter generate` (Node or the CLI's built-in JavaScript engine) on the maintainer's
   machine. Allow it in the packing tool (once per pin, output committed), or skip those two.
4. **Which languages are in `default`** (the release binary) once adding one costs ~0.1 MB.
5. **Licences in the release:** a `LICENSES` file in the archive, or `yked --licenses`.
6. **Where `grammars.toml` pins come from:** follow nvim-treesitter's lock file on each update,
   or pin independently.

## 11. Reproducing the measurements

Needs `cc`, `size`, `objcopy`, `zstd`, `python3` and a checkout of nvim-treesitter (LazyVim keeps
one in `~/.local/share/nvim/lazy/nvim-treesitter`; read only).

1. Read the pins (`registry.py <parsers.lua> "<languages>"`, writes `lang url rev location
   OK|GEN`):
   ```python
   import re, sys
   s = open(sys.argv[1]).read()
   for lang in sys.argv[2].split():
       m = re.search(r'\n  ' + re.escape(lang) + r' = \{\n    install_info = \{(.*?)\n    \}', s, re.S)
       if not m:
           print(lang, 'MISSING'); continue
       b = m.group(1)
       get = lambda k: (re.search(k + r" = '([^']*)'", b) or [None, ''])[1]
       print(lang, get('url'), get('revision'), get('location') or '.',
             'GEN' if 'generate = true' in b else 'OK')
   ```
2. Download each `url/archive/<revision>.tar.gz` (GitHub) into `src/<lang>/`.
3. Compile and split (`measure.py <work dir>`): for each grammar, `cc -O2 -fPIC -c` its
   `parser.c` and scanner; `size -A` gives `.text*` (code) and `.rodata*` + `.data*` (tables);
   `objcopy -O binary -j '.rodata*' -j '.data*'` extracts the tables, which are compressed with
   zlib level 9 and `zstd -19`.
4. The languages measured: c cpp c_sharp java kotlin swift go rust python javascript typescript
   tsx php ruby lua bash html css scss json yaml toml markdown markdown_inline sql dockerfile
   make cmake zig nim elixir erlang haskell ocaml scala dart r julia perl vue svelte graphql hcl
   nix xml diff proto groovy.
