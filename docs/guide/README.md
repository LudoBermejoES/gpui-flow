# Guide

How to build a node editor with gpui-flow, from the first window to every option. The Rust examples are complete: imports included, compiled by `cargo test`.

| Page | What it covers |
|---|---|
| [Getting started](getting-started.md) | Install, first window, who owns the nodes, units |
| [Nodes](nodes.md) | Fields, built-in types, style, custom nodes, handles, inputs, sizes |
| [Edges](edges.md) | Types, labels, markers, style, custom edges |
| [Connections](connections.md) | Drawing, validating and reconnecting edges |
| [Viewport](viewport.md) | Pan, zoom, fitting, animations, coordinates |
| [Selection, dragging and keys](interaction.md) | Mouse, keyboard, touch, snapping, deleting, auto pan, cursors |
| [Events and state](state.md) | All events, reading and changing the flow, controlled flows, middleware |
| [Components](components.md) | Background, controls, minimap, panels, toolbars, resizer, own layers |
| [Sub flows and stacking](sub-flows.md) | Parents, extents, z order |
| [Themes](themes.md) | Colors from the theme of an app |
| [Saving](saving.md) | JSON that React Flow reads too |
| [Accessibility](accessibility.md) | Focus, screen readers, texts |
| [Recipes](recipes.md) | Sidebar, menus, undo, copy and paste, layout, confirm a deletion |
| [Functions without a window](functions.md) | Paths, graph queries, changes, geometry |
| [Problems and limits](troubleshooting.md) | What goes wrong and why, error ids, large flows |

Coming from React Flow? [Names side by side](../migration.md) and [what behaves differently](../../README.md#differences-from-react-flow).

Runnable programs are in [`crates/gpui-flow/examples`](../../crates/gpui-flow/examples): `cargo run -p gpui-flow --example <name>`.

| Example | Shows |
|---|---|
| `basic` | Changing a flow with its methods |
| `components` | Every component |
| `custom` | An own look for everything that is drawn |
| `edges` | Edge types, labels, markers, reconnecting |
| `erd` | A database diagram: a handle per row, connections checked by column type |
| `flowchart` | Shapes, editing text in a node, input methods |
| `themes` | Following the theme of an app |
| `workflow` | Sidebar, buttons on edges, a simulated run |
