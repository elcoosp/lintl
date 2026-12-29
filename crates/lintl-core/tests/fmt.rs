//! The `lintl fmt` layout contract (architecture §8.6, `crates/lintl-core/src/fmt.rs`).

use lintl_core::format_source;

#[test]
fn text_only_element_stays_inline() {
    let src = "<?php\nreturn <h2>{$title}</h2>;\n";
    assert_eq!(format_source(src).unwrap(), src);
}

#[test]
fn multi_child_element_breaks_children_onto_lines() {
    let src = "<?php\nreturn <div class=\"card\"><h2>{$title}</h2><p>Hello</p></div>;\n";
    let expected =
        "<?php\nreturn <div class=\"card\">\n    <h2>{$title}</h2>\n    <p>Hello</p>\n  </div>;\n";
    assert_eq!(format_source(src).unwrap(), expected);
}

#[test]
fn nested_elements_indent_two_spaces_per_level() {
    let src = "<?php\nfunction Card(string $title): Html\n{\n  return <div class=\"card\"><h2>{$title}</h2><p>Hello <b>world</b></p></div>;\n}\n";
    let expected = "<?php\nfunction Card(string $title): Html\n{\n  return <div class=\"card\">\n      <h2>{$title}</h2>\n      <p>\n        Hello\n        <b>world</b>\n      </p>\n    </div>;\n}\n";
    assert_eq!(format_source(src).unwrap(), expected);
}

#[test]
fn attributes_wrap_one_per_line_when_over_width() {
    let src = "<?php\nreturn <a class=\"very-long-class-name another-long-class third-long-class fourth-long-class\" href=\"/some/long/path/that/keeps/going/and/going\" rel=\"noopener\">link</a>;\n";
    let expected = "<?php\nreturn <a\n    class=\"very-long-class-name another-long-class third-long-class fourth-long-class\"\n    href=\"/some/long/path/that/keeps/going/and/going\"\n    rel=\"noopener\"\n  >\n    link\n  </a>;\n";
    assert_eq!(format_source(src).unwrap(), expected);
}

#[test]
fn fragments_break_like_elements() {
    let src = "<?php\nreturn <><b>one</b><i>two</i></>;\n";
    let expected = "<?php\nreturn <>\n    <b>one</b>\n    <i>two</i>\n  </>;\n";
    assert_eq!(format_source(src).unwrap(), expected);
}

#[test]
fn self_closing_and_void_elements_have_one_space_before_slash() {
    let src = "<?php\nreturn <div><img src=\"/a.png\"/><Badge name=\"new\"/></div>;\n";
    let expected =
        "<?php\nreturn <div>\n    <img src=\"/a.png\" />\n    <Badge name=\"new\" />\n  </div>;\n";
    assert_eq!(format_source(src).unwrap(), expected);
}

#[test]
fn raw_text_bodies_are_preserved_verbatim() {
    let src = "<?php\nreturn <script>if (a < b) {\n  run();\n}</script>;\n";
    assert_eq!(format_source(src).unwrap(), src);
}

#[test]
fn php_outside_roots_and_expressions_is_verbatim() {
    let src = "<?php\n// a comment with <div> that is not markup\n$str = \"<div>\";\nfunction render(array $items): Html\n{\n    return <ul>{$items} {$count}</ul>;\n}\n";
    assert_eq!(format_source(src).unwrap(), src);
}

#[test]
fn formatting_is_idempotent() {
    let inputs = [
        "<?php\nreturn <div class=\"card\"><h2>{$title}</h2><p>Hello <b>world</b></p></div>;\n",
        "<?php\nreturn <a class=\"very-long-class-name another-long-class third-long-class fourth-long-class\" href=\"/some/long/path/that/keeps/going/and/going\" rel=\"noopener\">link</a>;\n",
        "<?php\nreturn <>\n  <span>a</span>\n  <span>b</span>\n</>;\n",
        "<?php\nreturn <pre>  keep\n   this </pre>;\n",
    ];
    for input in inputs {
        let once = format_source(input).unwrap();
        let twice = format_source(&once).unwrap();
        assert_eq!(once, twice, "not idempotent for:\n{input}");
    }
}

#[test]
fn parse_errors_are_returned_and_nothing_is_formatted() {
    let src = "<?php\nreturn <div><span></div>;\n";
    assert!(format_source(src).is_err());
}

#[test]
fn whitespace_only_text_between_elements_is_dropped_when_breaking() {
    let src = "<?php\nreturn <div>  <span>a</span>   <span>b</span>  </div>;\n";
    let expected = "<?php\nreturn <div>\n    <span>a</span>\n    <span>b</span>\n  </div>;\n";
    assert_eq!(format_source(src).unwrap(), expected);
}
