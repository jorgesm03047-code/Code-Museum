mod api;
mod app;
mod bridge;

use app::App;

fn main() {
    leptos::mount::mount_to_body(App);
}
