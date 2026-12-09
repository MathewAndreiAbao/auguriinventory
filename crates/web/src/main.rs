#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
fn main() {
    use leptos::prelude::*;

    leptos::mount::mount_to_body(|| {
        view! {
            <main>
                <header>"Auguri Cafe"</header>
                <section aria-labelledby="title">
                    <h1 id="title">"Inventory"</h1>
                    <p>"The inventory workspace is being set up."</p>
                </section>
            </main>
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
