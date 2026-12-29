# `lintl fmt` — the JSX layout formatter

Architecture §8.6: **deterministic, opinionated** (Prettier-like JSX layout;
PHP outside the JSX roots — and PHP expressions inside `{ … }` — is left
verbatim for PHP-CS-Fixer/Pint/Mago).

```sh
lintl fmt src/                    # print formatted sources to stdout
lintl fmt src/ --write            # rewrite each source in place
lintl fmt src/ --check            # CI gate: exit 1 + list files that differ
```

`--write` and `--check` are mutually exclusive. Default mode writes the
formatted source to stdout and touches no file. A file the scanner rejects
is refused untouched with its rendered diagnostics (exit 1); `--check`
writes nothing and prints one differing path per line on stdout.

## Layout contract

The layout budget is 80 columns including the root's indentation. Layout
continuation lines use the root's line indentation; when the root starts
after other PHP on its line (`return <div …>`), the continuation indent is
that line's indent plus two spaces.

- **Inline when it fits and is text/expression-only.** `<h2>{$title}</h2>`
  and `<p>Hello {$name}!</p>` stay on one line when the whole element fits.
- **Element/fragment children break onto their own lines**, two spaces per
  level from the opening tag; the closing tag aligns with the opening tag:

  ```php
  return <div class="card">
      <h2>{$title}</h2>
      <p>Hello</p>
    </div>;
  ```

- **Attributes stay on the opening-tag line when they fit**, otherwise one
  per line indented two spaces and the closing `>` (or `/>`) on its own
  line; only whitespace outside quotes and `{ … }` is collapsed.
- **Text children** use the compiler's own JSX whitespace normalization
  (§6.4); whitespace-only text between element children is dropped when the
  children break onto lines.
- **Expression children and attribute expressions** (`{ … }`) are copied
  byte-for-byte.
- **Raw-text elements** — `<script>`, `<style>`, `<textarea>`, `<pre>` —
  keep their body bytes verbatim.
- **PHP outside the JSX roots** is untouched, including strings and
  comments that look like markup.

The formatter reprints only outermost JSX roots (nested JSX inside a
`{ … }` expression stays as written) and is a fixed point:
`format(format(x)) == format(x)`. The contract is tested by
`crates/lintl-core/tests/fmt.rs` (11 tests) and the CLI contract by
`crates/lintl-cli/tests/fmt.rs` (5 tests).
