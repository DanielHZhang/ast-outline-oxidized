use super::{ParseParts, brace};

pub(super) fn parse(text: &str) -> ParseParts {
  brace::parse(text)
}
