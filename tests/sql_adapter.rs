mod common;

use ast_outline_oxidized::core::{KIND_FIELD, KIND_TABLE, KIND_VIEW};
use common::{find_decl, parse_temp};

#[test]
fn sql_collects_tables_views_and_columns() {
  let parsed = parse_temp(
    "schema.sql",
    "CREATE TABLE users (\n  id INTEGER PRIMARY KEY,\n  name TEXT\n);\n\nCREATE VIEW active_users AS SELECT * FROM users;\n",
  );

  assert_eq!(parsed.language, "sql");
  let users = find_decl(&parsed.declarations, "users").unwrap();
  assert_eq!(users.kind.as_str(), KIND_TABLE);
  assert_eq!(find_decl(&users.children, "id").unwrap().kind.as_str(), KIND_FIELD);
  let view = find_decl(&parsed.declarations, "active_users").unwrap();
  assert_eq!(view.kind.as_str(), KIND_VIEW);
}
