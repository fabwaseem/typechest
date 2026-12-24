# Performance

Release build of 24 December 2026, just before version 0.1.0, AMD Ryzen 7 9800X3D, Windows 11. **The computer was at 100% load from other work during every measurement**, so start-up and reading are likely faster on a calm computer. That was not measured.

| What | Budget | Measured |
| --- | --- | --- |
| Start with an empty library, to first content | 2 s | **3.6 to 6.1 s**, four starts. Over budget under this load |
| Memory 9 s after start, app and WebView2 together, private | 350 MB | 282 to 318 MB |
| First read of 20,000 fonts in 20,000 files | 60 s | 19.4 and 20.8 s, with progress and Stop |
| Open again with 20,000 fonts | 5 s | 4.0 s and 9.5 s. Over budget once |
| Whole list | 100 ms | 21 to 44 ms |
| Search | 100 ms | 7 to 23 ms |
| Typing a search to seeing it, 20,000 fonts | 250 ms | 194 and 230 ms |
| Scrolling 20,000 fonts, per frame | 16 ms | 10 to 11 ms median, 17 to 19 ms for the slowest twentieth, 197 ms worst |
| Read the sample job and compare it with 20,000 fonts | 5 s | 1.0 and 1.9 s |
| Compare again | 3 s | 0.7 to 1.4 s, with Stop |
| Open a job, 20,000 fonts | 150 ms | 96 to 156 ms |
| Check-up over 20,000 fonts | 200 ms | 47 to 98 ms |
| Memory with 20,000 fonts | 800 MB | 724 MB with WebView2, where shared memory counts more than once. 72 MB for the app itself |

How comparing stays fast: each font has a short list of its letter widths, made when it is first read. All fonts are ranked by those numbers, and only the 48 most likely have their outlines compared, in four helpers at once. A font that ranks below them is not compared, so an unusual match can be missed. "Choose another font" measures any font by hand.

The 20,000 fonts are renamed copies of open fonts, so they are less varied than a real library.

Again: `node tools/measure.mjs`, and `node e2e/big.mjs <folder>` with a folder made by `cargo run --example make_fixtures -- <folder> 20000`.
