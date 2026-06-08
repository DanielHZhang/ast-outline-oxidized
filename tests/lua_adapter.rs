mod common;

use ast_outline_oxidized::core::KIND_FUNCTION;
use common::{find_decl, parse_temp};

#[test]
fn lua_collects_local_and_table_functions() {
  let parsed = parse_temp(
    "plugin.lua",
    "local function setup()\nend\n\nfunction M.run()\nend\n\nfunction player:move()\nend\n",
  );

  assert_eq!(parsed.language, "lua");
  assert_eq!(
    find_decl(&parsed.declarations, "setup").unwrap().kind.as_str(),
    KIND_FUNCTION
  );
  assert_eq!(
    find_decl(&parsed.declarations, "M.run").unwrap().kind.as_str(),
    KIND_FUNCTION
  );
  assert_eq!(
    find_decl(&parsed.declarations, "player:move").unwrap().kind.as_str(),
    KIND_FUNCTION
  );
}
