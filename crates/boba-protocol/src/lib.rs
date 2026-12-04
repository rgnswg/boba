use boba_sim::{
    AnimState, ChampionId, DeathRecapData, ProjectileVisual, SimEvent, StatusFlags, Team, UnitKind,
    ZoneVisual,
};
pub use boba_sim::SpellSlot;
use glam::Vec2;
use serde::{Deserialize, Serialize};

pub const DEFAULT_PORT: u16 = 7777;
pub const DISCOVERY_PORT: u16 = 7778;
/// Fixed UDP port LAN browsers listen on for discovery replies. Replies to a
/// broadcast are not matched by stateful firewalls (e.g. the NixOS default), so
/// a known port lets players open it; clients fall back to an ephemeral port if taken.
pub const DISCOVERY_REPLY_PORT: u16 = 7779;
pub const LAN_DISCOVERY_MAGIC: [u8; 8] = *b"BOBALAN1";
pub const CHANNEL_RELIABLE: u8 = 0;
pub const CHANNEL_UNRELIABLE: u8 = 1;
/// Raw voice packets (not postcard), see `VOICE_FRAME_BYTES`.
pub const CHANNEL_VOICE: u8 = 2;
pub const NUM_CHANNELS: usize = 3;

pub const VOICE_SAMPLE_RATE: u32 = 16_000;
/// Samples per voice packet (20 ms).
pub const VOICE_FRAME_SAMPLES: usize = 320;
/// Client to server voice packet: one IMA ADPCM frame (3-byte state + 4 bits per sample).
pub const VOICE_FRAME_BYTES: usize = 3 + VOICE_FRAME_SAMPLES / 2;
/// Server to client voice packet: speaker net id (u32 LE) followed by the frame.
pub const VOICE_RELAY_BYTES: usize = 4 + VOICE_FRAME_BYTES;
pub const TEAM_SIZE_3V3: usize = 3;

// Packed bitflags for NetUnit::flags (6 booleans in 1 byte!)
pub const NET_FLAG_ALIVE: u8 = 1 << 0;
pub const NET_FLAG_MOVING: u8 = 1 << 1;
pub const NET_FLAG_HIT_FLASH: u8 = 1 << 2;
pub const NET_FLAG_MARKED: u8 = 1 << 3;
pub const NET_FLAG_STRUCT_INVULN: u8 = 1 << 4;
pub const NET_FLAG_TURRET_REINFORCED: u8 = 1 << 5;

/// Quantize world coordinate at 2 cm resolution (50 units/m -> fits in 2-byte varint up to +/-163m!).
#[inline]
pub fn quant_pos(v: f32) -> i16 {
    (v * 50.0).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16
}

#[inline]
pub fn dequant_pos(v: i16) -> f32 {
    v as f32 * 0.02
}

#[inline]
pub fn quant_vec2_pos(v: Vec2) -> [i16; 2] {
    [quant_pos(v.x), quant_pos(v.y)]
}

#[inline]
pub fn dequant_vec2_pos(v: [i16; 2]) -> Vec2 {
    Vec2::new(v[0] as f32 * 0.02, v[1] as f32 * 0.02)
}

/// Quantize height at 5 cm resolution (range +/-6.35m, 1 byte on wire).
#[inline]
pub fn quant_height(v: f32) -> i8 {
    (v * 20.0).round().clamp(i8::MIN as f32, i8::MAX as f32) as i8
}

#[inline]
pub fn dequant_height(v: i8) -> f32 {
    v as f32 * 0.05
}

/// Quantize facing angle into 1 byte (1.4 deg precision, smoothly slerped on client at 60 Hz).
#[inline]
pub fn quant_angle(rad: f32) -> i8 {
    let mut a = rad % std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    } else if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    (a * (127.0 / std::f32::consts::PI))
        .round()
        .clamp(-127.0, 127.0) as i8
}

#[inline]
pub fn dequant_angle(q: i8) -> f32 {
    q as f32 * (std::f32::consts::PI / 127.0)
}

/// Quantize unit/projectile radius in cm (0..=2.55m, 1 byte on wire).
#[inline]
pub fn quant_radius_cm(v: f32) -> u8 {
    (v * 100.0).round().clamp(0.0, 255.0) as u8
}

#[inline]
pub fn dequant_radius_cm(v: u8) -> f32 {
    v as f32 * 0.01
}

#[inline]
pub fn quant_u16_cm(v: f32) -> u16 {
    (v * 100.0).round().clamp(0.0, u16::MAX as f32) as u16
}

#[inline]
pub fn dequant_u16_cm(v: u16) -> f32 {
    v as f32 * 0.01
}

#[inline]
pub fn quant_u16_ds(v: f32) -> u16 {
    (v * 10.0).round().clamp(0.0, u16::MAX as f32) as u16
}

#[inline]
pub fn dequant_u16_ds(v: u16) -> f32 {
    v as f32 * 0.1
}

#[inline]
pub fn quant_u16_int(v: f32) -> u16 {
    v.round().clamp(0.0, u16::MAX as f32) as u16
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum PingKind {
    OnMyWay = 0,
    Danger = 1,
    Assist = 2,
    Missing = 3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanDiscoveryPing {
    pub magic: [u8; 8],
    pub client_time_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanDiscoveryPong {
    pub magic: [u8; 8],
    pub server_name: String,
    pub game_port: u16,
    pub in_game: bool,
    pub human_players: u8,
    pub max_players: u8,
    pub fill_bots: bool,
    pub match_time_secs: u16,
    pub client_time_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientMessage {
    Hello {
        name: String,
        /// Random per-install identity (persisted by the client). Lets the server
        /// recognize reconnecting players and the host. Never 0.
        token: u64,
    },
    LobbySelectChampion(ChampionId),
    LobbySwitchTeam,
    LobbyToggleReady,
    /// Host-only.
    LobbySetFillBots(bool),
    /// Host-only.
    LobbySetServerOptions(ServerOptions),
    Command {
        seq: u32,
        cmd: PlayerCommand,
    },
    SendPing {
        kind: PingKind,
        pos: Vec2,
    },
    Ping {
        client_time_ms: u32,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum PlayerCommand {
    MoveTo(Vec2),
    Stop,
    AttackUnit {
        target_net_id: u32,
    },
    AttackMove {
        dest: Vec2,
        on_cursor: bool,
    },
    CastSpell {
        slot: SpellSlot,
        target_pos: Vec2,
        target_net_id: Option<u32>,
    },
    /// Mid-match champion swap; ignored unless `ServerOptions::allow_champion_swap`.
    SelectChampion(ChampionId),
    /// Mid-match team swap (takes over a bot slot on the other team); ignored
    /// unless `ServerOptions::allow_team_swap`.
    SwitchTeam,
    /// Surrender vote: `true` = yes (starts a team vote if none is running),
    /// `false` = no.
    SurrenderVote(bool),
}

/// Team surrender vote status, sent only to that team's players.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurrenderVoteInfo {
    pub yes: u8,
    pub no: u8,
    /// Yes votes required to pass.
    pub needed: u8,
    /// Human players on the team (bots do not vote).
    pub voters: u8,
    /// Whether the receiving player has already voted.
    pub you_voted: bool,
    /// Vote time left (pending) or seconds until surrender is allowed
    /// (`TooEarly` / `Cooldown`), in deciseconds.
    pub time_ds: u16,
    pub status: SurrenderStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurrenderStatus {
    Pending,
    Passed,
    Failed,
    /// Request refused: match too young (`time_ds` until allowed).
    TooEarly,
    /// Request refused: a vote failed recently (`time_ds` until allowed).
    Cooldown,
}

/// Host-controlled match rules. Everything defaults to off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerOptions {
    pub allow_champion_swap: bool,
    pub allow_team_swap: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LobbySlotInfo {
    pub slot_id: u32,
    pub name: String,
    pub team: Team,
    pub champion: ChampionId,
    pub ready: bool,
    pub is_bot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LobbyState {
    pub server_name: String,
    pub slots: Vec<LobbySlotInfo>,
    pub fill_bots: bool,
    pub countdown_secs: Option<f32>,
    pub options: ServerOptions,
    /// Slot of the player allowed to change server settings (`None` on dedicated servers).
    pub host_slot_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchPlayerInfo {
    pub net_id: u32,
    pub name: String,
    pub team: Team,
    pub champion: ChampionId,
    pub is_bot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome {
        player_slot_id: u32,
        team: Team,
        server_tick: u64,
    },
    LobbyUpdate(LobbyState),
    /// Sent when the player is placed into the match: at match start, on a
    /// mid-match join/reconnect, and after a team swap (new unit and/or team).
    MatchStarted {
        player_net_id: u32,
        team: Team,
        server_tick: u64,
        roster: Vec<MatchPlayerInfo>,
        options: ServerOptions,
    },
    /// Sent over CHANNEL_RELIABLE so combat popups, kills & VFX bursts are never lost.
    CombatEvents {
        tick: u64,
        events: Vec<SimEvent>,
    },
    /// Sent reliably to teammates only when a player uses the 4-way Ping Wheel.
    TeamPing {
        sender_net_id: u32,
        team: Team,
        kind: PingKind,
        pos: Vec2,
    },
    /// Sent reliably to the killed player with their exact 12-second combat breakdown.
    DeathRecap(DeathRecapData),
    /// Sent over CHANNEL_UNRELIABLE (sequenced) at 60 Hz.
    Snapshot(WorldSnapshot),
    Pong {
        client_time_ms: u32,
        server_tick: u64,
    },
    /// Full roster after a player joins, leaves (bot takes over) or swaps.
    /// Appended last: `ServerMessageRef` mirrors the variant order above.
    RosterUpdate(Vec<MatchPlayerInfo>),
    /// Team-only surrender vote update.
    SurrenderVote(SurrenderVoteInfo),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct MyPlayerState {
    pub ad: f32,
    pub ap: f32,
    pub armor: f32,
    pub mr: f32,
    pub attack_speed: f32,
    pub attack_range: f32,
    pub move_speed: f32,
    pub cooldowns: [f32; 4],
    pub max_cooldowns: [f32; 4],
    pub recasts: [f32; 4],
    pub passive_stacks: u8,
    pub passive_cd: f32,
    pub attack_target_net_id: Option<u32>,
    pub buffered_slot: Option<SpellSlot>,
    pub cast_progress: f32,
    pub kills: u16,
    pub deaths: u16,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NetRelic {
    pub pos_q: [i16; 2],
    pub available: bool,
    pub cooldown_ds: u16,
}

impl NetRelic {
    #[inline]
    pub fn pos(&self) -> Vec2 {
        dequant_vec2_pos(self.pos_q)
    }

    #[inline]
    pub fn cooldown(&self) -> f32 {
        dequant_u16_ds(self.cooldown_ds)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub tick: u64,
    pub last_cmd_seq: u32,
    pub match_time_secs: f32,
    pub blue_kills: u16,
    pub red_kills: u16,
    pub winner: Option<Team>,
    pub units: Vec<NetUnit>,
    pub projectiles: Vec<NetProjectile>,
    pub zones: Vec<NetZone>,
    pub relics: Vec<NetRelic>,
    pub my_state: MyPlayerState,
}

/// Zero-copy borrowed mirror of `WorldSnapshot` for zero-clone server broadcast encoding.
#[derive(Serialize)]
pub struct WorldSnapshotRef<'a> {
    pub tick: u64,
    pub last_cmd_seq: u32,
    pub match_time_secs: f32,
    pub blue_kills: u16,
    pub red_kills: u16,
    pub winner: Option<Team>,
    pub units: &'a [NetUnit],
    pub projectiles: &'a [NetProjectile],
    pub zones: &'a [NetZone],
    pub relics: &'a [NetRelic],
    pub my_state: MyPlayerState,
}

/// Champion-only fields (omitted as 1 byte `None` for minions & structures!).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct NetChampExtra {
    pub mana: u16,
    pub max_mana: u16,
    pub ap: u16,
    /// Allied champion R cooldown in deciseconds (always 0 for enemies to prevent cooldown leaks!).
    pub ult_cd_ds: u16,
    pub ult_max_cd_ds: u16,
    pub respawn_ds: u16,
    pub kills: u16,
    pub deaths: u16,
}

/// Active CC indicator (omitted as 1 byte `None` when not CC'd!).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NetCc {
    pub flag: u16,
    pub rem_ms: u16,
    pub dur_ms: u16,
}

/// Turret-only targeting/heat state (omitted as 1 byte `None` for non-turrets!).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NetTurretExtra {
    pub heat: u8,
    pub laser_target_net_id: u32,
}

/// Ultra-compact fixed-point quantized unit state (~22 bytes for minions, ~34 bytes for champions)
/// so full 35-unit ARAM teamfight snapshots stay well inside a single 1,200-byte UDP MTU!
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NetUnit {
    pub net_id: u32,
    pub team: Team,
    pub kind: UnitKind,
    pub pos_q: [i16; 2],
    pub height_q: i8,
    pub facing_q: i8,
    pub radius_cm: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub shield: u16,
    pub ad: u16,
    pub armor: u16,
    pub mr: u16,
    pub move_speed_cm: u16,
    pub in_bush: u8,
    pub flags: u8,
    pub anim_state: AnimState,
    pub status: StatusFlags,
    pub champ: Option<NetChampExtra>,
    pub cc: Option<NetCc>,
    pub turret: Option<NetTurretExtra>,
}

impl NetUnit {
    #[inline]
    pub fn pos(&self) -> Vec2 {
        dequant_vec2_pos(self.pos_q)
    }

    #[inline]
    pub fn height(&self) -> f32 {
        dequant_height(self.height_q)
    }

    #[inline]
    pub fn facing(&self) -> f32 {
        dequant_angle(self.facing_q)
    }

    #[inline]
    pub fn radius(&self) -> f32 {
        dequant_radius_cm(self.radius_cm)
    }

    #[inline]
    pub fn hp(&self) -> f32 {
        self.hp as f32
    }

    #[inline]
    pub fn max_hp(&self) -> f32 {
        self.max_hp as f32
    }

    #[inline]
    pub fn shield(&self) -> f32 {
        self.shield as f32
    }

    #[inline]
    pub fn mana(&self) -> f32 {
        self.champ.map_or(0.0, |c| c.mana as f32)
    }

    #[inline]
    pub fn max_mana(&self) -> f32 {
        self.champ.map_or(0.0, |c| c.max_mana as f32)
    }

    #[inline]
    pub fn ad(&self) -> f32 {
        self.ad as f32
    }

    #[inline]
    pub fn ap(&self) -> f32 {
        self.champ.map_or(0.0, |c| c.ap as f32)
    }

    #[inline]
    pub fn armor(&self) -> f32 {
        self.armor as f32
    }

    #[inline]
    pub fn mr(&self) -> f32 {
        self.mr as f32
    }

    #[inline]
    pub fn move_speed(&self) -> f32 {
        dequant_u16_cm(self.move_speed_cm)
    }

    #[inline]
    pub fn ult_cd(&self) -> f32 {
        self.champ.map_or(0.0, |c| dequant_u16_ds(c.ult_cd_ds))
    }

    #[inline]
    pub fn ult_max_cd(&self) -> f32 {
        self.champ.map_or(0.0, |c| dequant_u16_ds(c.ult_max_cd_ds))
    }

    #[inline]
    pub fn respawn_timer(&self) -> f32 {
        self.champ.map_or(0.0, |c| dequant_u16_ds(c.respawn_ds))
    }

    #[inline]
    pub fn kills(&self) -> u16 {
        self.champ.map_or(0, |c| c.kills)
    }

    #[inline]
    pub fn deaths(&self) -> u16 {
        self.champ.map_or(0, |c| c.deaths)
    }

    #[inline]
    pub fn alive(&self) -> bool {
        (self.flags & NET_FLAG_ALIVE) != 0
    }

    #[inline]
    pub fn moving(&self) -> bool {
        (self.flags & NET_FLAG_MOVING) != 0
    }

    #[inline]
    pub fn hit_flash(&self) -> bool {
        (self.flags & NET_FLAG_HIT_FLASH) != 0
    }

    #[inline]
    pub fn marked(&self) -> bool {
        (self.flags & NET_FLAG_MARKED) != 0
    }

    #[inline]
    pub fn structure_invulnerable(&self) -> bool {
        (self.flags & NET_FLAG_STRUCT_INVULN) != 0
    }

    #[inline]
    pub fn turret_reinforced(&self) -> bool {
        (self.flags & NET_FLAG_TURRET_REINFORCED) != 0
    }

    #[inline]
    pub fn turret_heat(&self) -> u8 {
        self.turret.map_or(0, |t| t.heat)
    }

    #[inline]
    pub fn laser_target(&self) -> Option<u32> {
        self.turret
            .and_then(|t| (t.laser_target_net_id != 0).then_some(t.laser_target_net_id))
    }

    #[inline]
    pub fn primary_cc(&self) -> Option<(u16, f32, f32)> {
        self.cc.and_then(|c| {
            if c.flag != 0 && c.rem_ms > 0 {
                Some((
                    c.flag,
                    c.rem_ms as f32 * 0.001,
                    (c.dur_ms.max(50)) as f32 * 0.001,
                ))
            } else {
                None
            }
        })
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NetProjectile {
    pub net_id: u32,
    pub team: Team,
    pub pos_q: [i16; 2],
    pub vel_q: [i16; 2],
    pub facing_q: i8,
    pub radius_cm: u8,
    pub visual: ProjectileVisual,
}

impl NetProjectile {
    #[inline]
    pub fn pos(&self) -> Vec2 {
        dequant_vec2_pos(self.pos_q)
    }

    #[inline]
    pub fn vel(&self) -> Vec2 {
        dequant_vec2_pos(self.vel_q)
    }

    #[inline]
    pub fn facing(&self) -> f32 {
        dequant_angle(self.facing_q)
    }

    #[inline]
    pub fn radius(&self) -> f32 {
        dequant_radius_cm(self.radius_cm)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NetZone {
    pub net_id: u32,
    pub team: Team,
    pub pos_q: [i16; 2],
    pub radius_cm: u16,
    pub progress_u8: u8,
    pub visual: ZoneVisual,
}

impl NetZone {
    #[inline]
    pub fn pos(&self) -> Vec2 {
        dequant_vec2_pos(self.pos_q)
    }

    #[inline]
    pub fn radius(&self) -> f32 {
        dequant_u16_cm(self.radius_cm)
    }

    #[inline]
    pub fn progress(&self) -> f32 {
        self.progress_u8 as f32 * (1.0 / 255.0)
    }
}

/// Wire-identical borrowed mirror of `ServerMessage` variants used on the hot 60 Hz server loop.
/// Variant order MUST match `ServerMessage` 1-to-1 (verified by unit tests below).
#[derive(Serialize)]
enum ServerMessageRef<'a> {
    #[allow(dead_code)]
    Welcome,
    #[allow(dead_code)]
    LobbyUpdate,
    #[allow(dead_code)]
    MatchStarted,
    CombatEvents {
        tick: u64,
        events: &'a [SimEvent],
    },
    #[allow(dead_code)]
    TeamPing,
    #[allow(dead_code)]
    DeathRecap,
    Snapshot(&'a WorldSnapshotRef<'a>),
}

pub fn encode<T: Serialize>(msg: &T) -> Result<Vec<u8>, postcard::Error> {
    postcard::to_stdvec(msg)
}

/// Zero-allocation serialization into a reusable byte buffer.
pub fn encode_into<T: Serialize>(msg: &T, buf: &mut Vec<u8>) -> Result<(), postcard::Error> {
    let mut v = std::mem::take(buf);
    v.clear();
    let filled = postcard::to_extend(msg, v)?;
    *buf = filled;
    Ok(())
}

/// Zero-clone, zero-allocation encoding of `ServerMessage::Snapshot` directly from borrowed slices.
pub fn encode_snapshot_into(
    snap: &WorldSnapshotRef<'_>,
    buf: &mut Vec<u8>,
) -> Result<(), postcard::Error> {
    encode_into(&ServerMessageRef::Snapshot(snap), buf)
}

/// Zero-clone, zero-allocation encoding of `ServerMessage::CombatEvents` directly from a borrowed slice.
pub fn encode_combat_events_into(
    tick: u64,
    events: &[SimEvent],
    buf: &mut Vec<u8>,
) -> Result<(), postcard::Error> {
    encode_into(&ServerMessageRef::CombatEvents { tick, events }, buf)
}

pub fn decode<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, postcard::Error> {
    postcard::from_bytes(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_minion(net_id: u32, team: Team, pos: Vec2) -> NetUnit {
        NetUnit {
            net_id,
            team,
            kind: UnitKind::MinionMelee,
            pos_q: quant_vec2_pos(pos),
            height_q: 0,
            facing_q: quant_angle(0.785),
            radius_cm: quant_radius_cm(0.45),
            hp: 465,
            max_hp: 465,
            shield: 0,
            ad: 12,
            armor: 0,
            mr: 0,
            move_speed_cm: quant_u16_cm(3.25),
            in_bush: 0,
            flags: NET_FLAG_ALIVE | NET_FLAG_MOVING,
            anim_state: AnimState::Run,
            status: StatusFlags::default(),
            champ: None,
            cc: None,
            turret: None,
        }
    }

    #[test]
    fn borrowed_snapshot_and_events_roundtrip_wire_compatibly() {
        let units = vec![sample_minion(42, Team::Blue, Vec2::new(12.34, -56.78))];
        let snap_ref = WorldSnapshotRef {
            tick: 1234,
            last_cmd_seq: 99,
            match_time_secs: 20.5,
            blue_kills: 3,
            red_kills: 2,
            winner: None,
            units: &units,
            projectiles: &[],
            zones: &[],
            relics: &[],
            my_state: MyPlayerState::default(),
        };
        let mut buf = Vec::with_capacity(2048);
        encode_snapshot_into(&snap_ref, &mut buf).unwrap();
        let decoded: ServerMessage = decode(&buf).unwrap();
        match decoded {
            ServerMessage::Snapshot(ws) => {
                assert_eq!(ws.tick, 1234);
                assert_eq!(ws.last_cmd_seq, 99);
                assert_eq!(ws.units.len(), 1);
                assert_eq!(ws.units[0].net_id, 42);
                assert!((ws.units[0].pos().x - 12.34).abs() < 0.025);
                assert!((ws.units[0].pos().y + 56.78).abs() < 0.025);
                assert!(ws.units[0].alive());
                assert!(ws.units[0].moving());
            }
            _ => panic!("expected Snapshot variant"),
        }

        let events = vec![SimEvent::UnitDied {
            victim_net_id: 42,
            killer_net_id: 7,
            pos: Vec2::new(1.0, 2.0),
        }];
        encode_combat_events_into(1234, &events, &mut buf).unwrap();
        let decoded_ev: ServerMessage = decode(&buf).unwrap();
        match decoded_ev {
            ServerMessage::CombatEvents { tick, events } => {
                assert_eq!(tick, 1234);
                assert_eq!(events.len(), 1);
            }
            _ => panic!("expected CombatEvents variant"),
        }
    }

    #[test]
    fn quantized_30_unit_teamfight_snapshot_fits_single_udp_mtu() {
        let mut units = Vec::with_capacity(30);
        // 6 champions
        for i in 0..6u32 {
            let mut u = sample_minion(
                i + 1,
                if i < 3 { Team::Blue } else { Team::Red },
                Vec2::new(i as f32 * 2.0, -3.0),
            );
            u.kind = UnitKind::Champion(ChampionId::Mongo);
            u.hp = 680;
            u.max_hp = 720;
            u.ad = 74;
            u.armor = 38;
            u.mr = 32;
            u.champ = Some(NetChampExtra {
                mana: 300,
                max_mana: 400,
                ap: 0,
                ult_cd_ds: if i < 3 { 450 } else { 0 },
                ult_max_cd_ds: if i < 3 { 650 } else { 0 },
                respawn_ds: 0,
                kills: 2,
                deaths: 1,
            });
            units.push(u);
        }
        // 20 minions + 4 structures
        for i in 0..24u32 {
            units.push(sample_minion(
                100 + i,
                if i < 12 { Team::Blue } else { Team::Red },
                Vec2::new(i as f32 - 12.0, i as f32 - 12.0),
            ));
        }
        let projs: Vec<NetProjectile> = (0..5u32)
            .map(|i| NetProjectile {
                net_id: 500 + i,
                team: Team::Blue,
                pos_q: quant_vec2_pos(Vec2::new(3.0, 4.0)),
                vel_q: quant_vec2_pos(Vec2::new(18.0, 0.0)),
                facing_q: quant_angle(0.0),
                radius_cm: quant_radius_cm(0.4),
                visual: ProjectileVisual::FrostArrow,
            })
            .collect();
        let relics: Vec<NetRelic> = (0..4)
            .map(|i| NetRelic {
                pos_q: quant_vec2_pos(Vec2::new(i as f32 * 10.0, 0.0)),
                available: true,
                cooldown_ds: 0,
            })
            .collect();

        let snap = WorldSnapshotRef {
            tick: 9999,
            last_cmd_seq: 120,
            match_time_secs: 185.0,
            blue_kills: 8,
            red_kills: 7,
            winner: None,
            units: &units,
            projectiles: &projs,
            zones: &[],
            relics: &relics,
            my_state: MyPlayerState::default(),
        };
        let mut buf = Vec::with_capacity(2048);
        encode_snapshot_into(&snap, &mut buf).unwrap();
        println!("30-unit + 5-projectile + 4-relic snapshot size = {} bytes", buf.len());
        assert!(
            buf.len() < 1200,
            "30-unit + 5-projectile snapshot was {} bytes (exceeded 1,200B single UDP MTU!)",
            buf.len()
        );
    }
}
