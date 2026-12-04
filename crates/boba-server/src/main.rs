use boba_protocol::DEFAULT_PORT;

fn main() {
    let mut port: u16 = DEFAULT_PORT;
    let mut config = boba_server::ServerConfig::new("BOBA Dedicated Server");

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" | "-p" => {
                if let Some(p) = args.next().and_then(|s| s.parse().ok()) {
                    port = p;
                }
            }
            "--name" | "-n" => {
                if let Some(n) = args.next() {
                    if !n.trim().is_empty() {
                        config.server_name = n;
                    }
                }
            }
            "--no-bots" => config.fill_bots = false,
            "--allow-champ-swap" => config.options.allow_champion_swap = true,
            "--allow-team-swap" => config.options.allow_team_swap = true,
            other => {
                if let Ok(p) = other.parse::<u16>() {
                    port = p;
                }
            }
        }
    }

    boba_server::run_dedicated_server(port, config);
}
