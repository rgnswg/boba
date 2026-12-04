use boba_net::{NetEventRef, NetHost, PeerHandle};
use boba_protocol::{
    CHANNEL_RELIABLE, CHANNEL_UNRELIABLE, CHANNEL_VOICE, ClientMessage, DISCOVERY_PORT, LAN_DISCOVERY_MAGIC,
    LanDiscoveryPing, LanDiscoveryPong, LobbySlotInfo, LobbyState, MatchPlayerInfo, MyPlayerState,
    NET_FLAG_ALIVE, NET_FLAG_HIT_FLASH, NET_FLAG_MARKED, NET_FLAG_MOVING, NET_FLAG_STRUCT_INVULN,
    NET_FLAG_TURRET_REINFORCED, NUM_CHANNELS, NetCc, NetChampExtra, NetProjectile, NetRelic,
    NetTurretExtra, NetUnit, NetZone, PlayerCommand, ServerMessage, ServerOptions, SurrenderStatus, SurrenderVoteInfo, TEAM_SIZE_3V3,
    VOICE_FRAME_BYTES, VOICE_RELAY_BYTES, WorldSnapshotRef, decode, encode, encode_combat_events_into, encode_into, encode_snapshot_into,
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

/// With bots off, a disconnected player's champion stands idle this long
/// (match seconds) waiting for them to reconnect before it is removed.
const RECONNECT_HOLD_SECS: f32 = 60.0;

/// A voice stream is 50 packets/s; slightly more is allowed for clock drift.
const VOICE_PACKETS_PER_SEC: f32 = 60.0;
const VOICE_BURST_PACKETS: f32 = 20.0;

const STARTERS: [ChampionId; 3] = [ChampionId::Mongo, ChampionId::Sylva, ChampionId::Valkor];
const BOT_POOL: [ChampionId; 3] = [ChampionId::Valkor, ChampionId::Sylva, ChampionId::Mongo];

struct PeerSession {
    slot_id: u32,
    /// Client identity from `Hello` (0 = unknown, never matches anything).
    token: u64,
    name: String,
    team: Team,
    champion: ChampionId,
    ready: bool,
    /// `Hello` received. Mid-match joiners are only placed after it, so a
    /// reconnecting player can be matched to their old champion.
    greeted: bool,
    unit_id: Option<UnitId>,
    net_id: u32,
    last_cmd_seq: u32,
    ping_timestamps: VecDeque<Instant>,
    /// Voice packets this player may still send right now, refilled over time.
    voice_budget: f32,
    voice_at: Instant,
}

/// A player who left mid-match. Their champion stays in the world (bot-driven,
/// or idle when bots are off) so the same token can reclaim it.
struct DepartedPlayer {
    token: u64,
    unit_id: UnitId,
    left_at_secs: f32,
}

/// Server settings fixed at creation. Only the host (if any) may change
/// `fill_bots` and `options` afterwards, and only in the lobby.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub server_name: String,
    pub fill_bots: bool,
    pub options: ServerOptions,
    /// Token of the player who created the server; `None` for dedicated servers.
    pub host_token: Option<u64>,
    /// Earliest match time (seconds) a team may start a surrender vote.
    pub surrender_after_secs: f32,
}

impl ServerConfig {
    pub fn new(server_name: impl Into<String>) -> Self {
        Self {
            server_name: server_name.into(),
            fill_bots: true,
            options: ServerOptions::default(),
            host_token: None,
            surrender_after_secs: SURRENDER_AFTER_SECS,
        }
    }
}

/// Default earliest surrender time: 3:00 of game time.
pub const SURRENDER_AFTER_SECS: f32 = 180.0;
/// How long a surrender vote stays open.
const SURRENDER_VOTE_SECS: f32 = 30.0;
/// Wait after a failed vote before that team can start another.
const SURRENDER_COOLDOWN_SECS: f32 = 60.0;

/// Yes votes needed out of `voters` humans: two thirds, rounded up
/// (1 -> 1, 2 -> 2, 3 -> 2).
pub fn surrender_votes_needed(voters: usize) -> usize {
    (voters * 2).div_ceil(3)
}

/// One team's running surrender vote. Votes are keyed by peer; only peers
/// still on the team count when tallying.
struct SurrenderVote {
    started_at: f32,
    votes: Vec<(PeerHandle, bool)>,
}

pub struct EmbeddedServer {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    pub port: u16,
    pub server_name: String,
}

impl EmbeddedServer {
    pub fn spawn(port: u16, mut config: ServerConfig) -> Result<Self, String> {
        config.server_name = sanitize_server_name(&config.server_name);
        // Bind eagerly on caller thread so port-bind errors are returned immediately!
        let host = NetHost::bind_server(port, MAX_PEERS, NUM_CHANNELS)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = stop.clone();
        let server_name = config.server_name.clone();

        // Safety: NetHost is exclusively owned by the server thread once moved in.
        let handle = std::thread::Builder::new()
            .name(format!("boba-server-{port}"))
            .spawn(move || {
                run_server_with_host(host, port, config, stop_bg, true);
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

pub fn run_dedicated_server(port: u16, mut config: ServerConfig) {
    config.server_name = sanitize_server_name(&config.server_name);
    let host = NetHost::bind_server(port, MAX_PEERS, NUM_CHANNELS)
        .expect("Failed to start ENet server");
    let stop = Arc::new(AtomicBool::new(false));
    run_server_with_host(host, port, config, stop, false);
}

/// Session, lobby and match-membership state. Snapshot encoding stays in the
/// tick loop; everything about who controls which champion lives here.
struct Server {
    host: NetHost,
    server_name: String,
    host_token: Option<u64>,
    quiet: bool,
    phase: MatchPhase,
    fill_bots: bool,
    options: ServerOptions,
    countdown: Option<f32>,
    next_slot_id: u32,
    sessions: HashMap<PeerHandle, PeerSession>,
    world: World,
    roster: Vec<MatchPlayerInfo>,
    departed: Vec<DepartedPlayer>,
    /// Lobby picks of players who left the lobby, restored if they come back.
    lobby_memory: HashMap<u64, (Team, ChampionId)>,
    match_time_secs: f32,
    lobby_dirty: bool,
    surrender_after_secs: f32,
    /// Indexed by `team_idx` (Blue 0, Red 1).
    surrender: [Option<SurrenderVote>; 2],
    surrender_ready_at: [f32; 2],
}

fn team_idx(team: Team) -> usize {
    usize::from(team != Team::Blue)
}

impl Server {
    fn new(host: NetHost, config: ServerConfig, quiet: bool) -> Self {
        Self {
            host,
            server_name: config.server_name,
            host_token: config.host_token.filter(|&t| t != 0),
            quiet,
            phase: MatchPhase::Lobby,
            fill_bots: config.fill_bots,
            options: config.options,
            countdown: None,
            next_slot_id: 1,
            sessions: HashMap::new(),
            world: World::new(GameMap::aram_bridge()),
            roster: Vec::new(),
            departed: Vec::new(),
            lobby_memory: HashMap::new(),
            match_time_secs: 0.0,
            lobby_dirty: false,
            surrender_after_secs: config.surrender_after_secs,
            surrender: [None, None],
            surrender_ready_at: [0.0; 2],
        }
    }

    fn log(&self, msg: impl FnOnce() -> String) {
        if !self.quiet {
            println!("[BOBA-SERVER] {}", msg());
        }
    }

    fn is_host(&self, peer: PeerHandle) -> bool {
        match (self.host_token, self.sessions.get(&peer)) {
            (Some(t), Some(s)) => s.token == t,
            _ => false,
        }
    }

    // ---------------------------------------------------------------- connect

    fn on_connect(&mut self, peer: PeerHandle) {
        let slot_id = self.next_slot_id;
        self.next_slot_id += 1;
        let (blue_n, red_n) = team_counts(&self.sessions);
        let team = if blue_n <= red_n { Team::Blue } else { Team::Red };
        self.sessions.insert(
            peer,
            PeerSession {
                slot_id,
                token: 0,
                name: format!("Player {slot_id}"),
                team,
                champion: STARTERS[(slot_id as usize - 1) % STARTERS.len()],
                ready: false,
                greeted: false,
                unit_id: None,
                net_id: 0,
                last_cmd_seq: 0,
                ping_timestamps: VecDeque::with_capacity(8),
                voice_budget: VOICE_BURST_PACKETS,
                voice_at: Instant::now(),
            },
        );
        send_msg_reliable(
            &mut self.host,
            peer,
            &ServerMessage::Welcome {
                player_slot_id: slot_id,
                team,
                server_tick: self.world.tick,
            },
        );
        if self.phase == MatchPhase::Lobby {
            self.countdown = None;
            self.lobby_dirty = true;
        }
        self.log(|| format!("Peer connected slot={slot_id} ({}/{MAX_PEERS})", self.sessions.len()));
    }

    fn on_hello(&mut self, peer: PeerHandle, name: &str, token: u64) {
        // Same identity already connected (e.g. client crashed and ENet has not
        // timed the old peer out yet): drop the stale session first.
        if token != 0 {
            let stale: Vec<PeerHandle> = self
                .sessions
                .iter()
                .filter(|(p, s)| **p != peer && s.token == token)
                .map(|(p, _)| *p)
                .collect();
            for old in stale {
                self.on_disconnect(old);
                self.host.disconnect(old);
            }
        }

        let clean = sanitize_name(name);
        let (blue_n, red_n) = team_counts(&self.sessions);
        let Some(s) = self.sessions.get_mut(&peer) else { return };
        if !clean.is_empty() {
            s.name = clean;
        }
        s.token = token;
        s.greeted = true;

        match self.phase {
            MatchPhase::Lobby => {
                if let Some(&(team, champ)) = self.lobby_memory.get(&token) {
                    s.champion = champ;
                    // Restore the old team only if it has room (this session is
                    // currently counted on `s.team`).
                    let room = match team {
                        Team::Blue => blue_n - usize::from(s.team == Team::Blue) < TEAM_SIZE_3V3,
                        Team::Red => red_n - usize::from(s.team == Team::Red) < TEAM_SIZE_3V3,
                        Team::Neutral => false,
                    };
                    if room {
                        s.team = team;
                    }
                }
                self.lobby_dirty = true;
            }
            MatchPhase::InGame => {
                if s.unit_id.is_none() && !self.place_in_match(peer) {
                    self.log(|| "Match full of human players, refusing join".to_string());
                    self.sessions.remove(&peer);
                    self.host.disconnect(peer);
                }
            }
        }
    }

    fn on_disconnect(&mut self, peer: PeerHandle) {
        let Some(sess) = self.sessions.remove(&peer) else { return };
        match self.phase {
            MatchPhase::Lobby => {
                if sess.token != 0 {
                    self.lobby_memory.insert(sess.token, (sess.team, sess.champion));
                }
                self.countdown = None;
                self.lobby_dirty = true;
            }
            MatchPhase::InGame => {
                if let Some(uid) = sess.unit_id {
                    if sess.token == 0 && !self.fill_bots {
                        // Nobody can reclaim it and no bot can drive it.
                        self.remove_champion(uid);
                    } else {
                        self.release_to_bot(uid);
                        if sess.token != 0 {
                            self.departed.push(DepartedPlayer {
                                token: sess.token,
                                unit_id: uid,
                                left_at_secs: self.match_time_secs,
                            });
                        }
                    }
                    self.broadcast_roster(None);
                }
            }
        }
        self.log(|| format!("Peer disconnected slot={} ({}/{MAX_PEERS})", sess.slot_id, self.sessions.len()));

        // Return to a fresh Lobby when all humans leave.
        if self.sessions.is_empty() && self.phase == MatchPhase::InGame {
            self.phase = MatchPhase::Lobby;
            self.world = World::new(GameMap::aram_bridge());
            self.roster.clear();
            self.departed.clear();
            self.match_time_secs = 0.0;
            self.log(|| "Match empty, reset to Lobby.".to_string());
        }
    }

    // ------------------------------------------------------- match membership

    /// Champion units on `team` that no human controls, in deterministic order.
    fn bot_units(&self, team: Team, reserved: bool) -> Option<UnitId> {
        self.world
            .units
            .iter()
            .filter(|(id, u)| {
                u.team == team && u.kind.is_champion() && !self.world.human_units.contains(id)
            })
            .map(|(id, _)| id)
            .find(|id| self.departed.iter().any(|d| d.unit_id == *id) == reserved)
    }

    fn champion_count(&self, team: Team) -> usize {
        self.world
            .units
            .values()
            .filter(|u| u.team == team && u.kind.is_champion())
            .count()
    }

    fn human_count(&self, team: Team) -> usize {
        self.sessions
            .values()
            .filter(|s| s.unit_id.is_some() && s.team == team)
            .count()
    }

    /// Puts a greeted session into the running match. Order: reclaim own
    /// champion, take a free bot, spawn into a team with room, and last take a
    /// champion still reserved for a disconnected player. Returns false if full.
    fn place_in_match(&mut self, peer: PeerHandle) -> bool {
        let Some(token) = self.sessions.get(&peer).map(|s| s.token) else { return false };
        if token != 0 {
            if let Some(i) = self.departed.iter().position(|d| d.token == token) {
                let d = self.departed.remove(i);
                if self.world.units.contains_key(d.unit_id) && !self.world.human_units.contains(&d.unit_id) {
                    self.take_over(peer, d.unit_id);
                    return true;
                }
            }
        }

        let order = if self.human_count(Team::Blue) <= self.human_count(Team::Red) {
            [Team::Blue, Team::Red]
        } else {
            [Team::Red, Team::Blue]
        };
        for team in order {
            if let Some(uid) = self.bot_units(team, false) {
                self.take_over(peer, uid);
                return true;
            }
        }
        for team in order {
            if self.champion_count(team) < TEAM_SIZE_3V3 {
                self.spawn_for(peer, team);
                return true;
            }
        }
        for team in order {
            if let Some(uid) = self.bot_units(team, true) {
                self.take_over(peer, uid);
                return true;
            }
        }
        false
    }

    /// Gives `peer` control of an existing champion and tells everyone.
    fn take_over(&mut self, peer: PeerHandle, uid: UnitId) {
        self.departed.retain(|d| d.unit_id != uid);
        if !self.world.human_units.contains(&uid) {
            self.world.human_units.push(uid);
        }
        self.world.order_stop(uid);
        let (team, net_id, champion) = {
            let u = &self.world.units[uid];
            let champ = match u.kind {
                boba_sim::UnitKind::Champion(c) => c,
                _ => ChampionId::Mongo,
            };
            (u.team, u.net_id, champ)
        };
        let Some(s) = self.sessions.get_mut(&peer) else { return };
        s.unit_id = Some(uid);
        s.net_id = net_id;
        s.team = team;
        s.champion = champion;
        s.last_cmd_seq = 0;
        let info = MatchPlayerInfo { net_id, name: s.name.clone(), team, champion, is_bot: false };
        match self.roster.iter_mut().find(|r| r.net_id == net_id) {
            Some(r) => *r = info,
            None => self.roster.push(info),
        }
        self.send_match_started(peer);
        self.broadcast_roster(Some(peer));
        self.log(|| format!("Player took control of net_id={net_id} ({team:?})"));
    }

    /// Spawns a new champion for `peer` on `team` and gives them control.
    fn spawn_for(&mut self, peer: PeerHandle, team: Team) {
        let Some(champ) = self.sessions.get(&peer).map(|s| s.champion) else { return };
        let idx = self.champion_count(team);
        let spawn = pick_spawn(&self.world.map, team, idx);
        let uid = self.world.spawn_champion(champ, team, spawn);
        self.take_over(peer, uid);
    }

    /// The human controlling `uid` leaves it: the bot AI drives it from now on
    /// (when bots are off it stands idle). Same champion, level, HP and spot.
    fn release_to_bot(&mut self, uid: UnitId) {
        self.world.human_units.retain(|&h| h != uid);
        let Some(u) = self.world.units.get(uid) else { return };
        let net_id = u.net_id;
        if let Some(r) = self.roster.iter_mut().find(|r| r.net_id == net_id) {
            r.name = format!("{} (Bot)", r.champion.meta().name);
            r.is_bot = true;
        }
    }

    fn remove_champion(&mut self, uid: UnitId) {
        self.world.human_units.retain(|&h| h != uid);
        if let Some(u) = self.world.units.get(uid) {
            let net_id = u.net_id;
            self.roster.retain(|r| r.net_id != net_id);
        }
        self.departed.retain(|d| d.unit_id != uid);
        self.world.remove_unit(uid);
    }

    /// Mid-match champion swap (host option). Only while dead or on your own
    /// fountain, never out on the lane. Never heals or revives.
    fn swap_champion(&mut self, peer: PeerHandle, champ: ChampionId) {
        if !self.options.allow_champion_swap {
            return;
        }
        let Some(s) = self.sessions.get_mut(&peer) else { return };
        let Some(uid) = s.unit_id else { return };
        if s.champion == champ || !self.world.can_swap_champion(uid) {
            return;
        }
        s.champion = champ;
        let net_id = s.net_id;
        self.world.swap_champion_keep_state(uid, champ);
        if let Some(r) = self.roster.iter_mut().find(|r| r.net_id == net_id) {
            r.champion = champ;
        }
        self.broadcast_roster(None);
    }

    /// Mid-match team swap (host option): take a bot on the other team (or
    /// spawn there if it has room). The old champion goes to a bot, or is
    /// removed when bots are off. Refused if the other team is full of humans.
    fn swap_team(&mut self, peer: PeerHandle) {
        if !self.options.allow_team_swap {
            return;
        }
        let Some((old_uid, team)) = self.sessions.get(&peer).and_then(|s| Some((s.unit_id?, s.team))) else {
            return;
        };
        let other = match team {
            Team::Blue => Team::Red,
            _ => Team::Blue,
        };
        let target = self.bot_units(other, false).or_else(|| self.bot_units(other, true));
        let has_room = self.champion_count(other) < TEAM_SIZE_3V3;
        if target.is_none() && !has_room {
            return;
        }
        if self.fill_bots {
            self.release_to_bot(old_uid);
        } else {
            self.remove_champion(old_uid);
        }
        match target {
            Some(uid) => self.take_over(peer, uid),
            None => self.spawn_for(peer, other),
        }
    }

    /// With bots off, idle champions of players who never came back are removed.
    fn expire_departed(&mut self) {
        if self.fill_bots {
            return;
        }
        let now = self.match_time_secs;
        let expired: Vec<UnitId> = self
            .departed
            .iter()
            .filter(|d| now - d.left_at_secs >= RECONNECT_HOLD_SECS)
            .map(|d| d.unit_id)
            .collect();
        if expired.is_empty() {
            return;
        }
        for uid in expired {
            self.remove_champion(uid);
        }
        self.broadcast_roster(None);
    }

    fn send_match_started(&mut self, peer: PeerHandle) {
        let Some(s) = self.sessions.get(&peer) else { return };
        let msg = ServerMessage::MatchStarted {
            player_net_id: s.net_id,
            team: s.team,
            server_tick: self.world.tick,
            roster: self.roster.clone(),
            options: self.options,
        };
        send_msg_reliable(&mut self.host, peer, &msg);
    }

    /// Sends the roster to every in-match player (optionally skipping one who
    /// just got it inside `MatchStarted`).
    fn broadcast_roster(&mut self, except: Option<PeerHandle>) {
        let Ok(bytes) = encode(&ServerMessage::RosterUpdate(self.roster.clone())) else { return };
        for (&peer, s) in &self.sessions {
            if s.unit_id.is_some() && Some(peer) != except {
                self.host.send_reliable(peer, CHANNEL_RELIABLE, &bytes);
            }
        }
    }

    // -------------------------------------------------------------- surrender

    fn surrender_vote(&mut self, peer: PeerHandle, yes: bool) {
        let Some(team) = self.sessions.get(&peer).map(|s| s.team) else { return };
        if self.world.winner.is_some() {
            return;
        }
        let t = team_idx(team);
        let now = self.match_time_secs;
        match &mut self.surrender[t] {
            Some(vote) => {
                if !vote.votes.iter().any(|(p, _)| *p == peer) {
                    vote.votes.push((peer, yes));
                }
            }
            None => {
                // Only a yes can start a vote; refuse too early or on cooldown.
                if !yes {
                    return;
                }
                let ready_at = self.surrender_after_secs.max(self.surrender_ready_at[t]);
                if now < ready_at {
                    let status = if now < self.surrender_after_secs {
                        SurrenderStatus::TooEarly
                    } else {
                        SurrenderStatus::Cooldown
                    };
                    let info = SurrenderVoteInfo {
                        yes: 0,
                        no: 0,
                        needed: 0,
                        voters: 0,
                        you_voted: false,
                        time_ds: ((ready_at - now) * 10.0).ceil() as u16,
                        status,
                    };
                    send_msg_reliable(&mut self.host, peer, &ServerMessage::SurrenderVote(info));
                    return;
                }
                self.log(|| format!("{team:?} started a surrender vote"));
                self.surrender[t] = Some(SurrenderVote { started_at: now, votes: vec![(peer, true)] });
            }
        }
        self.tally_surrender(team, true);
    }

    /// Resolves a team's vote (pass, fail or timeout). `announce` sends the
    /// current tally to the team even if nothing was decided.
    fn tally_surrender(&mut self, team: Team, announce: bool) {
        let t = team_idx(team);
        let Some(vote) = &self.surrender[t] else { return };
        let voters: Vec<PeerHandle> = self
            .sessions
            .iter()
            .filter(|(_, s)| s.team == team && s.unit_id.is_some())
            .map(|(p, _)| *p)
            .collect();
        let counted = |want: bool| {
            vote.votes.iter().filter(|(p, v)| *v == want && voters.contains(p)).count()
        };
        let (yes, no) = (counted(true), counted(false));
        let needed = surrender_votes_needed(voters.len());
        let elapsed = self.match_time_secs - vote.started_at;
        let status = if voters.is_empty() {
            SurrenderStatus::Failed
        } else if yes >= needed {
            SurrenderStatus::Passed
        } else if no > voters.len() - needed || elapsed >= SURRENDER_VOTE_SECS {
            SurrenderStatus::Failed
        } else {
            SurrenderStatus::Pending
        };
        if status == SurrenderStatus::Pending && !announce {
            return;
        }
        let time_ds = ((SURRENDER_VOTE_SECS - elapsed).max(0.0) * 10.0).ceil() as u16;
        for &p in &voters {
            let info = SurrenderVoteInfo {
                yes: yes as u8,
                no: no as u8,
                needed: needed as u8,
                voters: voters.len() as u8,
                you_voted: vote.votes.iter().any(|(vp, _)| *vp == p),
                time_ds,
                status,
            };
            send_msg_reliable(&mut self.host, p, &ServerMessage::SurrenderVote(info));
        }
        match status {
            SurrenderStatus::Passed => {
                self.log(|| format!("{team:?} surrendered"));
                self.surrender = [None, None];
                self.world.surrender(team);
            }
            SurrenderStatus::Failed => {
                self.surrender[t] = None;
                self.surrender_ready_at[t] = self.match_time_secs + SURRENDER_COOLDOWN_SECS;
            }
            _ => {}
        }
    }

    /// Per-tick: time out votes and re-check them after players leave.
    fn update_surrender(&mut self) {
        for team in [Team::Blue, Team::Red] {
            if self.surrender[team_idx(team)].is_some() {
                self.tally_surrender(team, false);
            }
        }
    }

    // ------------------------------------------------------------------ voice

    /// Relays a voice frame to every other player in the match, both teams.
    fn on_voice(&mut self, peer: PeerHandle, frame: &[u8; VOICE_FRAME_BYTES]) {
        if self.phase != MatchPhase::InGame {
            return;
        }
        let Some(s) = self.sessions.get_mut(&peer) else { return };
        if s.unit_id.is_none() {
            return;
        }
        let now = Instant::now();
        let refill = now.duration_since(s.voice_at).as_secs_f32() * VOICE_PACKETS_PER_SEC;
        s.voice_budget = (s.voice_budget + refill).min(VOICE_BURST_PACKETS);
        s.voice_at = now;
        if s.voice_budget < 1.0 {
            return;
        }
        s.voice_budget -= 1.0;

        let mut packet = [0u8; VOICE_RELAY_BYTES];
        packet[..4].copy_from_slice(&s.net_id.to_le_bytes());
        packet[4..].copy_from_slice(frame);
        for (&other, o) in &self.sessions {
            if other != peer && o.unit_id.is_some() {
                self.host.send_unreliable_sequenced(other, CHANNEL_VOICE, &packet);
            }
        }
    }

    // ------------------------------------------------------------------ lobby

    fn on_message(&mut self, peer: PeerHandle, msg: ClientMessage, encode_buf: &mut Vec<u8>) {
        match msg {
            ClientMessage::Ping { client_time_ms } => {
                let pong = ServerMessage::Pong { client_time_ms, server_tick: self.world.tick };
                if encode_into(&pong, encode_buf).is_ok() {
                    self.host.send_unreliable_sequenced(peer, CHANNEL_UNRELIABLE, encode_buf);
                }
            }
            ClientMessage::Hello { name, token } => self.on_hello(peer, &name, token),
            ClientMessage::LobbySelectChampion(champ) => {
                if self.phase == MatchPhase::Lobby {
                    if let Some(s) = self.sessions.get_mut(&peer) {
                        s.champion = champ;
                        s.ready = false;
                    }
                    self.countdown = None;
                    self.lobby_dirty = true;
                }
            }
            ClientMessage::LobbySwitchTeam => {
                if self.phase == MatchPhase::Lobby {
                    let (blue_n, red_n) = team_counts(&self.sessions);
                    if let Some(s) = self.sessions.get_mut(&peer) {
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
                    self.countdown = None;
                    self.lobby_dirty = true;
                }
            }
            ClientMessage::LobbyToggleReady => {
                if self.phase == MatchPhase::Lobby {
                    if let Some(s) = self.sessions.get_mut(&peer) {
                        s.ready = !s.ready;
                    }
                    self.countdown = if !self.sessions.is_empty() && self.sessions.values().all(|s| s.ready) {
                        Some(2.5)
                    } else {
                        None
                    };
                    self.lobby_dirty = true;
                }
            }
            ClientMessage::LobbySetFillBots(enabled) => {
                if self.phase == MatchPhase::Lobby && self.is_host(peer) {
                    self.fill_bots = enabled;
                    self.lobby_dirty = true;
                }
            }
            ClientMessage::LobbySetServerOptions(options) => {
                if self.phase == MatchPhase::Lobby && self.is_host(peer) {
                    self.options = options;
                    self.lobby_dirty = true;
                }
            }
            ClientMessage::Command { seq, cmd } => {
                if self.phase != MatchPhase::InGame {
                    return;
                }
                let Some(sess) = self.sessions.get_mut(&peer) else { return };
                let Some(uid) = sess.unit_id else { return };
                if seq <= sess.last_cmd_seq {
                    return;
                }
                sess.last_cmd_seq = seq;
                match cmd {
                    PlayerCommand::SelectChampion(champ) => self.swap_champion(peer, champ),
                    PlayerCommand::SwitchTeam => self.swap_team(peer),
                    PlayerCommand::SurrenderVote(yes) => self.surrender_vote(peer, yes),
                    other => apply_player_command(&mut self.world, uid, other),
                }
            }
            ClientMessage::SendPing { kind, pos } => {
                if self.phase != MatchPhase::InGame {
                    return;
                }
                let now_i = Instant::now();
                let relay_info = self.sessions.get_mut(&peer).and_then(|sess| {
                    while sess
                        .ping_timestamps
                        .front()
                        .is_some_and(|&t| now_i.duration_since(t) > Duration::from_secs(6))
                    {
                        sess.ping_timestamps.pop_front();
                    }
                    if sess.ping_timestamps.len() >= 5 || sess.unit_id.is_none() {
                        return None;
                    }
                    sess.ping_timestamps.push_back(now_i);
                    Some((sess.net_id, sess.team))
                });
                if let Some((sender_net_id, team)) = relay_info {
                    let pmsg = ServerMessage::TeamPing { sender_net_id, team, kind, pos };
                    let targets: Vec<PeerHandle> = self
                        .sessions
                        .iter()
                        .filter(|(_, s)| s.team == team && s.unit_id.is_some())
                        .map(|(p, _)| *p)
                        .collect();
                    for p in targets {
                        send_msg_reliable(&mut self.host, p, &pmsg);
                    }
                }
            }
        }
    }

    fn start_match(&mut self) {
        self.world = World::new(GameMap::aram_bridge());
        self.world.spawn_map_objectives();
        self.world.enable_waves = true;
        self.world.sparring_ai = self.fill_bots;
        self.roster.clear();
        self.departed.clear();
        self.match_time_secs = 0.0;
        self.surrender = [None, None];
        self.surrender_ready_at = [0.0; 2];

        // Sort peers deterministically by slot_id
        let mut ordered: Vec<PeerHandle> = self.sessions.keys().copied().collect();
        ordered.sort_by_key(|p| self.sessions[p].slot_id);

        let mut blue_idx = 0usize;
        let mut red_idx = 0usize;
        for peer in &ordered {
            let sess = self.sessions.get_mut(peer).unwrap();
            let idx = match sess.team {
                Team::Blue => {
                    blue_idx += 1;
                    blue_idx - 1
                }
                _ => {
                    red_idx += 1;
                    red_idx - 1
                }
            };
            let spawn = pick_spawn(&self.world.map, sess.team, idx);
            let uid = self.world.spawn_champion(sess.champion, sess.team, spawn);
            self.world.human_units.push(uid);
            let nid = self.world.units[uid].net_id;
            sess.unit_id = Some(uid);
            sess.net_id = nid;
            sess.last_cmd_seq = 0;
            self.roster.push(MatchPlayerInfo {
                net_id: nid,
                name: sess.name.clone(),
                team: sess.team,
                champion: sess.champion,
                is_bot: false,
            });
        }

        // Fill remaining 3v3 slots with full-kit AI bots so matches feel alive immediately!
        if self.fill_bots {
            for (team, idx) in [(Team::Blue, &mut blue_idx), (Team::Red, &mut red_idx)] {
                while *idx < TEAM_SIZE_3V3 {
                    let champ = BOT_POOL[*idx % BOT_POOL.len()];
                    let spawn = pick_spawn(&self.world.map, team, *idx);
                    let uid = self.world.spawn_champion(champ, team, spawn);
                    self.roster.push(MatchPlayerInfo {
                        net_id: self.world.units[uid].net_id,
                        name: format!("{} (Bot)", champ.meta().name),
                        team,
                        champion: champ,
                        is_bot: true,
                    });
                    *idx += 1;
                }
            }
        }

        self.phase = MatchPhase::InGame;
        self.lobby_dirty = false;
        for peer in ordered {
            self.send_match_started(peer);
        }
        self.host.flush();
        self.log(|| format!("Match started! ({} human players, fill_bots={})", self.sessions.len(), self.fill_bots));
    }

    fn build_lobby_state(&self) -> LobbyState {
        let mut slots: Vec<LobbySlotInfo> = self
            .sessions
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

        if self.fill_bots {
            let (mut blue_n, mut red_n) = team_counts(&self.sessions);
            let mut bot_id = 100_000u32;
            for (team, n) in [(Team::Blue, &mut blue_n), (Team::Red, &mut red_n)] {
                while *n < TEAM_SIZE_3V3 {
                    let c = BOT_POOL[*n % BOT_POOL.len()];
                    slots.push(LobbySlotInfo {
                        slot_id: bot_id,
                        name: format!("{} (Bot)", c.meta().name),
                        team,
                        champion: c,
                        ready: true,
                        is_bot: true,
                    });
                    bot_id += 1;
                    *n += 1;
                }
            }
        }

        let host_slot_id = self
            .host_token
            .and_then(|t| self.sessions.values().find(|s| s.token == t))
            .map(|s| s.slot_id);
        LobbyState {
            server_name: self.server_name.clone(),
            slots,
            fill_bots: self.fill_bots,
            countdown_secs: self.countdown,
            options: self.options,
            host_slot_id,
        }
    }
}

fn run_server_with_host(
    host: NetHost,
    port: u16,
    config: ServerConfig,
    stop: Arc<AtomicBool>,
    quiet: bool,
) {
    let mut srv = Server::new(host, config, quiet);
    srv.log(|| format!("\"{}\" listening on UDP :{port} ({TICK_RATE} Hz)", srv.server_name));

    // Optional non-blocking LAN discovery responder on UDP 7778
    let discovery_sock = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT))
        .ok()
        .and_then(|s| s.set_nonblocking(true).ok().map(|_| s));
    let mut disc_buf = [0u8; 256];

    // Pre-allocated zero-clone scratch buffers reused across all 60 Hz ticks!
    enum IncomingNet {
        Connect(PeerHandle),
        Disconnect(PeerHandle),
        Message(PeerHandle, ClientMessage),
        Voice(PeerHandle, [u8; VOICE_FRAME_BYTES]),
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
                            server_name: srv.server_name.clone(),
                            game_port: port,
                            in_game: srv.phase == MatchPhase::InGame,
                            human_players: srv.sessions.len().min(255) as u8,
                            max_players: (TEAM_SIZE_3V3 * 2) as u8,
                            fill_bots: srv.fill_bots,
                            match_time_secs: srv.match_time_secs as u16,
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
        while srv.host.poll_with(0, |event| match event {
            NetEventRef::Connect { peer } => incoming_scratch.push(IncomingNet::Connect(peer)),
            NetEventRef::Disconnect { peer } => {
                incoming_scratch.push(IncomingNet::Disconnect(peer))
            }
            NetEventRef::Receive { peer, channel: CHANNEL_VOICE, data } => {
                if let Ok(frame) = data.try_into() {
                    incoming_scratch.push(IncomingNet::Voice(peer, frame));
                }
            }
            NetEventRef::Receive { peer, data, .. } => {
                if let Ok(msg) = decode::<ClientMessage>(data) {
                    incoming_scratch.push(IncomingNet::Message(peer, msg));
                }
            }
        }) {}

        for event in incoming_scratch.drain(..) {
            match event {
                IncomingNet::Connect(peer) => srv.on_connect(peer),
                IncomingNet::Disconnect(peer) => srv.on_disconnect(peer),
                IncomingNet::Message(peer, msg) => srv.on_message(peer, msg, &mut encode_buf),
                IncomingNet::Voice(peer, frame) => srv.on_voice(peer, &frame),
            }
        }

        // 2. Phase step
        match srv.phase {
            MatchPhase::Lobby => {
                if let Some(rem) = &mut srv.countdown {
                    *rem -= FIXED_DT;
                    // Broadcast lobby countdown roughly every 0.25s
                    if srv.world.tick % 15 == 0 {
                        srv.lobby_dirty = true;
                    }
                    if *rem <= 0.0 {
                        srv.countdown = None;
                        srv.start_match();
                    }
                }

                if srv.lobby_dirty && !srv.sessions.is_empty() {
                    let msg = ServerMessage::LobbyUpdate(srv.build_lobby_state());
                    let peers: Vec<PeerHandle> = srv.sessions.keys().copied().collect();
                    for peer in peers {
                        send_msg_reliable(&mut srv.host, peer, &msg);
                    }
                    srv.host.flush();
                    srv.lobby_dirty = false;
                }
                srv.world.tick += 1;
            }
            MatchPhase::InGame => {
                srv.match_time_secs += FIXED_DT;
                srv.world.step(FIXED_DT);
                srv.expire_departed();
                srv.update_surrender();

                let Server { host, world, sessions, match_time_secs, .. } = &mut srv;
                let match_time_secs = *match_time_secs;
                if !sessions.is_empty() {
                    // 3a. Reliable CombatEvents (zero-clone borrowed encoding!)
                    if !world.events.is_empty() {
                        if encode_combat_events_into(world.tick, &world.events, &mut encode_buf)
                            .is_ok()
                        {
                            for (&peer, sess) in sessions.iter() {
                                if sess.unit_id.is_some() {
                                    host.send_reliable(peer, CHANNEL_RELIABLE, &encode_buf);
                                }
                            }
                        }
                        // Send DeathRecap reliably to any human champion who died on this tick!
                        for ev in &world.events {
                            if let SimEvent::UnitDied { victim_net_id, .. } = *ev {
                                for (&peer, sess) in sessions.iter() {
                                    if sess.net_id == victim_net_id {
                                        if let Some(uid) = sess.unit_id {
                                            if let Some(ref recap) = world.units[uid].last_death_recap {
                                                send_msg_reliable(
                                                    host,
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
                    let (blue_kills, red_kills) = compute_team_kills(world);
                    fill_net_units_for_team(world, Team::Blue, &mut blue_units);
                    fill_net_units_for_team(world, Team::Red, &mut red_units);
                    fill_net_projectiles_for_team(world, Team::Blue, &mut blue_projs);
                    fill_net_projectiles_for_team(world, Team::Red, &mut red_projs);
                    fill_net_zones(world, &mut zones_buf);
                    relics_buf.clear();
                    for r in &world.relics {
                        relics_buf.push(NetRelic {
                            pos_q: quant_vec2_pos(r.pos),
                            available: r.available(),
                            cooldown_ds: quant_u16_ds(r.cooldown),
                        });
                    }

                    for (&peer, sess) in sessions.iter() {
                        // Not placed yet (mid-match joiner waiting for Hello): no team view.
                        let Some(uid) = sess.unit_id else { continue };
                        let my_state = build_my_player_state(world, uid);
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
                }
                host.flush();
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
        // Membership changes are handled by `Server` (host options, roster).
        PlayerCommand::SelectChampion(_) | PlayerCommand::SwitchTeam | PlayerCommand::SurrenderVote(_) => {}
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
            EmbeddedServer::spawn(port, ServerConfig::new("Test Bridge")).expect("spawn embedded server");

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
                        c1.send_reliable(p1, CHANNEL_RELIABLE, &encode(&ClientMessage::Hello { name: "Pujas".into(), token: 1 }).unwrap());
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
                        c2.send_reliable(p2, CHANNEL_RELIABLE, &encode(&ClientMessage::Hello { name: "Amigo".into(), token: 2 }).unwrap());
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

    // ------------------------------------------------------------------
    // Session / bot takeover tests (small blocking test client helper)
    // ------------------------------------------------------------------

    struct TestClient {
        host: NetHost,
        peer: PeerHandle,
        name: &'static str,
        token: u64,
        connected: bool,
        my_net_id: Option<u32>,
        my_team: Option<Team>,
        roster: Vec<MatchPlayerInfo>,
        lobby: Option<LobbyState>,
        match_started_count: u32,
        cmd_seq: u32,
        voice: Vec<Vec<u8>>,
        surrender: Option<SurrenderVoteInfo>,
        winner: Option<Team>,
    }

    impl TestClient {
        fn connect(port: u16, name: &'static str, token: u64) -> Self {
            let mut host = NetHost::new_client(NUM_CHANNELS).unwrap();
            let peer = host.connect("127.0.0.1", port, NUM_CHANNELS).unwrap();
            Self {
                host,
                peer,
                name,
                token,
                connected: false,
                my_net_id: None,
                my_team: None,
                roster: Vec::new(),
                lobby: None,
                match_started_count: 0,
                cmd_seq: 0,
                voice: Vec::new(),
                surrender: None,
                winner: None,
            }
        }

        fn send(&mut self, msg: &ClientMessage) {
            self.host.send_reliable(self.peer, CHANNEL_RELIABLE, &encode(msg).unwrap());
            self.host.flush();
        }

        fn command(&mut self, cmd: PlayerCommand) {
            self.cmd_seq += 1;
            let seq = self.cmd_seq;
            self.send(&ClientMessage::Command { seq, cmd });
        }

        fn poll(&mut self) {
            while let Some(ev) = self.host.poll(0) {
                match ev {
                    NetEvent::Connect { .. } => {
                        self.connected = true;
                        let hello = ClientMessage::Hello { name: self.name.into(), token: self.token };
                        self.send(&hello);
                    }
                    NetEvent::Receive { channel: CHANNEL_VOICE, data, .. } => self.voice.push(data),
                    NetEvent::Receive { data, .. } => match decode::<ServerMessage>(&data) {
                        Ok(ServerMessage::MatchStarted { player_net_id, team, roster, .. }) => {
                            self.my_net_id = Some(player_net_id);
                            self.my_team = Some(team);
                            self.roster = roster;
                            self.match_started_count += 1;
                        }
                        Ok(ServerMessage::RosterUpdate(r)) => self.roster = r,
                        Ok(ServerMessage::LobbyUpdate(l)) => self.lobby = Some(l),
                        Ok(ServerMessage::SurrenderVote(v)) => self.surrender = Some(v),
                        Ok(ServerMessage::Snapshot(s)) => self.winner = self.winner.or(s.winner),
                        _ => {}
                    },
                    _ => {}
                }
            }
        }

        fn me(&self) -> Option<&MatchPlayerInfo> {
            let id = self.my_net_id?;
            self.roster.iter().find(|r| r.net_id == id)
        }

        fn leave(mut self) {
            self.host.disconnect(self.peer);
            self.host.flush();
            for _ in 0..20 {
                self.host.poll(5);
            }
        }
    }

    /// Polls all clients until `done` holds or `secs` elapse.
    fn pump(cs: &mut [&mut TestClient], secs: f32, mut done: impl FnMut(&[&mut TestClient]) -> bool) -> bool {
        let dl = Instant::now() + Duration::from_secs_f32(secs);
        while Instant::now() < dl {
            for c in cs.iter_mut() {
                c.poll();
            }
            if done(cs) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    fn ready_up(c: &mut TestClient, champ: ChampionId) {
        c.send(&ClientMessage::LobbySelectChampion(champ));
        c.send(&ClientMessage::LobbyToggleReady);
    }

    #[test]
    fn disconnect_hands_champion_to_bot_and_reconnect_reclaims_it() {
        let port = 18781;
        let mut server = EmbeddedServer::spawn(port, ServerConfig::new("Takeover")).unwrap();
        let mut a = TestClient::connect(port, "Alice", 11);
        let mut b = TestClient::connect(port, "Bob", 22);
        assert!(pump(&mut [&mut a, &mut b], 3.0, |c| c[0].lobby.is_some() && c[1].lobby.is_some()));
        ready_up(&mut a, ChampionId::Sylva);
        ready_up(&mut b, ChampionId::Valkor);
        assert!(pump(&mut [&mut a, &mut b], 6.0, |c| c[0].my_net_id.is_some() && c[1].my_net_id.is_some()));
        let alice_net_id = a.my_net_id.unwrap();
        assert_eq!(a.me().unwrap().champion, ChampionId::Sylva);

        // Alice leaves: her Sylva stays and becomes a bot, still 6 champions.
        a.leave();
        assert!(pump(&mut [&mut b], 3.0, |c| c[0].roster.iter().any(|r| r.net_id == alice_net_id && r.is_bot)));
        assert_eq!(b.roster.len(), 6);
        let bot = b.roster.iter().find(|r| r.net_id == alice_net_id).unwrap();
        assert_eq!(bot.champion, ChampionId::Sylva);

        // Alice comes back with the same token: same champion, not a random one.
        let mut a2 = TestClient::connect(port, "Alice", 11);
        assert!(pump(&mut [&mut a2, &mut b], 3.0, |c| c[0].my_net_id.is_some()));
        assert_eq!(a2.my_net_id, Some(alice_net_id));
        assert_eq!(a2.me().unwrap().champion, ChampionId::Sylva);
        assert!(!a2.me().unwrap().is_bot);
        assert_eq!(a2.roster.len(), 6);
        assert!(pump(&mut [&mut b], 2.0, |c| c[0].roster.iter().any(|r| r.net_id == alice_net_id && !r.is_bot)));

        a2.leave();
        b.leave();
        server.stop();
    }

    #[test]
    fn mid_match_join_takes_over_a_bot_instead_of_adding_one() {
        let port = 18782;
        let mut server = EmbeddedServer::spawn(port, ServerConfig::new("Join")).unwrap();
        let mut a = TestClient::connect(port, "Alice", 11);
        assert!(pump(&mut [&mut a], 3.0, |c| c[0].lobby.is_some()));
        ready_up(&mut a, ChampionId::Mongo);
        assert!(pump(&mut [&mut a], 6.0, |c| c[0].my_net_id.is_some()));
        assert_eq!(a.roster.len(), 6);
        let bot_ids: Vec<u32> = a.roster.iter().filter(|r| r.is_bot).map(|r| r.net_id).collect();

        let mut b = TestClient::connect(port, "Bob", 22);
        assert!(pump(&mut [&mut a, &mut b], 3.0, |c| c[1].my_net_id.is_some()));
        assert_eq!(b.roster.len(), 6, "joiner must replace a bot, not add a 7th champion");
        assert!(bot_ids.contains(&b.my_net_id.unwrap()), "joiner should control a former bot");
        assert!(pump(&mut [&mut a], 2.0, |c| c[0].roster.iter().filter(|r| !r.is_bot).count() == 2));
        assert_eq!(a.roster.len(), 6);

        a.leave();
        b.leave();
        server.stop();
    }

    #[test]
    fn swaps_are_refused_unless_host_enables_them() {
        // Options off (default): champion and team swaps are ignored.
        let port = 18783;
        let mut server = EmbeddedServer::spawn(port, ServerConfig::new("Strict")).unwrap();
        let mut a = TestClient::connect(port, "Alice", 11);
        assert!(pump(&mut [&mut a], 3.0, |c| c[0].lobby.is_some()));
        ready_up(&mut a, ChampionId::Mongo);
        assert!(pump(&mut [&mut a], 6.0, |c| c[0].my_net_id.is_some()));
        a.command(PlayerCommand::SelectChampion(ChampionId::Valkor));
        a.command(PlayerCommand::SwitchTeam);
        pump(&mut [&mut a], 0.5, |_| false);
        assert_eq!(a.me().unwrap().champion, ChampionId::Mongo);
        assert_eq!(a.my_team, Some(Team::Blue));
        assert_eq!(a.match_started_count, 1);
        a.leave();
        server.stop();

        // Options on: both work, and the roster stays at 6 champions.
        let port = 18784;
        let mut cfg = ServerConfig::new("Relaxed");
        cfg.options = ServerOptions { allow_champion_swap: true, allow_team_swap: true };
        let mut server = EmbeddedServer::spawn(port, cfg).unwrap();
        let mut a = TestClient::connect(port, "Alice", 11);
        assert!(pump(&mut [&mut a], 3.0, |c| c[0].lobby.is_some()));
        ready_up(&mut a, ChampionId::Mongo);
        assert!(pump(&mut [&mut a], 6.0, |c| c[0].my_net_id.is_some()));
        // Swapping works in base (players spawn on their fountain)...
        a.command(PlayerCommand::SelectChampion(ChampionId::Valkor));
        assert!(pump(&mut [&mut a], 2.0, |c| c[0].me().is_some_and(|m| m.champion == ChampionId::Valkor)));
        // ...but not after walking out onto the lane.
        a.command(PlayerCommand::MoveTo(Vec2::ZERO));
        pump(&mut [&mut a], 2.0, |_| false);
        a.command(PlayerCommand::SelectChampion(ChampionId::Krag));
        pump(&mut [&mut a], 0.5, |_| false);
        assert_eq!(a.me().unwrap().champion, ChampionId::Valkor, "no swapping mid lane");
        let blue_net_id = a.my_net_id.unwrap();
        a.command(PlayerCommand::SwitchTeam);
        assert!(pump(&mut [&mut a], 2.0, |c| c[0].my_team == Some(Team::Red)));
        assert_ne!(a.my_net_id, Some(blue_net_id), "team swap takes over a Red bot");
        assert_eq!(a.roster.len(), 6);
        let old = a.roster.iter().find(|r| r.net_id == blue_net_id).unwrap();
        assert!(old.is_bot && old.team == Team::Blue, "old champion is handed to a bot");
        a.leave();
        server.stop();
    }

    #[test]
    fn only_the_host_can_change_server_settings() {
        let port = 18785;
        let mut cfg = ServerConfig::new("Hosted");
        cfg.host_token = Some(77);
        let mut server = EmbeddedServer::spawn(port, cfg).unwrap();
        let mut host_c = TestClient::connect(port, "Host", 77);
        let mut guest = TestClient::connect(port, "Guest", 5);
        assert!(pump(&mut [&mut host_c, &mut guest], 3.0, |c| c[0].lobby.is_some() && c[1].lobby.is_some()));

        guest.send(&ClientMessage::LobbySetFillBots(false));
        guest.send(&ClientMessage::LobbySetServerOptions(ServerOptions { allow_champion_swap: true, allow_team_swap: true }));
        pump(&mut [&mut host_c, &mut guest], 0.4, |_| false);
        let l = guest.lobby.as_ref().unwrap();
        assert!(l.fill_bots, "guest must not change fill bots");
        assert_eq!(l.options, ServerOptions::default(), "guest must not change options");

        host_c.send(&ClientMessage::LobbySetServerOptions(ServerOptions { allow_champion_swap: true, allow_team_swap: false }));
        host_c.send(&ClientMessage::LobbySetFillBots(false));
        assert!(pump(&mut [&mut host_c, &mut guest], 2.0, |c| c[1]
            .lobby
            .as_ref()
            .is_some_and(|l| !l.fill_bots && l.options.allow_champion_swap)));
        let l = guest.lobby.as_ref().unwrap();
        let host_slot = l.slots.iter().find(|s| s.name == "Host").unwrap().slot_id;
        assert_eq!(l.host_slot_id, Some(host_slot));

        host_c.leave();
        guest.leave();
        server.stop();
    }

    #[test]
    fn lobby_shows_all_players_and_their_champion_picks() {
        let port = 18786;
        let mut cfg = ServerConfig::new("Lobby");
        cfg.fill_bots = false;
        let mut server = EmbeddedServer::spawn(port, cfg).unwrap();
        let mut a = TestClient::connect(port, "Alice", 11);
        let mut b = TestClient::connect(port, "Bob", 22);
        assert!(pump(&mut [&mut a, &mut b], 3.0, |c| c
            .iter()
            .all(|x| x.lobby.as_ref().is_some_and(|l| l.slots.len() == 2))));
        b.send(&ClientMessage::LobbySelectChampion(ChampionId::Sylva));
        assert!(pump(&mut [&mut a, &mut b], 2.0, |c| c[0].lobby.as_ref().is_some_and(|l| l
            .slots
            .iter()
            .any(|s| s.name == "Bob" && s.champion == ChampionId::Sylva))));
        a.leave();
        b.leave();
        server.stop();
    }

    #[test]
    fn surrender_needs_two_thirds_of_human_teammates() {
        assert_eq!(surrender_votes_needed(1), 1);
        assert_eq!(surrender_votes_needed(2), 2);
        assert_eq!(surrender_votes_needed(3), 2);
    }

    #[test]
    fn surrender_refused_before_the_minimum_match_time() {
        let port = 18787;
        let mut server = EmbeddedServer::spawn(port, ServerConfig::new("Early")).unwrap();
        let mut a = TestClient::connect(port, "Alice", 11);
        assert!(pump(&mut [&mut a], 3.0, |c| c[0].lobby.is_some()));
        ready_up(&mut a, ChampionId::Mongo);
        assert!(pump(&mut [&mut a], 6.0, |c| c[0].my_net_id.is_some()));
        a.command(PlayerCommand::SurrenderVote(true));
        assert!(pump(&mut [&mut a], 2.0, |c| c[0].surrender.is_some()));
        assert_eq!(a.surrender.unwrap().status, SurrenderStatus::TooEarly);
        pump(&mut [&mut a], 0.5, |_| false);
        assert_eq!(a.winner, None);
        a.leave();
        server.stop();
    }

    #[test]
    fn team_surrender_vote_passes_when_teammates_agree() {
        let port = 18788;
        let mut cfg = ServerConfig::new("Vote");
        cfg.surrender_after_secs = 0.0;
        let mut server = EmbeddedServer::spawn(port, cfg).unwrap();
        let mut a = TestClient::connect(port, "Alice", 11);
        let mut b = TestClient::connect(port, "Bob", 22);
        assert!(pump(&mut [&mut a, &mut b], 3.0, |c| c
            .iter()
            .all(|x| x.lobby.as_ref().is_some_and(|l| l.slots.iter().filter(|s| !s.is_bot).count() == 2))));
        // Put both players on the same team.
        let team_of = |c: &TestClient, name: &str| {
            c.lobby.as_ref().and_then(|l| l.slots.iter().find(|s| s.name == name).map(|s| s.team))
        };
        if team_of(&a, "Alice") != team_of(&a, "Bob") {
            b.send(&ClientMessage::LobbySwitchTeam);
            assert!(pump(&mut [&mut a, &mut b], 2.0, |c| team_of(c[0], "Alice") == team_of(c[0], "Bob")));
        }
        ready_up(&mut a, ChampionId::Mongo);
        ready_up(&mut b, ChampionId::Sylva);
        assert!(pump(&mut [&mut a, &mut b], 6.0, |c| c[0].my_net_id.is_some() && c[1].my_net_id.is_some()));
        let team = a.my_team.unwrap();
        assert_eq!(b.my_team, Some(team));

        // Alice starts: 1/2, Bob sees the pending vote and has not voted yet.
        a.command(PlayerCommand::SurrenderVote(true));
        assert!(pump(&mut [&mut a, &mut b], 2.0, |c| c[1].surrender.is_some()));
        let v = b.surrender.unwrap();
        assert_eq!((v.status, v.yes, v.needed, v.voters, v.you_voted), (SurrenderStatus::Pending, 1, 2, 2, false));
        pump(&mut [&mut a, &mut b], 0.3, |_| false);
        assert_eq!(a.winner, None);

        // Bob agrees: vote passes, the enemy team wins.
        b.command(PlayerCommand::SurrenderVote(true));
        assert!(pump(&mut [&mut a, &mut b], 2.0, |c| c[0].winner.is_some()));
        assert_eq!(a.winner, Some(team.enemy()));
        assert_eq!(b.surrender.unwrap().status, SurrenderStatus::Passed);
        a.leave();
        b.leave();
        server.stop();
    }

    #[test]
    fn surrender_vote_fails_on_a_no_and_starts_a_cooldown() {
        let port = 18789;
        let mut cfg = ServerConfig::new("Veto");
        cfg.surrender_after_secs = 0.0;
        let mut server = EmbeddedServer::spawn(port, cfg).unwrap();
        let mut a = TestClient::connect(port, "Alice", 11);
        let mut b = TestClient::connect(port, "Bob", 22);
        assert!(pump(&mut [&mut a, &mut b], 3.0, |c| c
            .iter()
            .all(|x| x.lobby.as_ref().is_some_and(|l| l.slots.iter().filter(|s| !s.is_bot).count() == 2))));
        let team_of = |c: &TestClient, name: &str| {
            c.lobby.as_ref().and_then(|l| l.slots.iter().find(|s| s.name == name).map(|s| s.team))
        };
        if team_of(&a, "Alice") != team_of(&a, "Bob") {
            b.send(&ClientMessage::LobbySwitchTeam);
            assert!(pump(&mut [&mut a, &mut b], 2.0, |c| team_of(c[0], "Alice") == team_of(c[0], "Bob")));
        }
        ready_up(&mut a, ChampionId::Mongo);
        ready_up(&mut b, ChampionId::Sylva);
        assert!(pump(&mut [&mut a, &mut b], 6.0, |c| c[0].my_net_id.is_some() && c[1].my_net_id.is_some()));

        a.command(PlayerCommand::SurrenderVote(true));
        assert!(pump(&mut [&mut a, &mut b], 2.0, |c| c[1].surrender.is_some()));
        b.command(PlayerCommand::SurrenderVote(false));
        assert!(pump(&mut [&mut a, &mut b], 2.0, |c| c[0]
            .surrender
            .is_some_and(|v| v.status == SurrenderStatus::Failed)));
        // Starting again right away is refused with a cooldown.
        a.command(PlayerCommand::SurrenderVote(true));
        assert!(pump(&mut [&mut a, &mut b], 2.0, |c| c[0]
            .surrender
            .is_some_and(|v| v.status == SurrenderStatus::Cooldown)));
        assert_eq!(a.winner, None);
        a.leave();
        b.leave();
        server.stop();
    }

    #[test]
    fn voice_reaches_both_teams_but_not_the_speaker_and_is_rate_limited() {
        let port = 18911;
        let mut server = EmbeddedServer::spawn(port, ServerConfig::new("Voice")).unwrap();
        let mut a = TestClient::connect(port, "Alice", 11);
        let mut b = TestClient::connect(port, "Bob", 22);
        let mut c = TestClient::connect(port, "Cleo", 33);
        assert!(pump(&mut [&mut a, &mut b, &mut c], 3.0, |c| c.iter().all(|c| c.lobby.is_some())));
        for x in [&mut a, &mut b, &mut c] {
            ready_up(x, ChampionId::Sylva);
        }
        assert!(pump(&mut [&mut a, &mut b, &mut c], 6.0, |c| c.iter().all(|c| c.my_net_id.is_some())));
        let teams = [a.my_team, b.my_team, c.my_team];
        assert!(teams.contains(&Some(Team::Blue)) && teams.contains(&Some(Team::Red)));

        // Wrong-sized packets are dropped, a valid one reaches everyone else.
        a.host.send_unreliable_sequenced(a.peer, CHANNEL_VOICE, &[1, 2, 3]);
        a.host.send_unreliable_sequenced(a.peer, CHANNEL_VOICE, &[7; VOICE_FRAME_BYTES]);
        a.host.flush();
        assert!(pump(&mut [&mut a, &mut b, &mut c], 2.0, |c| !c[1].voice.is_empty() && !c[2].voice.is_empty()));
        let mut expected = a.my_net_id.unwrap().to_le_bytes().to_vec();
        expected.extend([7; VOICE_FRAME_BYTES]);
        assert_eq!(b.voice, [expected.clone()]);
        assert_eq!(c.voice, [expected]);

        // Flooding is cut to the burst allowance plus what refills meanwhile.
        for _ in 0..300 {
            a.host.send_unreliable_sequenced(a.peer, CHANNEL_VOICE, &[7; VOICE_FRAME_BYTES]);
        }
        a.host.flush();
        pump(&mut [&mut a, &mut b, &mut c], 0.5, |_| false);
        assert!(b.voice.len() > 5 && b.voice.len() < 80, "got {} packets", b.voice.len());
        assert!(a.voice.is_empty(), "the speaker must not hear themselves");

        a.leave();
        b.leave();
        c.leave();
        server.stop();
    }
}
