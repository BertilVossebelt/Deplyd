//! Labelled rows, lined up the same way in every report.

use crate::terminal::DIM;
use anstream::println;

/// Where the values of `config` start, and where they start inside a section.
pub(crate) const LABEL: usize = 17;

pub(crate) const ROW: usize = LABEL - 2;

/// "2026-09-24 10:58".
pub(crate) const DATE_WIDTH: usize = 16;

pub(crate) fn step_text(step: &str) -> String {
    super::fit(step, 4 + super::FIELD + 1)
}

/// A labelled row. The value column lines up with the commit on the verdict line.
pub(crate) fn field(label: &str, value: &str) {
    field_styled(label, value, DIM);
}

pub(crate) fn field_styled(label: &str, value: &str, style: anstyle::Style) {
    let width = super::FIELD;
    println!("    {DIM}{label:<width$}{DIM:#} {style}{value}{style:#}");
}
