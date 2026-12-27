# Contributing

Bug reports, fixes, missing APIs and examples are welcome. Please write issues and pull requests in English.

## Where to start

- The [roadmap](https://github.com/alexnguyen03/gpui-flow/issues/13) shows what is planned, and [docs/api-parity.md](docs/api-parity.md) lists the React Flow APIs that are still missing.
- For a small fix, open a pull request directly. For a new feature or an API change, open an issue first, so we can agree on the approach before you spend time on it.
- Results from real machines help a lot, above all from macOS. See [issue 9](https://github.com/alexnguyen03/gpui-flow/issues/9).

## Set up

You need the latest stable Rust. On Debian or Ubuntu, also install the libraries gpui needs:

```sh
sudo apt-get install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev
```

Then run an example:

```sh
cargo run -p gpui-flow --example basic
```

## Before you open a pull request

CI runs these commands on Linux, Windows and macOS, and also builds the web demo:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

All checks must pass before a pull request can be merged into `main`. Keep each pull request to one topic, and add a test when you change behavior.

## Conventions

- This is a port. Names and behavior follow React Flow at commit [`69efc8e`](https://github.com/xyflow/xyflow/tree/69efc8ec49fd8521326898377a568ece0870da7b). When gpui makes a difference necessary, add it to the list in the README.
- Code that does not need gpui goes into `crates/gpui-flow-core`, the rest into `crates/gpui-flow`.
- Icons are unmodified [Lucide](https://lucide.dev) SVG files in `crates/gpui-flow/icons`.
- Do not copy code from React Flow Pro examples, they are not under the MIT license.
- To add an example, put it in `crates/gpui-flow/examples` with a `pub fn open(cx: &mut App)`, then add it to `src/main.rs` and `index.html` of `crates/gpui-flow-demo`.

By contributing, you agree that your contribution is licensed under the [MIT license](LICENSE).
