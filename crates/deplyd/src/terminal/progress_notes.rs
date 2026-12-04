//! Notes on what Deplyd is doing, on stderr so they stay out of JSON.

use crate::terminal::DIM;
use anstream::eprintln;

pub struct Output {
    pub json: bool,
}

impl Output {
    /// Progress chatter, on stderr so it never lands in a redirected document.
    pub fn note(&self, text: &str) {
        if self.json {
            return;
        }
        eprintln!("{DIM}{}{DIM:#}", super::clean(text));
    }
}
