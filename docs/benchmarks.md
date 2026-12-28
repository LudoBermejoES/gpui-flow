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

Milliseconds per event.

| nodes | only_render_visible_elements | gesture | frames per event | run 1 median | run 1 p95 | run 2 median | run 2 p95 |
|---|---|---|---|---|---|---|---|
| 1000 | off | drag | 2 | 32.68 | 38.15 | 35.74 | 46.65 |
| 1000 | off | pan | 1 | 17.02 | 18.55 | 18.03 | 24.44 |
| 1000 | off | zoom | 1 | 17.59 | 19.38 | 18.92 | 28.31 |
| 1000 | on | drag | 2 | 2.16 | 2.41 | 2.35 | 4.23 |
| 1000 | on | pan | 1 | 1.18 | 1.33 | 1.27 | 1.85 |
| 1000 | on | zoom | 1 | 1.97 | 2.84 | 2.24 | 3.66 |
| 5000 | off | drag | 2 | 240.89 | 272.61 | 273.53 | 334.41 |
| 5000 | off | pan | 1 | 136.20 | 147.87 | 141.08 | 184.00 |
| 5000 | off | zoom | 1 | 127.53 | 139.61 | 128.26 | 168.13 |
| 5000 | on | drag | 2 | 4.25 | 5.20 | 5.61 | 6.32 |
| 5000 | on | pan | 1 | 1.85 | 2.22 | 1.99 | 2.96 |
| 5000 | on | zoom | 1 | 2.82 | 3.91 | 3.21 | 5.30 |
