# Benchmarks

```sh
cargo bench -p gpui-flow --bench frame
```

About a minute after the build. No window opens.

## What is measured

The time one mouse event takes in gpui's test window: the event handlers and the frames they make
dirty (render, layout, prepaint and paint). Display, GPU and text shaping are left out, which a real
frame has on top.

The flow is a square grid of 150x40 nodes, each connected to the next one of its row, in a 1280x800
window at zoom 1. `drag` moves one node, `pan` drags the pane, `zoom` turns the wheel between zoom
1 and 0.5. Each gesture runs for 4 s, and for 20 events at least.

A drag draws two frames per event: the moved node is measured again and the flow notifies once
more, which the test window draws at once. A real window draws at most once per display frame, so
the work of one drag frame is about half the listed time.

## Machine

Apple M4, 24 GB, macOS 27.2.1. Other programs were running (load average 5 to 10): these numbers
are provisional until the orchestrator repeats both runs on a quiet machine.

## Results

Milliseconds per event before and after the changes of gf-ao8 and gf-8vl, run one after the other
(load average 5 to 10, provisional).

### Before

| nodes | only_render_visible_elements | gesture | frames per event | median ms | p95 ms | median ms per frame |
|---|---|---|---|---|---|---|
| 1000 | off | drag | 2 | 32.42 | 33.42 | 16.21 |
| 1000 | off | pan | 1 | 16.95 | 18.20 | 16.95 |
| 1000 | off | zoom | 1 | 17.10 | 18.00 | 17.10 |
| 1000 | on | drag | 2 | 2.10 | 2.14 | 1.05 |
| 1000 | on | pan | 1 | 1.13 | 1.20 | 1.13 |
| 1000 | on | zoom | 1 | 1.92 | 2.75 | 1.92 |
| 5000 | off | drag | 2 | 243.21 | 251.02 | 121.61 |
| 5000 | off | pan | 1 | 133.77 | 142.46 | 133.77 |
| 5000 | off | zoom | 1 | 120.47 | 124.27 | 120.47 |
| 5000 | on | drag | 2 | 4.00 | 4.31 | 2.00 |
| 5000 | on | pan | 1 | 1.75 | 1.98 | 1.75 |
| 5000 | on | zoom | 1 | 2.59 | 3.52 | 2.59 |

### After

| nodes | only_render_visible_elements | gesture | frames per event | median ms | p95 ms | median ms per frame |
|---|---|---|---|---|---|---|
| 1000 | off | drag | 2 | 18.50 | 21.77 | 9.25 |
| 1000 | off | pan | 1 | 9.18 | 9.68 | 9.18 |
| 1000 | off | zoom | 1 | 10.96 | 11.59 | 10.96 |
| 1000 | on | drag | 2 | 1.83 | 1.87 | 0.92 |
| 1000 | on | pan | 1 | 1.03 | 1.18 | 1.03 |
| 1000 | on | zoom | 1 | 1.72 | 2.52 | 1.72 |
| 5000 | off | drag | 2 | 97.42 | 99.02 | 48.71 |
| 5000 | off | pan | 1 | 51.03 | 51.67 | 51.03 |
| 5000 | off | zoom | 1 | 58.70 | 64.66 | 58.70 |
| 5000 | on | drag | 2 | 3.09 | 3.43 | 1.55 |
| 5000 | on | pan | 1 | 1.36 | 1.45 | 1.36 |
| 5000 | on | zoom | 1 | 2.27 | 3.21 | 2.27 |

## Custom node types

The grid has built-in nodes. Each node of a type from `node_types` also gets a hitbox of the size of
the pane, which tells whose `.occlude()` element is under the pointer. gpui goes through all hitboxes
under the pointer in each `is_hovered` (gpui 0.3.0, `window.rs:823`), so time grows with the square of
the number of custom nodes. With all nodes custom, a pan takes about 11 ms with 1,000 and 90 ms with
5,000.
