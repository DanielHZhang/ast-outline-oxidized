mod common;

use ast_outline_oxidized::core::{KIND_MIXIN, KIND_RULE};
use common::{find_decl, parse_temp};

#[test]
fn scss_collects_rules_and_sass_at_rules() {
  let parsed = parse_temp(
    "_components.scss",
    "@mixin centered { display: flex; }\n.button { @include centered; }\n",
  );

  assert_eq!(parsed.language, "scss");
  assert_eq!(
    find_decl(&parsed.declarations, "mixin").unwrap().kind.as_str(),
    KIND_MIXIN
  );
  assert_eq!(
    find_decl(&parsed.declarations, ".button").unwrap().kind.as_str(),
    KIND_RULE
  );
}
