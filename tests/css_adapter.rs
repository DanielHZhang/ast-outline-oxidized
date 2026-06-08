mod common;

use ast_outline_oxidized::core::{KIND_AT_RULE, KIND_RULE};
use common::{find_decl, parse_temp};

#[test]
fn css_collects_selectors_and_at_rules() {
  let parsed = parse_temp(
    "styles.css",
    ".card, #hero { color: red; }\n\n@media (max-width: 600px) {\n  .card { color: blue; }\n}\n",
  );

  assert_eq!(parsed.language, "css");
  assert_eq!(
    find_decl(&parsed.declarations, ".card").unwrap().kind.as_str(),
    KIND_RULE
  );
  assert!(
    parsed
      .declarations
      .iter()
      .any(|declaration| declaration.kind.as_str() == KIND_AT_RULE && declaration.name == "media")
  );
}
