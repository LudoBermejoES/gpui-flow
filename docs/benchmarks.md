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
1 and 0.5. Each gesture runs for 3 s, and for 20 events at least.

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
| 1000 | off | drag | 2 | 31.78 | 33.14 | 15.89 |
| 1000 | off | pan | 1 | 17.37 | 18.83 | 17.37 |
| 1000 | off | zoom | 1 | 17.08 | 17.85 | 17.08 |
| 1000 | on | drag | 2 | 2.14 | 2.20 | 1.07 |
| 1000 | on | pan | 1 | 1.14 | 1.22 | 1.14 |
| 1000 | on | zoom | 1 | 1.89 | 2.70 | 1.89 |
| 1000 custom | off | drag | 2 | 31.92 | 32.84 | 15.96 |
| 1000 custom | off | pan | 1 | 16.34 | 16.85 | 16.34 |
| 1000 custom | off | zoom | 1 | 17.24 | 17.93 | 17.24 |
| 5000 | off | drag | 2 | 245.01 | 255.90 | 122.50 |
| 5000 | off | pan | 1 | 138.98 | 141.15 | 138.98 |
| 5000 | off | zoom | 1 | 130.28 | 132.88 | 130.28 |
| 5000 | on | drag | 2 | 4.02 | 4.37 | 2.01 |
| 5000 | on | pan | 1 | 1.88 | 2.84 | 1.88 |
| 5000 | on | zoom | 1 | 2.59 | 3.43 | 2.59 |
| 5000 custom | off | drag | 2 | 247.40 | 257.84 | 123.70 |
| 5000 custom | off | pan | 1 | 135.35 | 160.16 | 135.35 |
| 5000 custom | off | zoom | 1 | 130.14 | 137.28 | 130.14 |

### After

| nodes | only_render_visible_elements | gesture | frames per event | median ms | p95 ms | median ms per frame |
|---|---|---|---|---|---|---|
| 1000 | off | drag | 2 | 16.82 | 17.65 | 8.41 |
| 1000 | off | pan | 1 | 8.92 | 9.34 | 8.92 |
| 1000 | off | zoom | 1 | 10.73 | 12.20 | 10.73 |
| 1000 | on | drag | 2 | 1.84 | 2.20 | 0.92 |
| 1000 | on | pan | 1 | 1.03 | 1.15 | 1.03 |
| 1000 | on | zoom | 1 | 1.72 | 2.51 | 1.72 |
| 1000 custom | off | drag | 2 | 20.05 | 28.56 | 10.02 |
| 1000 custom | off | pan | 1 | 10.96 | 16.16 | 10.96 |
| 1000 custom | off | zoom | 1 | 12.20 | 13.51 | 12.20 |
| 5000 | off | drag | 2 | 97.34 | 104.85 | 48.67 |
| 5000 | off | pan | 1 | 50.97 | 54.21 | 50.97 |
| 5000 | off | zoom | 1 | 57.98 | 60.42 | 57.98 |
| 5000 | on | drag | 2 | 3.04 | 3.60 | 1.52 |
| 5000 | on | pan | 1 | 1.38 | 1.59 | 1.38 |
| 5000 | on | zoom | 1 | 2.26 | 3.36 | 2.26 |
| 5000 custom | off | drag | 2 | 159.93 | 162.43 | 79.96 |
| 5000 custom | off | pan | 1 | 90.30 | 93.28 | 90.30 |
| 5000 custom | off | zoom | 1 | 77.79 | 80.41 | 77.79 |

## Custom node types

`1000 custom` and `5000 custom` are the same grid with a renderer in `node_types` for the nodes. Each
custom node also gets a hitbox of the size of the pane, which tells whose `.occlude()` element is
under the pointer. gpui goes through all hitboxes under the pointer in each `is_hovered` (gpui 0.3.0,
`window.rs:823`), so their time grows with the square of their number.
