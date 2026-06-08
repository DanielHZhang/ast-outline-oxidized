mod common;

use ast_outline_oxidized::core::KIND_HEADING;
use common::{find_decl, parse_temp};

#[test]
fn markdown_collects_nested_atx_headings_and_ignores_code_fences() {
  let parsed = parse_temp(
    "README.md",
    "# Project\n\n## Usage\n\n```md\n# Not a heading\n```\n\n### Install\n",
  );

  assert_eq!(parsed.language, "markdown");
  let project = find_decl(&parsed.declarations, "Project").unwrap();
  assert_eq!(project.kind.as_str(), KIND_HEADING);
  assert!(find_decl(&project.children, "Usage").is_some());
  assert!(find_decl(&parsed.declarations, "Install").is_some());
  assert!(find_decl(&parsed.declarations, "Not a heading").is_none());
}
