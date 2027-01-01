//! Baseline probe used by CI/performance scripts.
//!
//! Prints version info and does a small config roundtrip so startup cost
//! and memory can be measured on a real binary.

use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Probe {
    theme: String,
    mode: String,
}

fn main() {
    hash_core::logging::init();
    log::debug!("baseline probe start");

    println!("{}", hash_core::version::VersionInfo::current());

    let probe = Probe {
        theme: "hash-dark".into(),
        mode: "standard".into(),
    };
    let text = hash_core::config::to_string(&probe).expect("serialize probe");
    let parsed: Probe = hash_core::config::from_str(&text).expect("parse probe");
    assert_eq!(probe, parsed);
    println!("config roundtrip ok");
}
