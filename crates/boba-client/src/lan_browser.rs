use boba_protocol::{
    DISCOVERY_PORT, DISCOVERY_REPLY_PORT, LAN_DISCOVERY_MAGIC, LanDiscoveryPing, LanDiscoveryPong, decode, encode,
};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct DiscoveredServer {
    pub ip: IpAddr,
    pub game_port: u16,
    pub server_name: String,
    pub in_game: bool,
    pub human_players: u8,
    pub max_players: u8,
    pub fill_bots: bool,
    pub match_time_secs: u16,
    pub ping_ms: u32,
    pub last_seen: Instant,
}

impl DiscoveredServer {
    pub fn connect_addr(&self) -> String {
        format!("{}:{}", self.ip, self.game_port)
    }
}

/// Non-blocking UDP LAN browser (zero threads, zero allocations in idle poll).
pub struct LanBrowser {
    sock: Option<UdpSocket>,
    start_time: Instant,
    last_broadcast: Instant,
    pub servers: Vec<DiscoveredServer>,
    buf: [u8; 512],
}

impl LanBrowser {
    pub fn new() -> Self {
        // Prefer the fixed reply port (firewall-friendly); fall back to an
        // ephemeral one when another client on this machine already holds it.
        let sock = UdpSocket::bind(("0.0.0.0", DISCOVERY_REPLY_PORT))
            .or_else(|_| UdpSocket::bind("0.0.0.0:0"))
            .ok()
            .and_then(|s| {
                let _ = s.set_broadcast(true);
                s.set_nonblocking(true).ok().map(|_| s)
            });
        let now = Instant::now();
        Self {
            sock,
            start_time: now,
            last_broadcast: now - Duration::from_secs(5),
            servers: Vec::with_capacity(8),
            buf: [0u8; 512],
        }
    }

    pub fn scan_now(&mut self) {
        let Some(ref sock) = self.sock else { return };
        let ms = self.start_time.elapsed().as_millis() as u32;
        let ping = LanDiscoveryPing {
            magic: LAN_DISCOVERY_MAGIC,
            client_time_ms: ms,
        };
        if let Ok(bytes) = encode(&ping) {
            let bcast = SocketAddr::from(([255, 255, 255, 255], DISCOVERY_PORT));
            let local = SocketAddr::from(([127, 0, 0, 1], DISCOVERY_PORT));
            let _ = sock.send_to(&bytes, bcast);
            let _ = sock.send_to(&bytes, local);
        }
        self.last_broadcast = Instant::now();
    }

    pub fn poll(&mut self) {
        if self.last_broadcast.elapsed() >= Duration::from_secs(1) {
            self.scan_now();
        }
        let now = Instant::now();
        let now_ms = self.start_time.elapsed().as_millis() as u32;

        if let Some(ref sock) = self.sock {
            while let Ok((len, src)) = sock.recv_from(&mut self.buf) {
                if let Ok(pong) = decode::<LanDiscoveryPong>(&self.buf[..len]) {
                    if pong.magic != LAN_DISCOVERY_MAGIC {
                        continue;
                    }
                    let ping_ms = now_ms.saturating_sub(pong.client_time_ms).min(999);
                    let ip = src.ip();

                    // Deduplicate localhost vs LAN NIC reply for the same hosted game_port + name
                    if let Some(existing) = self.servers.iter_mut().find(|s| {
                        (s.ip == ip && s.game_port == pong.game_port)
                            || (s.game_port == pong.game_port
                                && s.server_name == pong.server_name
                                && (s.ip.is_loopback() || ip.is_loopback()))
                    }) {
                        if existing.ip.is_loopback() && !ip.is_loopback() {
                            existing.ip = ip;
                        }
                        existing.server_name = pong.server_name;
                        existing.in_game = pong.in_game;
                        existing.human_players = pong.human_players;
                        existing.max_players = pong.max_players;
                        existing.fill_bots = pong.fill_bots;
                        existing.match_time_secs = pong.match_time_secs;
                        existing.ping_ms = ping_ms;
                        existing.last_seen = now;
                    } else {
                        self.servers.push(DiscoveredServer {
                            ip,
                            game_port: pong.game_port,
                            server_name: pong.server_name,
                            in_game: pong.in_game,
                            human_players: pong.human_players,
                            max_players: pong.max_players,
                            fill_bots: pong.fill_bots,
                            match_time_secs: pong.match_time_secs,
                            ping_ms,
                            last_seen: now,
                        });
                    }
                }
            }
        }

        // Expire servers that stopped responding
        self.servers
            .retain(|s| now.duration_since(s.last_seen) <= Duration::from_millis(3800));
        self.servers.sort_by(|a, b| {
            a.in_game
                .cmp(&b.in_game)
                .then_with(|| a.ping_ms.cmp(&b.ping_ms))
                .then_with(|| a.server_name.cmp(&b.server_name))
        });
    }
}
