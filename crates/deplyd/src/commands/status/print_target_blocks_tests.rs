//! Tests for `print_target_blocks.rs`.

use super::*;

fn entry(author: &str) -> deplyd_core::change_lists::Entry {
    deplyd_core::change_lists::Entry {
        when: 0,
        author: author.to_string(),
        date: String::new(),
        label: String::new(),
        sha: String::new(),
        id: String::new(),
        pull_request: None,
        title: String::new(),
    }
}

#[test]
fn a_long_name_is_cut_to_the_column() {
    let long = entry("Wolfeschlegelsteinhausenbergerdorff");
    let cell = author_cell(&long, Some(AUTHOR_WIDTH));
    assert_eq!(
        cell.chars().count(),
        AUTHOR_WIDTH + 2,
        "padded to the column"
    );
    assert!(
        cell.trim_end().ends_with('…'),
        "cut, not squeezed: {cell:?}"
    );
}

#[test]
fn the_column_is_only_as_wide_as_the_longest_name() {
    let entries = [entry("Ada"), entry("Grace")];
    assert_eq!(author_width_for(None, entries.iter()), Some(5));
}

#[test]
fn one_authors_report_has_no_column() {
    let entries = [entry("Ada")];
    assert_eq!(author_width_for(Some("Ada"), entries.iter()), None);
    assert_eq!(author_cell(&entries[0], None), "");
}
