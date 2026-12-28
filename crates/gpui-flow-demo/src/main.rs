//! The examples of `gpui-flow` on a web page. `trunk serve` in this folder runs it.

#[cfg(target_family = "wasm")]
#[allow(dead_code)] // their `main`
#[path = "../../gpui-flow/examples"]
mod examples {
    pub mod basic;
    pub mod components;
    pub mod custom;
    pub mod edges;
    pub mod erd;
    pub mod flowchart;
    pub mod themes;
    pub mod workflow;
}

#[cfg(target_family = "wasm")]
mod hero;

#[cfg(target_family = "wasm")]
fn main() {
    use examples::{basic, components, custom, edges, erd, flowchart, themes, workflow};

    gpui_platform::web_init();
    let example = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
        .and_then(|params| params.get("example"));
    // the names are the links in index.html
    let open = match example.as_deref() {
        None => hero::open,
        Some("components") => components::open,
        Some("custom") => custom::open,
        Some("edges") => edges::open,
        Some("erd") => erd::open,
        Some("flowchart") => flowchart::open,
        Some("themes") => themes::open,
        Some("workflow") => workflow::open,
        Some(_) => basic::open,
    };
    gpui_platform::single_threaded_web().run(move |cx| {
        // the browser gives gpui no fonts, and this is its default family
        cx.text_system()
            .add_fonts(vec![
                include_bytes!("../fonts/IBMPlexSans-Regular.ttf")
                    .as_slice()
                    .into(),
                // the columns of the database schema
                include_bytes!("../fonts/IBMPlexSans-Light.ttf")
                    .as_slice()
                    .into(),
                include_bytes!("../fonts/IBMPlexSans-Thin.ttf")
                    .as_slice()
                    .into(),
            ])
            .expect("the bundled fonts are valid");
        open(cx);
    });
}

#[cfg(not(target_family = "wasm"))]
fn main() {
    eprintln!(
        "This is the web demo. On the desktop, run `cargo run -p gpui-flow --example basic`."
    );
}
