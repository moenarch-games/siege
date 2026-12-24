//! The native client: `cargo run -p siege-client --release`.

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    siege_client::run();
}
