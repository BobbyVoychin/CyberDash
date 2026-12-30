// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Whether a newer version is out. Asked only when the user presses the button. A copy from GitHub
//! downloads nothing: the user gets the page of the releases. For one from the Microsoft Store,
//! Windows asks the user and does the rest, see `src/win/store.rs`.

use crate::json::Json;

pub const HOST: &str = "api.github.com";
pub const PATH: &str = "/repos/BobbyVoychin/CyberDash/releases/latest";

pub type Version = [u32; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Update {
    #[default]
    NotAsked,
    Asking,
    Newest,
    Found(Version),
    NoAnswer,
    /// The Microsoft Store has a newer version. It does not say which.
    Ready,
    /// The user pressed "Update now". Windows asks once more, and does it.
    Installing,
    Failed,
}

/// Only three plain numbers, with or without a "v" before them.
fn version(text: &str) -> Option<Version> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut next = || parts.next().filter(|p| (1..=4).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))?.parse().ok();
    let v = [next()?, next()?, next()?];
    parts.next().is_none().then_some(v)
}

pub fn read(answer: Option<&str>) -> Update {
    let found = answer.and_then(Json::parse).and_then(|j| version(j.get("tag_name")?.text()?));
    let mine = version(env!("CARGO_PKG_VERSION")).unwrap_or_default();
    match found {
        Some(v) if v > mine => Update::Found(v),
        Some(_) => Update::Newest,
        None => Update::NoAnswer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_number_is_news() {
        let read = |tag: &str| read(Some(&format!(r#"{{"tag_name":"{tag}","name":"x"}}"#)));
        assert_eq!(read(concat!("v", env!("CARGO_PKG_VERSION"))), Update::Newest);
        assert_eq!(read("v1.5.9"), Update::Newest);
        assert_eq!(read("v99.10.0"), Update::Found([99, 10, 0]));
        for odd in ["", "v2", "v2.0", "v2.0.0.0", "v2.0.0-beta", "2.-1.0", "v2.0.99999", "vv2.0.0", "v 2.0.0", "v2..0"] {
            assert_eq!(read(odd), Update::NoAnswer, "{odd}");
        }
    }

    #[test]
    fn no_or_another_answer_is_said_so() {
        for odd in [None, Some(""), Some("[]"), Some(r#"{"message":"Not Found"}"#), Some(r#"{"tag_name":7}"#)] {
            assert_eq!(read(odd), Update::NoAnswer);
        }
    }
}
