//! Printing a JSON document.

use super::stop_and_refuse::stop;
use anstream::println;

pub(crate) fn print_json<T: serde::Serialize>(document: &T) {
    match serde_json::to_string_pretty(document) {
        Ok(text) => println!("{text}"),
        Err(error) => stop(&format!("could not write JSON: {error}"), &[]),
    }
}
