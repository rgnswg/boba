use crate::voice::VoiceFrame;
use boba_net::{NetEvent, NetEventRef, NetHost, PeerHandle};
use boba_protocol::{
    CHANNEL_RELIABLE, CHANNEL_UNRELIABLE, CHANNEL_VOICE, ClientMessage, LobbyState, MatchPlayerInfo, NUM_CHANNELS,
    NetProjectile, NetUnit, PingKind, PlayerCommand, ServerMessage, ServerOptions, SurrenderVoteInfo, VOICE_RELAY_BYTES, WorldSnapshot,
    decode,
    encode_into,
};
use boba_sim::{
    AnimState, ChampionId, DeathRecapData, GameMap, Pathfinder, SimEvent, TICK_RATE, Team,
};
use glam::Vec2;
use std::collections::VecDeque;
use std::time::Instant;

#[derive(Debug, Clone, Copy)]
pub struct IncomingPing {
    pub sender_net_id: u32,
    pub kind: PingKind,
    pub pos: Vec2,
}

const SNAPSHOT_BUFFER_CAP: usize = 16;
const BASE_INTERP_DELAY_TICKS: f64 = 2.4;

/// Authoritative multiplayer client with:
/// - Ring-buffered server-tick interpolation (units, heights, shortest-angle facing & projectiles)
/// - Adaptive render clock that absorbs network jitter smoothly without stalling
/// - Local movement prediction + exponential visual error smoothing (zero rubberband snaps)
/// - Reliable CombatEvents & Lobby state machine + live RTT ping measurement
pub struct NetClient {
    host: NetHost,
    server: PeerHandle,
    pub player_slot_id: Option<u32>,
    pub player_net_id: Option<u32>,
    pub player_team: Team,
    pub lobby: Option<LobbyState>,
    pub in_match: bool,
    pub roster: Vec<MatchPlayerInfo>,
    /// Host-chosen match rules (mid-match champion / team swaps).
    pub options: ServerOptions,
    /// Latest team surrender vote update and when it arrived.
    pub surrender: Option<(SurrenderVoteInfo, Instant)>,
    pub disconnected: bool,

    // Reliable combat events, team pings & death recap
    pub pending_events: Vec<SimEvent>,
    pub pending_pings: Vec<IncomingPing>,
    /// Received voice frames and the net id of who is speaking.
    pub pending_voice: Vec<(u32, VoiceFrame)>,
    pub last_death_recap: Option<DeathRecapData>,

    // Snapshot ring buffer & adaptive render clock
    snapshots: VecDeque<WorldSnapshot>,
    render_tick: f64,
    clock_initialized: bool,
    pub next_seq: u32,

    // Ping / RTT measurement
    start_instant: Instant,
    ping_timer: f32,
    pub ping_ms: u32,

    // Local movement prediction & smooth reconciliation for our own champion
    pathfinder: Pathfinder,
    pred_pos: Vec2,
    pred_facing: f32,
    pred_path: Vec<Vec2>,
    pred_path_idx: usize,
    pred_ready: bool,
    visual_error: Vec2,
    encode_buf: Vec<u8>,
}

impl NetClient {
    pub fn connect(
        addr: &str,
        port: u16,
        player_name: &str,
        token: u64,
        map: &GameMap,
    ) -> Result<Self, String> {
        let mut host = NetHost::new_client(NUM_CHANNELS)?;
        let server = host.connect(addr, port, NUM_CHANNELS)?;

        let mut connected = false;
        for _ in 0..30 {
            if let Some(NetEvent::Connect { .. }) = host.poll(100) {
                connected = true;
                break;
            }
        }
        if !connected {
            return Err(format!("Timed out connecting to {addr}:{port}"));
        }

        let mut client = Self {
            host,
            server,
            player_slot_id: None,
            player_net_id: None,
            player_team: Team::Blue,
            lobby: None,
            in_match: false,
            roster: Vec::new(),
            options: ServerOptions::default(),
            surrender: None,
            disconnected: false,
            pending_events: Vec::with_capacity(32),
            pending_pings: Vec::with_capacity(8),
            pending_voice: Vec::with_capacity(32),
            last_death_recap: None,
            snapshots: VecDeque::with_capacity(SNAPSHOT_BUFFER_CAP),
            render_tick: 0.0,
            clock_initialized: false,
            next_seq: 1,
            start_instant: Instant::now(),
            ping_timer: 0.0,
            ping_ms: 0,
            pathfinder: Pathfinder::new(map.width, map.height),
            pred_pos: Vec2::ZERO,
            pred_facing: std::f32::consts::FRAC_PI_4,
            pred_path: Vec::with_capacity(32),
            pred_path_idx: 0,
            pred_ready: false,
            visual_error: Vec2::ZERO,
            encode_buf: Vec::with_capacity(256),
        };

        client.send_reliable(&ClientMessage::Hello {
            name: player_name.to_string(),
            token,
        });
        Ok(client)
    }

    fn send_reliable(&mut self, msg: &ClientMessage) {
        if encode_into(msg, &mut self.encode_buf).is_ok() {
            self.host
                .send_reliable(self.server, CHANNEL_RELIABLE, &self.encode_buf);
            self.host.flush();
        }
    }

    // ---- Lobby Actions ----

    pub fn lobby_select_champion(&mut self, champ: ChampionId) {
        self.send_reliable(&ClientMessage::LobbySelectChampion(champ));
    }

    pub fn lobby_switch_team(&mut self) {
        self.send_reliable(&ClientMessage::LobbySwitchTeam);
    }

    pub fn lobby_toggle_ready(&mut self) {
        self.send_reliable(&ClientMessage::LobbyToggleReady);
    }

    pub fn lobby_set_fill_bots(&mut self, enabled: bool) {
        self.send_reliable(&ClientMessage::LobbySetFillBots(enabled));
    }

    /// Host-only (the server ignores it from anyone else).
    pub fn lobby_set_options(&mut self, options: ServerOptions) {
        self.send_reliable(&ClientMessage::LobbySetServerOptions(options));
    }

    pub fn send_ping(&mut self, kind: PingKind, pos: Vec2) {
        self.send_reliable(&ClientMessage::SendPing { kind, pos });
    }

    pub fn send_voice(&mut self, frame: &VoiceFrame) {
        self.host.send_unreliable_sequenced(self.server, CHANNEL_VOICE, frame);
    }

    // ---- In-Game Commands + Instant Local Movement Prediction ----

    pub fn send_command(&mut self, cmd: PlayerCommand, map: &GameMap) {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.send_reliable(&ClientMessage::Command { seq, cmd });

        // Kick off instant local movement + facing prediction on ground clicks (0ms latency feel!)
        if self.pred_ready {
            match cmd {
                PlayerCommand::MoveTo(dest) => {
                    self.pathfinder
                        .find_path(map, self.pred_pos, dest, &mut self.pred_path);
                    self.pred_path_idx = 0;
                    if let Some(&first) = self.pred_path.first() {
                        let d = first - self.pred_pos;
                        if d.length_squared() > 1e-5 {
                            self.pred_facing = d.y.atan2(d.x);
                        }
                    }
                }
                PlayerCommand::CastSpell { target_pos, .. } => {
                    self.pred_path.clear();
                    self.pred_path_idx = 0;
                    let d = target_pos - self.pred_pos;
                    if d.length_squared() > 1e-5 {
                        self.pred_facing = d.y.atan2(d.x);
                    }
                }
                PlayerCommand::Stop => {
                    self.pred_path.clear();
                    self.pred_path_idx = 0;
                }
                _ => {}
            }
        }
    }

    pub fn poll(&mut self, dt: f32, map: &GameMap) {
        // Periodic RTT ping every 0.5s
        self.ping_timer += dt;
        if self.ping_timer >= 0.5 {
            self.ping_timer = 0.0;
            let now_ms = self.start_instant.elapsed().as_millis() as u32;
            if encode_into(
                &ClientMessage::Ping {
                    client_time_ms: now_ms,
                },
                &mut self.encode_buf,
            )
            .is_ok()
            {
                self.host.send_unreliable_sequenced(
                    self.server,
                    CHANNEL_UNRELIABLE,
                    &self.encode_buf,
                );
                self.host.flush();
            }
        }

        // Drain ENet packets with zero per-packet Vec<u8> heap allocation
        loop {
            let mut decoded_msg: Option<ServerMessage> = None;
            let mut got_disconnect = false;
            let pending_voice = &mut self.pending_voice;
            let had_event = self.host.poll_with(0, |ev| match ev {
                NetEventRef::Receive { channel: CHANNEL_VOICE, data, .. } => {
                    if data.len() == VOICE_RELAY_BYTES
                        && let Some((id, frame)) = data.split_first_chunk::<4>()
                        && let Ok(frame) = frame.try_into()
                    {
                        pending_voice.push((u32::from_le_bytes(*id), frame));
                    }
                }
                NetEventRef::Receive { data, .. } => {
                    decoded_msg = decode::<ServerMessage>(data).ok();
                }
                NetEventRef::Disconnect { .. } => {
                    got_disconnect = true;
                }
                NetEventRef::Connect { .. } => {}
            });
            if !had_event {
                break;
            }
            if got_disconnect {
                self.disconnected = true;
            }
            if let Some(msg) = decoded_msg {
                match msg {
                    ServerMessage::Welcome {
                        player_slot_id,
                        team,
                        ..
                    } => {
                        self.player_slot_id = Some(player_slot_id);
                        self.player_team = team;
                    }
                    ServerMessage::LobbyUpdate(state) => {
                        self.lobby = Some(state);
                    }
                    ServerMessage::MatchStarted {
                        player_net_id,
                        team,
                        server_tick,
                        roster,
                        options,
                    } => {
                        self.player_net_id = Some(player_net_id);
                        self.player_team = team;
                        self.roster = roster;
                        self.options = options;
                        self.surrender = None;
                        self.in_match = true;
                        self.snapshots.clear();
                        self.render_tick = server_tick as f64;
                        self.clock_initialized = false;
                        self.pred_ready = false;
                        self.visual_error = Vec2::ZERO;
                    }
                    ServerMessage::CombatEvents { events, .. } => {
                        self.pending_events.extend_from_slice(&events);
                    }
                    ServerMessage::TeamPing {
                        sender_net_id,
                        kind,
                        pos,
                        ..
                    } => {
                        self.pending_pings.push(IncomingPing {
                            sender_net_id,
                            kind,
                            pos,
                        });
                    }
                    ServerMessage::DeathRecap(recap) => {
                        self.last_death_recap = Some(recap);
                    }
                    ServerMessage::SurrenderVote(info) => {
                        self.surrender = Some((info, Instant::now()));
                    }
                    ServerMessage::RosterUpdate(roster) => {
                        self.roster = roster;
                    }
                    ServerMessage::Pong { client_time_ms, .. } => {
                        let now_ms = self.start_instant.elapsed().as_millis() as u32;
                        let sample = now_ms.saturating_sub(client_time_ms);
                        self.ping_ms = if self.ping_ms == 0 {
                            sample
                        } else {
                            (self.ping_ms * 3 + sample) / 4
                        };
                    }
                    ServerMessage::Snapshot(snap) => {
                        let is_newer = self
                            .snapshots
                            .back()
                            .map_or(true, |last| snap.tick > last.tick);
                        if is_newer {
                            self.reconcile_local_player(&snap);
                            if self.snapshots.len() >= SNAPSHOT_BUFFER_CAP {
                                self.snapshots.pop_front();
                            }
                            self.snapshots.push_back(snap);
                        }
                    }
                }
            }
        }

        // Advance adaptive render clock smoothly behind latest received server tick
        if let Some(latest) = self.snapshots.back() {
            let target_tick = (latest.tick as f64) - BASE_INTERP_DELAY_TICKS;
            if !self.clock_initialized {
                self.render_tick = target_tick.max(0.0);
                self.clock_initialized = true;
            } else {
                let drift = target_tick - self.render_tick;
                if drift.abs() > 12.0 {
                    // Major stall / tab-switch recovery: resnap cleanly
                    self.render_tick = target_tick;
                } else {
                    // Gently nudge clock rate (+/- 4%) to stay locked in the sweet spot
                    let rate_scale = (1.0 + drift * 0.04).clamp(0.94, 1.06);
                    self.render_tick += (dt as f64) * (TICK_RATE as f64) * rate_scale;
                }
            }
        }

        // Advance local predicted movement & decay visual error smoothly
        self.step_local_prediction(dt, map);
    }

    fn reconcile_local_player(&mut self, snap: &WorldSnapshot) {
        let Some(pid) = self.player_net_id else { return };
        let Some(me) = snap.units.iter().find(|u| u.net_id == pid) else {
            return;
        };
        let me_pos = me.pos();

        if !self.pred_ready || !me.alive() {
            self.pred_pos = me_pos;
            self.pred_path.clear();
            self.pred_path_idx = 0;
            self.visual_error = Vec2::ZERO;
            self.pred_ready = true;
            return;
        }

        let current_visual = self.pred_pos + self.visual_error;
        let err = me_pos - self.pred_pos;
        let err_len = err.length();

        // Forced movement (Dash/Knockback/CC) or respawn teleport: yield immediately to server
        let authoritative_override = matches!(
            me.anim_state,
            AnimState::Dash | AnimState::Stunned | AnimState::SpellCast | AnimState::Dead
        ) || !me.status.can_move()
            || err_len > 6.0;

        if authoritative_override {
            self.pred_pos = me_pos;
            self.pred_path.clear();
            self.pred_path_idx = 0;
            self.visual_error = if err_len > 6.0 {
                Vec2::ZERO
            } else {
                current_visual - me_pos
            };
        } else if err_len > 0.15 {
            // Smoothly pull predicted position toward authoritative server without snapping visuals
            let pull = if me.moving() { 0.35 } else { 0.55 };
            self.pred_pos = self.pred_pos.lerp(me_pos, pull);
            self.visual_error = current_visual - self.pred_pos;
            if !me.moving() && err_len < 0.8 {
                self.pred_path.clear();
                self.pred_path_idx = 0;
            }
        }
    }

    fn step_local_prediction(&mut self, dt: f32, map: &GameMap) {
        if !self.pred_ready {
            return;
        }
        let move_speed = self
            .latest_snapshot()
            .map(|s| s.my_state.move_speed)
            .filter(|&ms| ms > 0.5)
            .unwrap_or(6.2);

        let mut remaining = move_speed * dt;
        while remaining > 1e-5 && self.pred_path_idx < self.pred_path.len() {
            let wp = self.pred_path[self.pred_path_idx];
            let diff = wp - self.pred_pos;
            let dist = diff.length();
            if dist > 1e-5 {
                self.pred_facing = diff.y.atan2(diff.x);
            }
            if dist <= remaining {
                self.pred_pos = wp;
                remaining -= dist;
                self.pred_path_idx += 1;
            } else {
                self.pred_pos += (diff / dist) * remaining;
                remaining = 0.0;
            }
        }
        if self.pred_path_idx >= self.pred_path.len() {
            self.pred_path.clear();
            self.pred_path_idx = 0;
        }
        self.pred_pos = map.resolve_wall_collision(self.pred_pos, 0.62);

        // Exponentially smooth out any reconciliation offset (~80ms half-life)
        let decay = (-18.0 * dt).exp();
        self.visual_error *= decay;
        if self.visual_error.length_squared() < 1e-5 {
            self.visual_error = Vec2::ZERO;
        }
    }

    pub fn latest_snapshot(&self) -> Option<&WorldSnapshot> {
        self.snapshots.back()
    }

    /// Returns the snapshot aligned with `self.render_tick` so `alive`, `anim_state`,
    /// projectiles and interpolated positions are always 100% consistent in time
    /// (prevents ghost shadows at death coordinates when a unit respawns!).
    pub fn render_snapshot(&self) -> Option<&WorldSnapshot> {
        self.interp_pair().map(|(_, b, _)| b)
    }

    /// Finds the two bracketing snapshots `(snap_a, snap_b, alpha)` for `self.render_tick`.
    fn interp_pair(&self) -> Option<(&WorldSnapshot, &WorldSnapshot, f32)> {
        let n = self.snapshots.len();
        if n == 0 {
            return None;
        }
        if n == 1 {
            let s = &self.snapshots[0];
            return Some((s, s, 1.0));
        }

        for i in 0..(n - 1) {
            let a = &self.snapshots[i];
            let b = &self.snapshots[i + 1];
            if self.render_tick <= b.tick as f64 {
                let span = (b.tick.saturating_sub(a.tick)).max(1) as f64;
                let t = ((self.render_tick - a.tick as f64) / span).clamp(0.0, 1.0) as f32;
                return Some((a, b, t));
            }
        }

        let a = &self.snapshots[n - 2];
        let b = &self.snapshots[n - 1];
        Some((a, b, 1.0))
    }

    /// Returns smoothly interpolated `(pos, height, facing)` for any unit in the snapshot.
    pub fn sample_unit(&self, unit: &NetUnit) -> (Vec2, f32, f32) {
        let is_local = self.player_net_id == Some(unit.net_id);
        let Some((a, b, t)) = self.interp_pair() else {
            return (unit.pos(), unit.height(), unit.facing());
        };

        let ua = a.units.iter().find(|u| u.net_id == unit.net_id);
        let ub = b.units.iter().find(|u| u.net_id == unit.net_id).unwrap_or(unit);
        let ub_pos = ub.pos();
        let ub_h = ub.height();
        let ub_f = ub.facing();

        let (interp_pos, interp_h, interp_facing) = if let Some(pa) = ua {
            let pa_pos = pa.pos();
            // Never interpolate across death/respawn transitions or long teleports!
            if !pa.alive() || !ub.alive() || pa_pos.distance_squared(ub_pos) > 25.0 {
                (ub_pos, ub_h, ub_f)
            } else {
                (
                    pa_pos.lerp(ub_pos, t),
                    pa.height() + (ub_h - pa.height()) * t,
                    shortest_angle_lerp(pa.facing(), ub_f, t),
                )
            }
        } else {
            (ub_pos, ub_h, ub_f)
        };

        if is_local
            && self.pred_ready
            && unit.alive()
            && self.pred_pos.distance_squared(ub_pos) <= 36.0
        {
            let use_pred_facing = self.pred_path_idx < self.pred_path.len()
                && matches!(unit.anim_state, AnimState::Idle | AnimState::Run);
            let f = if use_pred_facing {
                self.pred_facing
            } else {
                interp_facing
            };
            (self.pred_pos + self.visual_error, interp_h, f)
        } else {
            (interp_pos, interp_h, interp_facing)
        }
    }

    /// Returns instantaneous predicted `Run` animation for the local player when moving locally.
    pub fn sample_unit_anim(&self, unit: &NetUnit) -> AnimState {
        if self.player_net_id == Some(unit.net_id)
            && self.pred_ready
            && unit.alive()
            && self.pred_path_idx < self.pred_path.len()
            && unit.anim_state == AnimState::Idle
        {
            AnimState::Run
        } else {
            unit.anim_state
        }
    }

    /// Smoothly interpolates projectile positions across server ticks.
    pub fn sample_projectile(&self, proj: &NetProjectile) -> Vec2 {
        let Some((a, b, t)) = self.interp_pair() else {
            return proj.pos();
        };
        if let Some(pa) = a.projectiles.iter().find(|p| p.net_id == proj.net_id) {
            if let Some(pb) = b.projectiles.iter().find(|p| p.net_id == proj.net_id) {
                return pa.pos().lerp(pb.pos(), t);
            }
        }
        // Newly spawned projectile: gentle back-extrapolation along velocity so it doesn't stutter
        let dt_tick = (1.0 - t) / (TICK_RATE as f32);
        proj.pos() - proj.vel() * dt_tick
    }

    pub fn display_name_for(&self, net_id: u32, fallback: &'static str) -> String {
        self.roster
            .iter()
            .find(|r| r.net_id == net_id)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| fallback.to_string())
    }
}

impl Drop for NetClient {
    fn drop(&mut self) {
        self.host.disconnect(self.server);
        self.host.flush();
    }
}

#[inline]
fn shortest_angle_lerp(a: f32, b: f32, t: f32) -> f32 {
    let mut diff = (b - a) % std::f32::consts::TAU;
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    } else if diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    a + diff * t
}
