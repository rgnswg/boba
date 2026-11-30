use boba_sim::{
    AnimState, ChampionId, DeathRecapData, ProjectileVisual, SimEvent, StatusFlags, Team, UnitKind,
    ZoneVisual,
};
pub use boba_sim::SpellSlot;
use glam::Vec2;
use serde::{Deserialize, Serialize};

pub const DEFAULT_PORT: u16 = 7777;
pub const DISCOVERY_PORT: u16 = 7778;
pub const LAN_DISCOVERY_MAGIC: [u8; 8] = *b"BOBALAN1";
pub const CHANNEL_RELIABLE: u8 = 0;
pub const CHANNEL_UNRELIABLE: u8 = 1;
pub const NUM_CHANNELS: usize = 2;
pub const TEAM_SIZE_3V3: usize = 3;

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
    },
    LobbySelectChampion(ChampionId),
    LobbySwitchTeam,
    LobbyToggleReady,
    LobbySetFillBots(bool),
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
    SelectChampion(ChampionId),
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
    MatchStarted {
        player_net_id: u32,
        team: Team,
        server_tick: u64,
        roster: Vec<MatchPlayerInfo>,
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
    pub pos: Vec2,
    pub available: bool,
    pub cooldown: f32,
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NetUnit {
    pub net_id: u32,
    pub team: Team,
    pub kind: UnitKind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub height: f32,
    pub facing: f32,
    pub radius: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub shield: f32,
    pub mana: f32,
    pub max_mana: f32,
    pub ad: f32,
    pub ap: f32,
    pub armor: f32,
    pub mr: f32,
    pub move_speed: f32,
    /// Allied champion R cooldown only (always 0.0 for enemies to prevent cooldown leaks!).
    pub ult_cd: f32,
    pub ult_max_cd: f32,
    pub alive: bool,
    pub respawn_timer: f32,
    pub in_bush: u8,
    pub moving: bool,
    pub anim_state: AnimState,
    pub status: StatusFlags,
    pub cc_flag: u16,
    pub cc_rem_ms: u16,
    pub cc_dur_ms: u16,
    pub hit_flash: bool,
    pub marked: bool,
    pub structure_invulnerable: bool,
    pub turret_heat: u8,
    pub turret_reinforced: bool,
    pub laser_target_net_id: Option<u32>,
    pub kills: u16,
    pub deaths: u16,
}

impl NetUnit {
    pub fn primary_cc(&self) -> Option<(u16, f32, f32)> {
        if self.cc_flag != 0 && self.cc_rem_ms > 0 {
            Some((
                self.cc_flag,
                self.cc_rem_ms as f32 * 0.001,
                (self.cc_dur_ms.max(50)) as f32 * 0.001,
            ))
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NetProjectile {
    pub net_id: u32,
    pub team: Team,
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing: f32,
    pub radius: f32,
    pub visual: ProjectileVisual,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NetZone {
    pub net_id: u32,
    pub team: Team,
    pub pos: Vec2,
    pub radius: f32,
    pub progress: f32,
    pub visual: ZoneVisual,
}

pub fn encode<T: Serialize>(msg: &T) -> Result<Vec<u8>, postcard::Error> {
    postcard::to_stdvec(msg)
}

pub fn decode<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, postcard::Error> {
    postcard::from_bytes(bytes)
}
