#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
# Makes the fixture fonts that the Rust tests need, from openly licensed fonts with checked hashes.
set -euo pipefail
node tools/fetch-fonts.mjs
cd src-tauri
cargo run --locked --example make_fixtures -- ../.fixtures/set
