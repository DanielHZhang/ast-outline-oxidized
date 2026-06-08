mod common;

use ast_outline_oxidized::core::KIND_YAML_KEY;
use common::{find_decl, parse_temp};

#[test]
fn yaml_outline_handles_quoted_keys() {
  let parsed = parse_temp(
    "config.yaml",
    "service:\n  \"quoted-key\": true\n  'single.key': value\n  items:\n    - name: first\n",
  );

  assert_eq!(parsed.language, "yaml");
  assert_eq!(parsed.declarations[0].kind.as_str(), KIND_YAML_KEY);
  assert_eq!(parsed.declarations[0].name.as_str(), "service");
  assert!(find_decl(&parsed.declarations, "quoted-key").is_some());
  assert!(find_decl(&parsed.declarations, "single.key").is_some());
}
