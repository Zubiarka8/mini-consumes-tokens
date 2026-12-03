//! Literals worth an exact-text search: each run of an element's
//! own text and each reader-facing attribute (`title`, `alt`,
//! `placeholder`, `aria-label`), with character references decoded. Script
//! and style bodies, ids, classes and URLs are not text.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::QueryScope;
use mct_lang_html::HtmlParser;

const SOURCE: &str = r#"<!DOCTYPE html>
<html>
<body>
  <form id="cart" class="cart-form" action="/cart/checkout">
    <p title="Items waiting in your cart">Your cart is empty &amp; ready
      for new items</p>
    <p>Click <b>the green button</b> to finish your order</p>
    <input placeholder="Enter a discount code" name="discount_code">
    <img src="/img/empty-cart.png" alt="An empty shopping cart">
  </form>
  <script>console.log("script text is code, not page text");</script>
</body>
</html>
"#;

#[test]
fn visible_text_is_literals() {
    let parsed = mct_corpus::parse_source(&HtmlParser, "src/cart.html", "HTML", SOURCE);
    let literals: Vec<(&str, u32)> = parsed
        .literals
        .iter()
        .map(|l| (l.text.as_str(), l.line))
        .collect();
    assert_eq!(
        literals,
        [
            ("Your cart is empty & ready for new items", 5),
            ("Items waiting in your cart", 5),
            ("to finish your order", 7),
            ("the green button", 7),
            ("Enter a discount code", 8),
            ("An empty shopping cart", 9),
        ]
    );
}

#[test]
fn an_exact_phrase_finds_the_text() {
    let root = std::env::temp_dir().join(format!("mct-html-literals-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/cart.html"), SOURCE).unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(HtmlParser));
    let hits: Vec<String> = index
        .search_literals("cart is empty & ready", QueryScope::default())
        .unwrap()
        .into_iter()
        .map(|h| format!("{}:{} {:?}", h.relative_path, h.line, h.symbol))
        .collect();
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(hits, ["src/cart.html:5 Some((\"cart\", \"element\"))"]);
}
