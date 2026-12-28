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

Apple M4, 24 GB, macOS 27.2.1, with other programs running: load average 5 to 10 before the changes, 5 to
8 after them. Two runs after them differ by less than 6 % in the medians.

## Results

Milliseconds per event before and after the changes of gf-ao8 and gf-8vl.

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
| 1000 | off | drag | 2 | 17.80 | 18.66 | 8.90 |
| 1000 | off | pan | 1 | 9.33 | 10.04 | 9.33 |
| 1000 | off | zoom | 1 | 11.12 | 12.49 | 11.12 |
| 1000 | on | drag | 2 | 1.84 | 1.87 | 0.92 |
| 1000 | on | pan | 1 | 1.03 | 1.12 | 1.03 |
| 1000 | on | zoom | 1 | 1.73 | 2.43 | 1.73 |
| 1000 custom | off | drag | 2 | 20.49 | 21.26 | 10.24 |
| 1000 custom | off | pan | 1 | 11.32 | 11.93 | 11.32 |
| 1000 custom | off | zoom | 1 | 12.20 | 13.13 | 12.20 |
| 5000 | off | drag | 2 | 96.14 | 96.61 | 48.07 |
| 5000 | off | pan | 1 | 50.58 | 51.17 | 50.58 |
| 5000 | off | zoom | 1 | 58.70 | 59.45 | 58.70 |
| 5000 | on | drag | 2 | 3.05 | 3.68 | 1.52 |
| 5000 | on | pan | 1 | 1.37 | 1.51 | 1.37 |
| 5000 | on | zoom | 1 | 2.12 | 2.95 | 2.12 |
| 5000 custom | off | drag | 2 | 154.15 | 156.81 | 77.08 |
| 5000 custom | off | pan | 1 | 88.01 | 88.66 | 88.01 |
| 5000 custom | off | zoom | 1 | 77.01 | 78.02 | 77.01 |

## Custom node types

`1000 custom` and `5000 custom` are the same grid with a renderer in `node_types` for the nodes. Each
custom node also gets a hitbox of the size of the pane, which tells whose `.occlude()` element is
under the pointer. gpui goes through all hitboxes under the pointer in each `is_hovered` (gpui 0.3.0,
`window.rs:823`), so their time grows with the square of their number.
