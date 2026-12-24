// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Prints how a folder of fonts is sorted: cargo run --example classes -- <folder>
fn main() {
    for a in std::env::args().skip(1) {
        for e in walkdir::WalkDir::new(a).into_iter().flatten().filter(|e| e.file_type().is_file()) {
            let Ok(d) = std::fs::read(e.path()) else { continue };
            let Ok((_, d)) = typechest_lib::core::sfnt::unpack(d) else { continue };
            let d: typechest_lib::core::meta::Bytes = std::sync::Arc::new(d);
            if let Ok(f) = typechest_lib::core::meta::open(&d, 0) {
                println!("{:?} {}", typechest_lib::core::letter::class(&f), e.file_name().to_string_lossy());
            }
        }
    }
}
