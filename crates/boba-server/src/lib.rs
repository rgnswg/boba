use boba_net::{NetEventRef, NetHost, PeerHandle};
use boba_protocol::{
    CHANNEL_RELIABLE, CHANNEL_UNRELIABLE, ClientMessage, DISCOVERY_PORT, LAN_DISCOVERY_MAGIC,
    LanDiscoveryPing, LanDiscoveryPong, LobbySlotInfo, LobbyState, MatchPlayerInfo, MyPlayerState,
    NET_FLAG_ALIVE, NET_FLAG_HIT_FLASH, NET_FLAG_MARKED, NET_FLAG_MOVING, NET_FLAG_STRUCT_INVULN,
    NET_FLAG_TURRET_REINFORCED, NUM_CHANNELS, NetCc, NetChampExtra, NetProjectile, NetRelic,
    NetTurretExtra, NetUnit, NetZone, PlayerCommand, ServerMessage, TEAM_SIZE_3V3,
    WorldSnapshotRef, decode, encode, encode_combat_events_into, encode_into, encode_snapshot_into,
    quant_angle, quant_height, quant_radius_cm, quant_u16_cm, quant_u16_ds, quant_u16_int,
    quant_vec2_pos,
};
use boba_sim::{
    BuffKind, ChampionId, FIXED_DT, GameMap, ProjectileKind, SimEvent, TICK_RATE, Team, UnitId,
    World,
};
use glam::Vec2;
use std::collections::{HashMap, VecDeque};
use std::net::UdpSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const MAX_PEERS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchPhase {
    Lobby,
    InGame,
}

struct PeerSession {
    slot_id: u32,
    name: String,
    team: Team,
    champion: ChampionId,
    ready: bool,
    unit_id: Option<UnitId>,
    net_id: u32,
    last_cmd_seq: u32,
    ping_timestamps: VecDeque<Instant>,
}

pub struct EmbeddedServer {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    pub port: u16,
    pub server_name: String,
}

impl EmbeddedServer {
    pub fn spawn(port: u16, server_name: impl Into<String>) -> Result<Self, String> {
        let server_name = sanitize_server_name(&server_name.into());
        // Bind eagerly on caller thread so port-bind errors are returned immediately!
        let host = NetHost::bind_server(port, MAX_PEERS, NUM_CHANNELS)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = stop.clone();
        let name_bg = server_name.clone();

        // Safety: NetHost is exclusively owned by the server thread once moved in.
        let handle = std::thread::Builder::new()
            .name(format!("boba-server-{port}"))
            .spawn(move || {
                run_server_with_host(host, port, name_bg, stop_bg, true);
            })
            .map_err(|e| format!("Failed to spawn embedded server thread: {e}"))?;

        Ok(Self {
            stop,
            handle: Some(handle),
            port,
            server_name,
        })
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for EmbeddedServer {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn run_dedicated_server(port: u16, server_name: impl Into<String>) {
    let server_name = sanitize_server_name(&server_name.into());
    let host = NetHost::bind_server(port, MAX_PEERS, NUM_CHANNELS)
        .expect("Failed to start ENet server");
    let stop = Arc::new(AtomicBool::new(false));
    run_server_with_host(host, port, server_name, stop, false);
}

fn run_server_with_host(
    mut host: NetHost,
    port: u16,
    server_name: String,
    stop: Arc<AtomicBool>,
    quiet: bool,
) {
    if !quiet {
        println!(
            "[BOBA-SERVER] \"{server_name}\" listening on UDP :{port} ({TICK_RATE} Hz)"
        );
    }

    // Optional non-blocking LAN discovery responder on UDP 7778
    let discovery_sock = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT))
        .ok()
        .and_then(|s| s.set_nonblocking(true).ok().map(|_| s));
    let mut disc_buf = [0u8; 256];

    let mut phase = MatchPhase::Lobby;
    let mut fill_bots = true;
    let mut countdown: Option<f32> = None;
    let mut next_slot_id: u32 = 1;

    let mut sessions: HashMap<PeerHandle, PeerSession> = HashMap::new();
    let mut world = World::new(GameMap::aram_bridge());
    let mut roster: Vec<MatchPlayerInfo> = Vec::new();
    let mut match_time_secs: f32 = 0.0;
    let mut lobby_dirty = false;

    // Pre-allocated zero-clone scratch buffers reused across all 60 Hz ticks!
    enum IncomingNet {
        Connect(PeerHandle),
        Disconnect(PeerHandle),
        Message(PeerHandle, ClientMessage),
    }
    let mut incoming_scratch: Vec<IncomingNet> = Vec::with_capacity(32);
    let mut blue_units: Vec<NetUnit> = Vec::with_capacity(64);
    let mut red_units: Vec<NetUnit> = Vec::with_capacity(64);
    let mut blue_projs: Vec<NetProjectile> = Vec::with_capacity(32);
    let mut red_projs: Vec<NetProjectile> = Vec::with_capacity(32);
    let mut zones_buf: Vec<NetZone> = Vec::with_capacity(16);
    let mut relics_buf: Vec<NetRelic> = Vec::with_capacity(8);
    let mut encode_buf: Vec<u8> = Vec::with_capacity(2048);

    let tick_dur = Duration::from_secs_f64(1.0 / TICK_RATE as f64);
    let mut next_tick = Instant::now();

    while !stop.load(Ordering::Relaxed) {
        // 0. Answer LAN Discovery pings on UDP 7778 (zero blocking!)
        if let Some(ref sock) = discovery_sock {
            while let Ok((len, src)) = sock.recv_from(&mut disc_buf) {
                if let Ok(ping) = decode::<LanDiscoveryPing>(&disc_buf[..len]) {
                    if ping.magic == LAN_DISCOVERY_MAGIC {
                        let pong = LanDiscoveryPong {
                            magic: LAN_DISCOVERY_MAGIC,
                            server_name: server_name.clone(),
                            game_port: port,
                            in_game: phase == MatchPhase::InGame,
                            human_players: sessions.len().min(255) as u8,
                            max_players: (TEAM_SIZE_3V3 * 2) as u8,
                            fill_bots,
                            match_time_secs: match_time_secs as u16,
                            client_time_ms: ping.client_time_ms,
                        };
                        if encode_into(&pong, &mut encode_buf).is_ok() {
                            let _ = sock.send_to(&encode_buf, src);
                        }
                    }
                }
            }
        }

        // 1. Drain ENet events with zero per-packet Vec<u8> heap allocation
        incoming_scratch.clear();
        while host.poll_with(0, |event| match event {
            NetEventRef::Connect { peer } => incoming_scratch.push(IncomingNet::Connect(peer)),
            NetEventRef::Disconnect { peer } => {
                incoming_scratch.push(IncomingNet::Disconnect(peer))
            }
            NetEventRef::Receive { peer, data, .. } => {
                if let Ok(msg) = decode::<ClientMessage>(data) {
                    incoming_scratch.push(IncomingNet::Message(peer, msg));
                }
            }
        }) {}

        for event in incoming_scratch.drain(..) {
            match event {
                IncomingNet::Connect(peer) => {
                    let slot_id = next_slot_id;
                    next_slot_id += 1;

                    let (blue_n, red_n) = team_counts(&sessions);
                    let team = if blue_n <= red_n {
                        Team::Blue
                    } else {
                        Team::Red
                    };

                    // Pick an initial full-kit champion based on join order
                    const STARTERS: [ChampionId; 3] = [
                        ChampionId::Mongo,
                        ChampionId::Sylva,
                        ChampionId::Valkor,
                    ];
                    let default_champ = STARTERS[(slot_id as usize - 1) % STARTERS.len()];

                    sessions.insert(
                        peer,
                        PeerSession {
                            slot_id,
                            name: format!("Player {slot_id}"),
                            team,
                            champion: default_champ,
                            ready: false,
                            unit_id: None,
                            net_id: 0,
                            last_cmd_seq: 0,
                            ping_timestamps: VecDeque::with_capacity(8),
                        },
                    );

                    send_msg_reliable(
                        &mut host,
                        peer,
                        &ServerMessage::Welcome {
                            player_slot_id: slot_id,
                            team,
                            server_tick: world.tick,
                        },
                    );

                    match phase {
                        MatchPhase::Lobby => {
                            countdown = None;
                            lobby_dirty = true;
                        }
                        MatchPhase::InGame => {
                            // Late joiner: spawn straight into the ongoing ARAM match
                            let spawn = pick_spawn(&world.map, team, slot_id as usize);
                            let uid = world.spawn_champion(default_champ, team, spawn);
                            world.human_units.push(uid);
                            let nid = world.units[uid].net_id;
                            if let Some(s) = sessions.get_mut(&peer) {
                                s.unit_id = Some(uid);
                                s.net_id = nid;
                                roster.push(MatchPlayerInfo {
                                    net_id: nid,
                                    name: s.name.clone(),
                                    team,
                                    champion: default_champ,
                                    is_bot: false,
                                });
                            }
                            send_msg_reliable(
                                &mut host,
                                peer,
                                &ServerMessage::MatchStarted {
                                    player_net_id: nid,
                                    team,
                                    server_tick: world.tick,
                                    roster: roster.clone(),
                                },
                            );
                        }
                    }

                    if !quiet {
                        println!(
                            "[BOBA-SERVER] Peer connected slot={slot_id} team={team:?} ({}/{MAX_PEERS})",
                            sessions.len()
                        );
                    }
                }
                IncomingNet::Disconnect(peer) => {
                    if let Some(sess) = sessions.remove(&peer) {
                        if let Some(uid) = sess.unit_id {
                            world.human_units.retain(|&id| id != uid);
                            world.remove_unit(uid);
                        }
                        countdown = None;
                        lobby_dirty = true;
                        if !quiet {
                            println!(
                                "[BOBA-SERVER] Peer disconnected slot={} ({}/{MAX_PEERS})",
                                sess.slot_id,
                                sessions.len()
                            );
                        }
                        // Return to fresh Lobby automatically when all humans leave
                        if sessions.is_empty() && phase == MatchPhase::InGame {
                            phase = MatchPhase::Lobby;
                            world = World::new(GameMap::aram_bridge());
                            roster.clear();
                            match_time_secs = 0.0;
                            if !quiet {
                                println!("[BOBA-SERVER] Match empty — reset to Lobby.");
                            }
                        }
                    }
                }
                IncomingNet::Message(peer, msg) => {
                    match msg {
                        ClientMessage::Ping { client_time_ms } => {
                            if encode_into(
                                &ServerMessage::Pong {
                                    client_time_ms,
                                    server_tick: world.tick,
                                },
                                &mut encode_buf,
                            )
                            .is_ok()
                            {
                                host.send_unreliable_sequenced(
                                    peer,
                                    CHANNEL_UNRELIABLE,
                                    &encode_buf,
                                );
                            }
                        }
                        ClientMessage::Hello { name } => {
                            let clean = sanitize_name(&name);
                            if let Some(s) = sessions.get_mut(&peer) {
                                if !clean.is_empty() {
                                    s.name = clean;
                                }
                            }
                            lobby_dirty = true;
                        }
                        ClientMessage::LobbySelectChampion(champ) => {
                            if phase == MatchPhase::Lobby {
                                if let Some(s) = sessions.get_mut(&peer) {
                                    s.champion = champ;
                                    s.ready = false;
                                }
                                countdown = None;
                                lobby_dirty = true;
                            }
                        }
                        ClientMessage::LobbySwitchTeam => {
                            if phase == MatchPhase::Lobby {
                                let (blue_n, red_n) = team_counts(&sessions);
                                if let Some(s) = sessions.get_mut(&peer) {
                                    match s.team {
                                        Team::Blue if red_n < TEAM_SIZE_3V3 => {
                                            s.team = Team::Red;
                                            s.ready = false;
                                        }
                                        Team::Red if blue_n < TEAM_SIZE_3V3 => {
                                            s.team = Team::Blue;
                                            s.ready = false;
                                        }
                                        _ => {}
                                    }
                                }
                                countdown = None;
                                lobby_dirty = true;
                            }
                        }
                        ClientMessage::LobbyToggleReady => {
                            if phase == MatchPhase::Lobby {
                                if let Some(s) = sessions.get_mut(&peer) {
                                    s.ready = !s.ready;
                                }
                                if !sessions.is_empty() && sessions.values().all(|s| s.ready) {
                                    countdown = Some(2.5);
                                } else {
                                    countdown = None;
                                }
                                lobby_dirty = true;
                            }
                        }
                        ClientMessage::LobbySetFillBots(enabled) => {
                            if phase == MatchPhase::Lobby {
                                fill_bots = enabled;
                                lobby_dirty = true;
                            }
                        }
                        ClientMessage::Command { seq, cmd } => {
                            if phase != MatchPhase::InGame {
                                continue;
                            }
                            let Some(sess) = sessions.get_mut(&peer) else {
                                continue;
                            };
                            let Some(uid) = sess.unit_id else {
                                continue;
                            };
                            if seq > sess.last_cmd_seq {
                                sess.last_cmd_seq = seq;
                                apply_player_command(&mut world, uid, cmd);
                            }
                        }
                        ClientMessage::SendPing { kind, pos } => {
                            if phase != MatchPhase::InGame {
                                continue;
                            }
                            let now_i = Instant::now();
                            let relay_info = sessions.get_mut(&peer).and_then(|sess| {
                                while sess
                                    .ping_timestamps
                                    .front()
                                    .is_some_and(|&t| now_i.duration_since(t) > Duration::from_secs(6))
                                {
                                    sess.ping_timestamps.pop_front();
                                }
                                if sess.ping_timestamps.len() >= 5 {
                                    return None;
                                }
                                sess.ping_timestamps.push_back(now_i);
                                Some((sess.net_id, sess.team))
                            });
                            if let Some((sender_net_id, team)) = relay_info {
                                let pmsg = ServerMessage::TeamPing {
                                    sender_net_id,
                                    team,
                                    kind,
                                    pos,
                                };
                                for (&other_peer, other_sess) in &sessions {
                                    if other_sess.team == team {
                                        send_msg_reliable(&mut host, other_peer, &pmsg);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2. Phase step
        match phase {
            MatchPhase::Lobby => {
                if let Some(rem) = &mut countdown {
                    *rem -= FIXED_DT;
                    // Broadcast lobby countdown roughly every 0.25s
                    if world.tick % 15 == 0 {
                        lobby_dirty = true;
                    }
                    if *rem <= 0.0 {
                        countdown = None;
                        start_aram_match(
                            &mut host,
                            &mut world,
                            &mut sessions,
                            &mut roster,
                            fill_bots,
                        );
                        phase = MatchPhase::InGame;
                        match_time_secs = 0.0;
                        lobby_dirty = false;
                        if !quiet {
                            println!(
                                "[BOBA-SERVER] Match started! ({} human players, fill_bots={fill_bots})",
                                sessions.len()
                            );
                        }
                    }
                }

                if lobby_dirty && !sessions.is_empty() {
                    let state = build_lobby_state(&server_name, &sessions, fill_bots, countdown);
                    let msg = ServerMessage::LobbyUpdate(state);
                    for &peer in sessions.keys() {
                        send_msg_reliable(&mut host, peer, &msg);
                    }
                    host.flush();
                    lobby_dirty = false;
                }
                world.tick += 1;
            }
            MatchPhase::InGame => {
                match_time_secs += FIXED_DT;
                world.step(FIXED_DT);

                if !sessions.is_empty() {
                    // 3a. Reliable CombatEvents (zero-clone borrowed encoding!)
                    if !world.events.is_empty() {
                        if encode_combat_events_into(world.tick, &world.events, &mut encode_buf)
                            .is_ok()
                        {
                            for &peer in sessions.keys() {
                                host.send_reliable(peer, CHANNEL_RELIABLE, &encode_buf);
                            }
                        }
                        // Send DeathRecap reliably to any human champion who died on this tick!
                        for ev in &world.events {
                            if let SimEvent::UnitDied { victim_net_id, .. } = *ev {
                                for (&peer, sess) in &sessions {
                                    if sess.net_id == victim_net_id {
                                        if let Some(uid) = sess.unit_id {
                                            if let Some(ref recap) = world.units[uid].last_death_recap {
                                                send_msg_reliable(
                                                    &mut host,
                                                    peer,
                                                    &ServerMessage::DeathRecap(recap.clone()),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // 3b. Unreliable Sequenced 60 Hz WorldSnapshot (zero-clone, zero-alloc, <1 MTU!)
                    let (blue_kills, red_kills) = compute_team_kills(&world);
                    fill_net_units_for_team(&world, Team::Blue, &mut blue_units);
                    fill_net_units_for_team(&world, Team::Red, &mut red_units);
                    fill_net_projectiles_for_team(&world, Team::Blue, &mut blue_projs);
                    fill_net_projectiles_for_team(&world, Team::Red, &mut red_projs);
                    fill_net_zones(&world, &mut zones_buf);
                    relics_buf.clear();
                    for r in &world.relics {
                        relics_buf.push(NetRelic {
                            pos_q: quant_vec2_pos(r.pos),
                            available: r.available(),
                            cooldown_ds: quant_u16_ds(r.cooldown),
                        });
                    }

                    for (&peer, sess) in &sessions {
                        let my_state = sess
                            .unit_id
                            .map(|uid| build_my_player_state(&world, uid))
                            .unwrap_or_default();
                        let (team_units, team_projs) = match sess.team {
                            Team::Red => (red_units.as_slice(), red_projs.as_slice()),
                            _ => (blue_units.as_slice(), blue_projs.as_slice()),
                        };

                        let snap = WorldSnapshotRef {
                            tick: world.tick,
                            last_cmd_seq: sess.last_cmd_seq,
                            match_time_secs,
                            blue_kills,
                            red_kills,
                            winner: world.winner,
                            units: team_units,
                            projectiles: team_projs,
                            zones: &zones_buf,
                            relics: &relics_buf,
                            my_state,
                        };
                        if encode_snapshot_into(&snap, &mut encode_buf).is_ok() {
                            host.send_unreliable_sequenced(peer, CHANNEL_UNRELIABLE, &encode_buf);
                        }
                    }
                    host.flush();
                }
            }
        }

        // 4. Hybrid spin-sleep pacing to exact 60 Hz (eliminates Windows 15.6ms timer jitter!)
        next_tick += tick_dur;
        let now = Instant::now();
        if next_tick > now {
            let rem = next_tick - now;
            const SPIN_MARGIN: Duration = Duration::from_micros(1500);
            if rem > SPIN_MARGIN {
                std::thread::sleep(rem - SPIN_MARGIN);
            }
            while Instant::now() < next_tick {
                std::hint::spin_loop();
            }
        } else if now.duration_since(next_tick) > tick_dur * 3 {
            // Anti-spiral clamp after OS stall/suspend
            next_tick = now;
        }
    }
}

fn start_aram_match(
    host: &mut NetHost,
    world: &mut World,
    sessions: &mut HashMap<PeerHandle, PeerSession>,
    roster: &mut Vec<MatchPlayerInfo>,
    fill_bots: bool,
) {
    *world = World::new(GameMap::aram_bridge());
    world.spawn_map_objectives();
    world.enable_waves = true;
    world.sparring_ai = fill_bots;
    roster.clear();

    // Sort peers deterministically by slot_id
    let mut ordered_peers: Vec<PeerHandle> = sessions.keys().copied().collect();
    ordered_peers.sort_by_key(|p| sessions[p].slot_id);

    let mut blue_idx = 0usize;
    let mut red_idx = 0usize;

    for peer in ordered_peers {
        let sess = sessions.get_mut(&peer).unwrap();
        let spawn = match sess.team {
            Team::Blue => {
                let p = pick_spawn(&world.map, Team::Blue, blue_idx);
                blue_idx += 1;
                p
            }
            _ => {
                let p = pick_spawn(&world.map, Team::Red, red_idx);
                red_idx += 1;
                p
            }
        };
        let uid = world.spawn_champion(sess.champion, sess.team, spawn);
        world.human_units.push(uid);
        let nid = world.units[uid].net_id;
        sess.unit_id = Some(uid);
        sess.net_id = nid;
        sess.last_cmd_seq = 0;

        roster.push(MatchPlayerInfo {
            net_id: nid,
            name: sess.name.clone(),
            team: sess.team,
            champion: sess.champion,
            is_bot: false,
        });
    }

    // Fill remaining 3v3 slots with full-kit AI bots so matches feel alive immediately!
    if fill_bots {
        const BOT_POOL: [ChampionId; 3] = [ChampionId::Valkor, ChampionId::Sylva, ChampionId::Mongo];
        while blue_idx < TEAM_SIZE_3V3 {
            let champ = BOT_POOL[blue_idx % BOT_POOL.len()];
            let spawn = pick_spawn(&world.map, Team::Blue, blue_idx);
            let uid = world.spawn_champion(champ, Team::Blue, spawn);
            roster.push(MatchPlayerInfo {
                net_id: world.units[uid].net_id,
                name: format!("{} (Bot)", champ.meta().name),
                team: Team::Blue,
                champion: champ,
                is_bot: true,
            });
            blue_idx += 1;
        }
        while red_idx < TEAM_SIZE_3V3 {
            let champ = BOT_POOL[red_idx % BOT_POOL.len()];
            let spawn = pick_spawn(&world.map, Team::Red, red_idx);
            let uid = world.spawn_champion(champ, Team::Red, spawn);
            roster.push(MatchPlayerInfo {
                net_id: world.units[uid].net_id,
                name: format!("{} (Bot)", champ.meta().name),
                team: Team::Red,
                champion: champ,
                is_bot: true,
            });
            red_idx += 1;
        }
    }

    // Notify every connected player with their assigned net_id & full match roster
    for (&peer, sess) in sessions.iter() {
        send_msg_reliable(
            host,
            peer,
            &ServerMessage::MatchStarted {
                player_net_id: sess.net_id,
                team: sess.team,
                server_tick: world.tick,
                roster: roster.clone(),
            },
        );
    }
    host.flush();
}

fn build_lobby_state(
    server_name: &str,
    sessions: &HashMap<PeerHandle, PeerSession>,
    fill_bots: bool,
    countdown: Option<f32>,
) -> LobbyState {
    let mut slots: Vec<LobbySlotInfo> = sessions
        .values()
        .map(|s| LobbySlotInfo {
            slot_id: s.slot_id,
            name: s.name.clone(),
            team: s.team,
            champion: s.champion,
            ready: s.ready,
            is_bot: false,
        })
        .collect();
    slots.sort_by_key(|s| s.slot_id);

    if fill_bots {
        let (mut blue_n, mut red_n) = team_counts(sessions);
        const BOT_POOL: [ChampionId; 3] = [ChampionId::Valkor, ChampionId::Sylva, ChampionId::Mongo];
        let mut bot_id = 100u32;
        while blue_n < TEAM_SIZE_3V3 {
            let c = BOT_POOL[blue_n % BOT_POOL.len()];
            slots.push(LobbySlotInfo {
                slot_id: bot_id,
                name: format!("{} (Bot)", c.meta().name),
                team: Team::Blue,
                champion: c,
                ready: true,
                is_bot: true,
            });
            bot_id += 1;
            blue_n += 1;
        }
        while red_n < TEAM_SIZE_3V3 {
            let c = BOT_POOL[red_n % BOT_POOL.len()];
            slots.push(LobbySlotInfo {
                slot_id: bot_id,
                name: format!("{} (Bot)", c.meta().name),
                team: Team::Red,
                champion: c,
                ready: true,
                is_bot: true,
            });
            bot_id += 1;
            red_n += 1;
        }
    }

    LobbyState {
        server_name: server_name.to_string(),
        slots,
        fill_bots,
        countdown_secs: countdown,
    }
}

fn apply_player_command(world: &mut World, uid: UnitId, cmd: PlayerCommand) {
    match cmd {
        PlayerCommand::MoveTo(dest) => {
            world.order_move(uid, dest);
        }
        PlayerCommand::Stop => {
            world.order_stop(uid);
        }
        PlayerCommand::AttackUnit { target_net_id } => {
            if let Some(tid) = world.find_by_net_id(target_net_id) {
                world.order_attack_unit(uid, tid);
            }
        }
        PlayerCommand::AttackMove { dest, on_cursor } => {
            world.order_attack_move_with_mode(uid, dest, on_cursor);
        }
        PlayerCommand::CastSpell {
            slot,
            target_pos,
            target_net_id,
        } => {
            let tid = target_net_id.and_then(|nid| world.find_by_net_id(nid));
            world.order_cast_spell(uid, slot, target_pos, tid);
        }
        PlayerCommand::SelectChampion(champ) => {
            world.set_champion(uid, champ);
        }
    }
}

fn fill_net_units_for_team(world: &World, viewer: Team, out: &mut Vec<NetUnit>) {
    out.clear();
    for u in world.units.values() {
        if !world.vision.is_unit_visible_to(&world.map, viewer, u) {
            continue;
        }
        let cc = u.primary_cc.map(|(flag, rem, dur)| NetCc {
            flag,
            rem_ms: (rem * 1000.0).clamp(0.0, 65000.0) as u16,
            dur_ms: (dur * 1000.0).clamp(50.0, 65000.0) as u16,
        });
        let turret = if matches!(u.kind, boba_sim::UnitKind::Turret { .. }) {
            let laser = u
                .attack_target
                .and_then(|tid| world.units.get(tid).map(|t| t.net_id))
                .unwrap_or(0);
            Some(NetTurretExtra {
                heat: u.turret_ramp,
                laser_target_net_id: laser,
            })
        } else {
            None
        };
        let champ = if u.kind.is_champion() {
            let (ult_cd_ds, ult_max_cd_ds) = if u.team == viewer {
                (
                    quant_u16_ds(u.spells.slots[3].cooldown),
                    quant_u16_ds(u.spells.slots[3].max_cooldown),
                )
            } else {
                (0, 0)
            };
            Some(NetChampExtra {
                mana: quant_u16_int(u.mana),
                max_mana: quant_u16_int(u.max_mana()),
                ap: quant_u16_int(u.stats.ap),
                ult_cd_ds,
                ult_max_cd_ds,
                respawn_ds: quant_u16_ds(u.respawn_timer),
                kills: u.kills,
                deaths: u.deaths,
            })
        } else {
            None
        };
        let mut flags = 0u8;
        if u.alive {
            flags |= NET_FLAG_ALIVE;
        }
        if u.is_moving() {
            flags |= NET_FLAG_MOVING;
        }
        if u.hit_flash_timer > 0.0 {
            flags |= NET_FLAG_HIT_FLASH;
        }
        if u.buffs.has(BuffKind::MongoQMark) {
            flags |= NET_FLAG_MARKED;
        }
        if u.structure_invulnerable {
            flags |= NET_FLAG_STRUCT_INVULN;
        }
        if u.turret_reinforced {
            flags |= NET_FLAG_TURRET_REINFORCED;
        }
        out.push(NetUnit {
            net_id: u.net_id,
            team: u.team,
            kind: u.kind,
            pos_q: quant_vec2_pos(u.pos),
            height_q: quant_height(u.height),
            facing_q: quant_angle(u.facing),
            radius_cm: quant_radius_cm(u.radius),
            hp: quant_u16_int(u.hp),
            max_hp: quant_u16_int(u.max_hp()),
            shield: quant_u16_int(u.shields.total()),
            ad: quant_u16_int(u.stats.ad),
            armor: quant_u16_int(u.stats.armor),
            mr: quant_u16_int(u.stats.mr),
            move_speed_cm: quant_u16_cm(u.stats.move_speed),
            in_bush: u.in_bush,
            flags,
            anim_state: u.anim_state,
            status: u.status,
            champ,
            cc,
            turret,
        });
    }
}

fn fill_net_projectiles_for_team(world: &World, viewer: Team, out: &mut Vec<NetProjectile>) {
    out.clear();
    for p in world.projectiles.values() {
        if p.team != viewer && !world.vision.is_point_visible_to(&world.map, viewer, p.pos) {
            continue;
        }
        let (dir, facing) = match p.kind {
            ProjectileKind::Linear { dir, .. } => (dir, dir.y.atan2(dir.x)),
            ProjectileKind::Homing { target } => {
                let d = world
                    .units
                    .get(target)
                    .map_or(Vec2::X, |t| (t.pos - p.pos).normalize_or_zero());
                (d, d.y.atan2(d.x))
            }
        };
        out.push(NetProjectile {
            net_id: p.net_id,
            team: p.team,
            pos_q: quant_vec2_pos(p.pos),
            vel_q: quant_vec2_pos(dir * p.speed),
            facing_q: quant_angle(facing),
            radius_cm: quant_radius_cm(p.radius),
            visual: p.visual,
        });
    }
}

fn fill_net_zones(world: &World, out: &mut Vec<NetZone>) {
    out.clear();
    for z in world.zones.values() {
        let prog = (z.elapsed / z.duration.max(0.01)).clamp(0.0, 1.0);
        out.push(NetZone {
            net_id: z.net_id,
            team: z.team,
            pos_q: quant_vec2_pos(z.pos),
            radius_cm: quant_u16_cm(z.radius),
            progress_u8: (prog * 255.0).round() as u8,
            visual: z.visual,
        });
    }
}

fn build_my_player_state(world: &World, uid: UnitId) -> MyPlayerState {
    let Some(me) = world.units.get(uid) else {
        return MyPlayerState::default();
    };
    MyPlayerState {
        ad: me.stats.ad,
        ap: me.stats.ap,
        armor: me.stats.armor,
        mr: me.stats.mr,
        attack_speed: me.stats.attack_speed,
        attack_range: me.stats.attack_range,
        move_speed: me.stats.move_speed,
        cooldowns: [
            me.spells.slots[0].cooldown,
            me.spells.slots[1].cooldown,
            me.spells.slots[2].cooldown,
            me.spells.slots[3].cooldown,
        ],
        max_cooldowns: [
            me.spells.slots[0].max_cooldown,
            me.spells.slots[1].max_cooldown,
            me.spells.slots[2].max_cooldown,
            me.spells.slots[3].max_cooldown,
        ],
        recasts: [
            me.spells.slots[0].recast_timer,
            me.spells.slots[1].recast_timer,
            me.spells.slots[2].recast_timer,
            me.spells.slots[3].recast_timer,
        ],
        passive_stacks: me.spells.passive_stacks,
        passive_cd: me.spells.passive_cd,
        attack_target_net_id: me
            .attack_target
            .and_then(|tid| world.units.get(tid).map(|t| t.net_id)),
        buffered_slot: me.buffered_input.map(|b| b.slot),
        cast_progress: me
            .cast_state
            .map(|c| (1.0 - c.remaining / c.duration.max(0.01)).clamp(0.0, 1.0))
            .unwrap_or(0.0),
        kills: me.kills,
        deaths: me.deaths,
    }
}

fn compute_team_kills(world: &World) -> (u16, u16) {
    let mut blue = 0u16;
    let mut red = 0u16;
    for u in world.units.values() {
        match u.team {
            Team::Blue => blue = blue.saturating_add(u.kills),
            Team::Red => red = red.saturating_add(u.kills),
            Team::Neutral => {}
        }
    }
    (blue, red)
}

fn team_counts(sessions: &HashMap<PeerHandle, PeerSession>) -> (usize, usize) {
    let mut b = 0;
    let mut r = 0;
    for s in sessions.values() {
        match s.team {
            Team::Blue => b += 1,
            Team::Red => r += 1,
            Team::Neutral => {}
        }
    }
    (b, r)
}

fn pick_spawn(map: &GameMap, team: Team, idx: usize) -> Vec2 {
    match team {
        Team::Blue => map.blue_spawns[idx % map.blue_spawns.len()],
        Team::Red => map.red_spawns[idx % map.red_spawns.len()],
        Team::Neutral => Vec2::ZERO,
    }
}

fn sanitize_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(18)
        .collect::<String>()
        .trim()
        .to_string()
}

fn sanitize_server_name(raw: &str) -> String {
    let s: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(30)
        .collect::<String>()
        .trim()
        .to_string();
    if s.is_empty() {
        "Lumbridge Bridge".to_string()
    } else {
        s
    }
}

fn send_msg_reliable(host: &mut NetHost, peer: PeerHandle, msg: &ServerMessage) {
    if let Ok(bytes) = encode(msg) {
        host.send_reliable(peer, CHANNEL_RELIABLE, &bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use boba_net::NetEvent;
    use boba_protocol::SpellSlot;

    #[test]
    fn two_clients_complete_lobby_and_play_authoritative_match() {
        let port = 18777;
        let mut server =
            EmbeddedServer::spawn(port, "Test Bridge").expect("spawn embedded server");

        let mut c1 = NetHost::new_client(NUM_CHANNELS).unwrap();
        let p1 = c1.connect("127.0.0.1", port, NUM_CHANNELS).unwrap();
        let mut c2 = NetHost::new_client(NUM_CHANNELS).unwrap();
        let p2 = c2.connect("127.0.0.1", port, NUM_CHANNELS).unwrap();

        let mut c1_conn = false;
        let mut c2_conn = false;
        let mut c1_started = false;
        let mut c2_started = false;
        let mut c1_snaps = 0u32;
        let mut c1_got_pong = false;
        let mut c1_sent_cmd = false;

        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline && !(c1_started && c2_started && c1_snaps >= 5 && c1_got_pong) {
            while let Some(ev) = c1.poll(0) {
                match ev {
                    NetEvent::Connect { .. } => {
                        c1_conn = true;
                        c1.send_reliable(p1, CHANNEL_RELIABLE, &encode(&ClientMessage::Hello { name: "Pujas".into() }).unwrap());
                        c1.send_reliable(p1, CHANNEL_RELIABLE, &encode(&ClientMessage::LobbySelectChampion(ChampionId::Sylva)).unwrap());
                        c1.send_reliable(p1, CHANNEL_RELIABLE, &encode(&ClientMessage::LobbyToggleReady).unwrap());
                        c1.send_unreliable_sequenced(p1, CHANNEL_UNRELIABLE, &encode(&ClientMessage::Ping { client_time_ms: 42 }).unwrap());
                        c1.flush();
                    }
                    NetEvent::Receive { data, .. } => {
                        if let Ok(msg) = decode::<ServerMessage>(&data) {
                            match msg {
                                ServerMessage::MatchStarted { roster, .. } => {
                                    assert_eq!(roster.len(), 6, "3v3 with bots should spawn 6 champions");
                                    c1_started = true;
                                }
                                ServerMessage::Snapshot(s) => {
                                    c1_snaps += 1;
                                    if !c1_sent_cmd {
                                        c1_sent_cmd = true;
                                        let cmd = ClientMessage::Command {
                                            seq: 1,
                                            cmd: PlayerCommand::CastSpell {
                                                slot: SpellSlot::W,
                                                target_pos: Vec2::ZERO,
                                                target_net_id: None,
                                            },
                                        };
                                        c1.send_reliable(p1, CHANNEL_RELIABLE, &encode(&cmd).unwrap());
                                        c1.flush();
                                    }
                                    // Blue sees its 3 teammates + 10 map structures (enemies in Red base are hidden by anti-maphack Fog of War!)
                                    assert!(s.units.len() >= 13 && s.units.len() <= 16);
                                    let red_champs_visible = s
                                        .units
                                        .iter()
                                        .filter(|u| u.team == Team::Red && u.kind.is_champion())
                                        .count();
                                    assert_eq!(red_champs_visible, 0, "anti-maphack must hide enemies in Red fountain fog");
                                }
                                ServerMessage::Pong { client_time_ms, .. } => {
                                    assert_eq!(client_time_ms, 42);
                                    c1_got_pong = true;
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            while let Some(ev) = c2.poll(0) {
                match ev {
                    NetEvent::Connect { .. } => {
                        c2_conn = true;
                        c2.send_reliable(p2, CHANNEL_RELIABLE, &encode(&ClientMessage::Hello { name: "Amigo".into() }).unwrap());
                        c2.send_reliable(p2, CHANNEL_RELIABLE, &encode(&ClientMessage::LobbySelectChampion(ChampionId::Valkor)).unwrap());
                        c2.send_reliable(p2, CHANNEL_RELIABLE, &encode(&ClientMessage::LobbyToggleReady).unwrap());
                        c2.flush();
                    }
                    NetEvent::Receive { data, .. } => {
                        if let Ok(ServerMessage::MatchStarted { .. }) = decode::<ServerMessage>(&data) {
                            c2_started = true;
                        }
                    }
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }

        assert!(c1_conn && c2_conn, "both clients should connect");
        assert!(c1_started && c2_started, "both clients should transition to MatchStarted");
        assert!(c1_snaps >= 5, "client should receive 60Hz snapshots");
        assert!(c1_got_pong, "client should receive Pong RTT reply");

        // Disconnect both clients and verify server cleanly resets back to Lobby for a new client
        c1.disconnect(p1);
        c1.flush();
        c2.disconnect(p2);
        c2.flush();
        std::thread::sleep(Duration::from_millis(120));

        let mut c3 = NetHost::new_client(NUM_CHANNELS).unwrap();
        let _p3 = c3.connect("127.0.0.1", port, NUM_CHANNELS).unwrap();
        let mut c3_got_lobby = false;
        let dl2 = Instant::now() + Duration::from_secs(2);
        while Instant::now() < dl2 && !c3_got_lobby {
            if let Some(NetEvent::Receive { data, .. }) = c3.poll(20) {
                if let Ok(ServerMessage::LobbyUpdate(_)) = decode::<ServerMessage>(&data) {
                    c3_got_lobby = true;
                }
            }
        }
        assert!(c3_got_lobby, "server should reset back to Lobby once all humans disconnect");

        server.stop();
    }
}
