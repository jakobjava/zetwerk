# Editor performance

The nine-page sample took 73 ms to open through the first six rasterized
tiles. The release build ran headlessly on an Intel Core Ultra 5 125H
with Rust 1.100.0 on x86-64 Linux. The sample repeats the test document
ten times with all overlays enabled.

## Reproduce the run

After fetching the [locked dependencies](../README.md#development), run
the two measurement tests serially.

```sh
ZETWERK_SPEED=10 ZETWERK_OVERLAYS= cargo test --release --locked --offline \
  -p zetwerk-app --lib -- what_opening_costs what_keys_and_frames_cost \
  --ignored --nocapture --test-threads=1
```

## Results

Opening took about 7 ms for setup, 5 ms for compilation, 36 ms for the
first scene and 26 ms for the first tiles. The timings round independently.

| Action | Median input handling (ms) | Median next scene (ms) |
| --- | ---: | ---: |
| Type prose | 2.32 | 2.86 |
| Type in an equation | 2.48 | 3.19 |
| Backspace | 2.41 | 2.98 |
| Enter | 2.57 | 2.96 |
| Move the cursor | 0.02 | 0.32 |
| Undo | 2.11 | 3.15 |

Scrolling through nine screens took 252 ms, including 192 ms to rasterize
62 tiles serially. A full-screen move with `Ctrl-F` took 6.7 ms per screen
excluding tiles. Explicitly requesting an unchanged scene took 0.09 ms.
The window stops requesting animation frames when transitions finish.

Grondwet aims for 16 ms from key to picture and 300 ms to open a window.
These tests time the viewer and CPU rasterizer. Measuring process startup,
GPU presentation, the compositor and actual display latency still requires
a desktop run. The unchanged scene measurement does not measure idle CPU use.
