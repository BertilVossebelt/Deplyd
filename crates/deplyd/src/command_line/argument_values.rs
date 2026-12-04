//! Reading argument values: a pull request number, a run ID.

use crate::terminal;

/// Reads a pull request number, accepting the `#412` spelling people paste.
pub fn read_pull_request_number(value: Option<&String>) -> Result<u32, String> {
    let Some(text) = value.map(|v| v.trim()) else {
        return Err("Which pull request?".into());
    };
    if text.is_empty() {
        return Err("Which pull request?".into());
    }

    let digits = text.trim_start_matches('#');
    match digits.parse::<u32>() {
        Ok(number) if number > 0 => Ok(number),
        _ => Err(format!("Not a pull request number: {text}")),
    }
}

/// The run ID, typed alone or inside the run's URL: `.../actions/runs/12345678901`.
pub fn read_run_id(value: Option<&String>) -> Result<u64, String> {
    let Some(text) = value.map(|v| v.trim()).filter(|text| !text.is_empty()) else {
        return Err("Which run?".into());
    };

    let id = match text.split_once("/actions/runs/") {
        Some((_, rest)) => rest.split(['/', '?', '#']).next().unwrap_or_default(),
        None => text,
    };
    match id.parse::<u64>() {
        Ok(id) if id > 0 => Ok(id),
        _ => Err(format!("Not a run ID: {text}")),
    }
}

pub(crate) fn read_run_id_or_stop(id: Option<&String>) -> u64 {
    match super::read_run_id(id) {
        Ok(id) => id,
        Err(message) => terminal::stop(
            &message,
            &[
                "deplyd status run 12345678901".into(),
                "The ID is in the run's URL, after /actions/runs/. The URL works too.".into(),
            ],
        ),
    }
}
