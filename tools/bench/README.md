# Booki desktop microbenchmarks

Run from the repository root with stable Rust and Node.js. The benchmarks use synthetic inputs and never open a desktop window or read user data.

```sh
rustc --edition=2021 -O tools/bench/desktop.rs -o /tmp/booki-bench
/tmp/booki-bench
node tools/bench/desktop.mjs
rustc --edition=2021 --test tools/bench/desktop.rs -o /tmp/booki-bench-tests
/tmp/booki-bench-tests
```

Each sample processes 100,000 passes over eight inputs. Both programs discard a warm-up and report the median of 11 elapsed-time samples. The executable paths cover four matches and four unrelated apps. The Rust program also measures eight successive cursor samples, 100 ms apart, with prediction enabled and disabled.

## What to use the results for

The provider comparison covers only basename extraction and an ASCII lookup. It compares two implementations using different lookup strategies. It excludes window enumeration, process queries, compositor work and IPC. The JavaScript reference is a benchmark, not a previous shipping implementation. The cursor test measures cost, not perceived responsiveness. Scheduler contention and compiler optimizations affect these small measurements.

Keep window discovery and cursor sampling in Rust, where Windows already provides the inputs. Send only recognized provider IDs and window handles. Keep selection, accessibility and UI state in the frontend. A faster lookup alone cannot justify rewriting the dashboard, widget editor or animations.

For a meaningful end-to-end comparison, use the same Windows PC, monitor scale and app set for both builds. Measure idle CPU, working set and frame times while opening the gallery, changing materials and moving across the notch. Include a machine without system backdrops and a Windows 11 device with system transparency enabled.

## Sample run for 1.2.0

Linux x64, shared two-vCPU environment, rustc 1.100.1 with optimization, Node 24.19.0. A separate Windows build was running in the background. Results are illustrative and are not release thresholds.

| Operation | Median nanoseconds per input |
|---|---:|
| Rust executable lookup | 20.2 |
| JavaScript executable lookup | 102.0 |
| Rust fixed distance | 1.4 |
| Rust distance with prediction | 2.7 |

The additional calculation takes about 1.3 ns per synthetic input in this run. The polling interval and Windows event delivery dominate the time until the user sees the notch. The most useful changes are avoiding full configuration copies in pollers and avoiding per-window title reads in the agent picker.
