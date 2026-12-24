// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Loads one font file into this sign-in and takes it out again at once. For checking what
//! Windows accepts:  cargo run --example try_load -- <file>...
use typechest_lib::platform::{FontSystem, fonts::System};
fn main() {
    for a in std::env::args().skip(1) {
        let p = std::path::absolute(&a).expect("path");
        let r = System.load(&p);
        let gone = System.unload(&p);
        println!("{a}: {r:?}, unloaded: {gone}");
    }
}
