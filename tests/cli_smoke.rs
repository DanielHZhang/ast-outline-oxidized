mod common;

use ast_outline_oxidized::grep::{GrepEngine, GrepOptions};
use ast_outline_oxidized::render::Renderer;
use common::parse_temp;

#[test]
fn digest_and_grep_smoke() {
  let parsed = parse_temp(
    "lib.rs",
    "use crate::model::User;\n\npub struct Repo { }\n\npub fn save(user: User) {\n    user.persist();\n}\n",
  );
  let digest = Renderer::render_digest(std::slice::from_ref(&parsed), &Default::default(), None);
  assert!(digest.contains("Repo") || digest.contains("save"));

  let options = GrepOptions {
    patterns: vec!["User".into()],
    regex: false,
    case_insensitive: false,
    word: false,
    include_noise: false,
    max_count: None,
    kind_filter: None,
    files_with_matches: false,
    count: false,
  };
  let grep = GrepEngine::run(&parsed, &options);
  assert!(!grep.matches.is_empty());

  let rendered = GrepEngine::render(&[grep], &options);
  assert!(rendered.contains("## imports") || rendered.contains("## matches"));
}
