use boba_protocol::DEFAULT_PORT;

fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_PORT);
    boba_server::run_dedicated_server(port);
}
