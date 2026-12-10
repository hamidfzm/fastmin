use crate::common::search::Searcher;
use crate::common::search::SearcherBuilder;
use std::sync::LazyLock;

pub static TAG_TEXTAREA_END: LazyLock<Searcher> = LazyLock::new(|| {
  SearcherBuilder::new()
    .ascii_case_insensitive(true)
    .build(["</textarea"])
    .unwrap()
});

pub static TAG_TITLE_END: LazyLock<Searcher> = LazyLock::new(|| {
  SearcherBuilder::new()
    .ascii_case_insensitive(true)
    .build(["</title"])
    .unwrap()
});
