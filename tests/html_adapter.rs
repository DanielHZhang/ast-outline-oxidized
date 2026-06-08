mod common;

use ast_outline_oxidized::core::KIND_HTML_ELEMENT;
use common::{find_decl, parse_temp};

#[test]
fn html_collects_elements_and_asset_imports() {
  let parsed = parse_temp(
    "index.html",
    "<!doctype html>\n<html>\n<head><link rel=\"stylesheet\" href=\"styles.css\"></head>\n<body><main id=\"app\" class=\"page home\"><script src=\"app.js\"></script></main></body>\n</html>\n",
  );

  assert_eq!(parsed.language, "html");
  assert!(parsed.imports.iter().any(|import| import.contains("styles.css")));
  assert!(parsed.imports.iter().any(|import| import.contains("app.js")));
  let main = find_decl(&parsed.declarations, "main#app.page.home").unwrap();
  assert_eq!(main.kind.as_str(), KIND_HTML_ELEMENT);
}
