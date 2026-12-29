#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod audio;
mod camera;
mod ffi;
mod fog;
mod i18n;
mod lan_browser;
mod map_render;
mod mesh_builder;
mod minimap;
mod net_client;
mod portraits;
mod rig;
mod screens;
mod settings;
mod shader;
mod text_edit;
mod ui;
mod vfx;

use audio::{AudioEngine, MumbleIntent, SfxId};
use boba_protocol::{DEFAULT_PORT, PlayerCommand};
use boba_server::{EmbeddedServer, ServerConfig};
use boba_sim::{
    AnimState, BuffKind, ChampionId, FIXED_DT, GameMap, ProjectileKind, SpellSlot, StatusFlags,
    StructureType, Team, UnitId, UnitKind, World,
};
use camera::MobaCamera;
use ffi::{
    BeginDrawing, BeginMode3D, CAMERA_PERSPECTIVE, Camera3D, ClearBackground, ClearWindowState,
    CloseWindow, Color, DisableCursor, DrawLine3D, EnableCursor, EndDrawing, EndMode3D, FLAG_MSAA_4X_HINT, FLAG_VSYNC_HINT,
    FLAG_WINDOW_RESIZABLE, GetFrameTime, GetMousePosition, GetScreenHeight, GetScreenToWorldRay,
    GetScreenWidth, GetTime, HideCursor, InitWindow, IsCursorOnScreen, IsKeyDown, IsKeyPressed,
    IsKeyReleased, IsMouseButtonDown, IsMouseButtonPressed, IsWindowFocused, IsWindowState,
    KEY_EIGHT, KEY_ESCAPE, KEY_F2, KEY_F3, KEY_F4, KEY_F11, KEY_FIVE, KEY_FOUR, KEY_LEFT_ALT,
    KEY_LEFT_CONTROL, KEY_LEFT_SHIFT, KEY_NINE, KEY_NULL, KEY_ONE, KEY_RIGHT_ALT, KEY_RIGHT_SHIFT,
    KEY_SEVEN, KEY_SIX, KEY_TAB, KEY_THREE, KEY_TWO, KEY_ZERO, LOG_WARNING, LoadMaterialDefault,
    MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT, SetConfigFlags, SetExitKey, SetTargetFPS,
    SetMousePosition, SetTraceLogLevel, SetWindowState, ShowCursor, TakeScreenshot, ToggleBorderlessWindowed,
    UiFonts, UnloadMaterial, Vector2, Vector3, WindowShouldClose, begin_flat_shadow_pass,
    end_flat_shadow_pass, reset_frame_stencil_ids,
};
use fog::FogOfWarRenderer;
use glam::{Vec2, Vec3};
use i18n::Locale;
use lan_browser::LanBrowser;
use map_render::MapRenderData;
use minimap::{MinimapRenderer, MinimapUnit};
use net_client::NetClient;
use portraits::PortraitLibrary;
use rig::{
    ChampionMeshLibrary, draw_move_click_indicator, draw_simple_disc_shadow, draw_unit_ground_ring,
};
use screens::{
    ConfirmAction, LobbyAction, MainMenuAction, MainMenuState, MenuSubView, PauseAction, PickerAction, ScoreboardRow,
    SettingsAction, SettingsTab, SettingsUiState, build_online_scoreboard, draw_lobby_screen,
    draw_champion_picker, draw_leave_confirm, draw_main_menu, draw_surrender_panel, draw_match_outcome, draw_pause_menu, draw_scoreboard, draw_settings_modal,
    draw_top_match_banner,
};
use settings::{CastMode, GameSettings, NameDisplayMode, ShadowQuality};
use shader::WorldShader;
use std::collections::HashMap;
use std::ffi::CString;
use ui::{
    CursorKind, HealthBarStyle, HudState, PlayerHudSnapshot, TargetFrameData, TeamPortraitData,
    UnitHudData, draw_combat_hud, draw_custom_cursor, draw_ping_wheel, draw_target_frame,
    draw_team_portraits, pick_ping_wheel_selection,
};
use vfx::{
    CombatVfx, ProjectileMeshes, begin_ground_overlay_batch, draw_ground_disc, draw_ground_ring,
    draw_ground_zone, draw_mark_indicator, draw_spell_indicator, draw_turret_laser,
    end_ground_overlay_batch,
};

/// Unified per-frame render view populated from either Local Sandbox or Online snapshots
/// so both modes share ONE 3D shadow/body/outline/projectile/HUD pipeline with zero allocs!
struct SceneUnit {
    net_id: u32,
    team: Team,
    kind: UnitKind,
    pos: Vec2,
    height: f32,
    raw_facing: f32,
    radius: f32,
    anim_time: f32,
    anim_state: AnimState,
    alive: bool,
    in_bush: bool,
    hit_flash: bool,
    marked: bool,
    status: StatusFlags,
    shield: f32,
    hp: f32,
    max_hp: f32,
    mana: f32,
    max_mana: f32,
    rick_r_executes: u8,
    primary_cc: Option<(u16, f32, f32)>,
    structure_invulnerable: bool,
    turret_heat: u8,
    turret_reinforced: bool,
    is_player: bool,
    is_attack_target: bool,
    label_name: String,
}

struct SceneProj {
    net_id: u32,
    pos: Vec2,
    facing: f32,
    visual: boba_sim::ProjectileVisual,
}

struct SceneZone {
    pos: Vec2,
    radius: f32,
    progress: f32,
    visual: boba_sim::ZoneVisual,
}

struct SceneLaser {
    turret_pos: Vec2,
    target_pos: Vec2,
    targeting_me: bool,
    heat: u8,
}

struct SceneBuffers {
    units: Vec<SceneUnit>,
    projs: Vec<SceneProj>,
    zones: Vec<SceneZone>,
    relics: Vec<Vec2>,
    relic_states: Vec<(Vec2, bool)>,
    lasers: Vec<SceneLaser>,
    labels: Vec<UnitHudData>,
    audio_projs: Vec<(u32, Vec2, boba_sim::ProjectileVisual)>,
    audio_turrets: Vec<(Vec2, u8)>,
}

impl SceneBuffers {
    fn new() -> Self {
        Self {
            units: Vec::with_capacity(64),
            projs: Vec::with_capacity(32),
            zones: Vec::with_capacity(16),
            relics: Vec::with_capacity(4),
            relic_states: Vec::with_capacity(4),
            lasers: Vec::with_capacity(8),
            labels: Vec::with_capacity(48),
            audio_projs: Vec::with_capacity(32),
            audio_turrets: Vec::with_capacity(8),
        }
    }

    fn clear(&mut self) {
        self.units.clear();
        self.projs.clear();
        self.zones.clear();
        self.relics.clear();
        self.relic_states.clear();
        self.lasers.clear();
        self.labels.clear();
        self.audio_projs.clear();
        self.audio_turrets.clear();
    }
}

/// Snaps frame `dt` within +/-0.25 ms of common display refresh intervals (60/120/144/240 Hz)
/// so fixed-timestep 60 Hz accumulation stays locked without 0/2-tick micro-stutter.
#[inline]
fn snap_frame_dt(dt: f32) -> f32 {
    const TARGETS: [f32; 4] = [1.0 / 60.0, 1.0 / 120.0, 1.0 / 144.0, 1.0 / 240.0];
    for &t in &TARGETS {
        if (dt - t).abs() <= 0.00025 {
            return t;
        }
    }
    dt
}

enum AppScreen {
    MainMenu,
    Lobby {
        net: NetClient,
        hosted_server: Option<EmbeddedServer>,
    },
    InGame {
        mode: GameMode,
        _hosted_server: Option<EmbeddedServer>,
        paused: bool,
    },
}

enum GameMode {
    Local {
        world: World,
        player_id: UnitId,
        prev_pos: HashMap<UnitId, Vec2>,
        accumulator: f32,
        match_time: f32,
    },
    Online {
        net: NetClient,
        anim_time: f32,
    },
}

struct ClickIndicator {
    pos: Vec2,
    timer: f32,
    duration: f32,
    is_attack: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RmbDragMode {
    None,
    Moving,
    Attacking,
}

struct CliArgs {
    connect: Option<(String, u16)>,
    screenshot: Option<String>,
    showcase: bool,
    no_hud: bool,
    sandbox: bool,
    open_settings: bool,
    open_controls: bool,
    open_audio: bool,
    open_browser: bool,
    show_range: bool,
    mute: bool,
    name: Option<String>,
}

fn parse_cli_args() -> CliArgs {
    let mut out = CliArgs {
        connect: None,
        screenshot: None,
        showcase: false,
        no_hud: false,
        sandbox: false,
        open_settings: false,
        open_controls: false,
        open_audio: false,
        open_browser: false,
        show_range: false,
        mute: false,
        name: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--connect" => {
                let target = args
                    .next()
                    .unwrap_or_else(|| format!("127.0.0.1:{DEFAULT_PORT}"));
                out.connect = Some(parse_host_port(&target));
            }
            "--screenshot" => {
                out.screenshot = args.next();
            }
            "--showcase" => {
                out.showcase = true;
            }
            "--no-hud" => {
                out.no_hud = true;
            }
            "--sandbox" | "--offline" => {
                out.sandbox = true;
            }
            "--settings" => {
                out.open_settings = true;
            }
            "--controls" => {
                out.open_settings = true;
                out.open_controls = true;
            }
            "--audio" => {
                out.open_settings = true;
                out.open_audio = true;
            }
            "--browser" => {
                out.open_browser = true;
            }
            "--show-range" => {
                out.show_range = true;
            }
            "--mute" => {
                out.mute = true;
            }
            "--name" => {
                out.name = args.next();
            }
            _ => {}
        }
    }
    out
}

fn parse_host_port(s: &str) -> (String, u16) {
    let trimmed = s.trim();
    if let Some((h, p)) = trimmed.split_once(':') {
        let port = p.parse().unwrap_or(DEFAULT_PORT);
        let host = if h.is_empty() { "127.0.0.1" } else { h };
        (host.to_string(), port)
    } else if trimmed.is_empty() {
        ("127.0.0.1".to_string(), DEFAULT_PORT)
    } else {
        (trimmed.to_string(), DEFAULT_PORT)
    }
}

fn main() {
    let cli = parse_cli_args();
    let shared_map = GameMap::aram_bridge();
    let mut settings = GameSettings::load();

    let mut menu_state = MainMenuState::new(settings.loc());
    if !settings.player_name.is_empty() {
        menu_state.player_name = settings.player_name.clone();
    }
    menu_state.settings_open = cli.open_settings;
    if cli.open_browser {
        menu_state.view = MenuSubView::ServerBrowser;
    }
    if let Some(name) = cli.name {
        menu_state.player_name = name;
        menu_state.persist_player_name = false;
    }

    let mut screen = if cli.showcase {
        let mut world = World::new(shared_map.clone());
        let mut first_id = None;
        for (i, champ) in ChampionId::ALL.iter().enumerate() {
            let row = (i / 5) as f32;
            let col = (i % 5) as f32 - 2.0;
            let pos = Vec2::new(row * 2.8 - 1.4, col * 2.1);
            let team = if i < 5 { Team::Blue } else { Team::Red };
            let id = world.spawn_champion(*champ, team, pos);
            if let Some(u) = world.units.get_mut(id) {
                // Face straight toward the showcase camera (-X) with a slight turn so right-hand weapons stay clear!
                u.facing = std::f32::consts::PI + 0.14;
            }
            if first_id.is_none() {
                first_id = Some(id);
            }
        }
        AppScreen::InGame {
            mode: GameMode::Local {
                world,
                player_id: first_id.unwrap(),
                prev_pos: HashMap::new(),
                accumulator: 0.0,
                match_time: 0.0,
            },
            _hosted_server: None,
            paused: false,
        }
    } else if cli.sandbox {
        let (world, player_id) = World::new_aram_sandbox();
        AppScreen::InGame {
            mode: GameMode::Local {
                world,
                player_id,
                prev_pos: HashMap::new(),
                accumulator: 0.0,
                match_time: 0.0,
            },
            _hosted_server: None,
            paused: false,
        }
    } else if let Some((host, port)) = cli.connect {
        println!("[BOBA-CLIENT] Connecting to {host}:{port}...");
        match NetClient::connect(&host, port, &menu_state.player_name, settings.client_token, &shared_map) {
            Ok(net) => AppScreen::Lobby {
                net,
                hosted_server: None,
            },
            Err(err) => {
                menu_state.status_error = Some(err);
                AppScreen::MainMenu
            }
        }
    } else {
        AppScreen::MainMenu
    };

    unsafe {
        SetTraceLogLevel(LOG_WARNING);
        let mut flags = FLAG_WINDOW_RESIZABLE | FLAG_MSAA_4X_HINT;
        if settings.vsync {
            flags |= FLAG_VSYNC_HINT;
        }
        SetConfigFlags(flags);
        let title = CString::new("BOBA - The Bridge of Gielinor (OSRS HD + MOBA 3v3)").unwrap();
        InitWindow(1280, 720, title.as_ptr());
        SetExitKey(KEY_NULL);
        HideCursor();
        if settings.borderless {
            ToggleBorderlessWindowed();
            HideCursor();
        }
    }
    // 100% procedural bake-in-RAM audio (auto-disabled under --mute or --screenshot!)
    let mut audio = AudioEngine::init(!cli.mute && cli.screenshot.is_none(), &settings);
    let mut applied_fps_cap: i32 = -1;
    let mut applied_borderless = settings.borderless;
    let mut visual_facing: HashMap<u32, f32> = HashMap::with_capacity(64);
    let mut pause_settings_open = false;
    // Mid-match champion picker (online, host allows swaps), opened from pause.
    let mut champ_picker_open = false;
    // "Leave match?" popup opened by the pause menu's Main Menu button.
    let mut leave_confirm_open = false;
    let mut settings_ui = SettingsUiState::new();
    if cli.open_controls {
        settings_ui.tab = SettingsTab::Controls;
    } else if cli.open_audio {
        settings_ui.tab = SettingsTab::Audio;
    }
    let mut lan_browser = LanBrowser::new();
    let mut minimap = MinimapRenderer::new(&shared_map);
    let mut tco_toggled = false;
    let mut selected_target_net_id: Option<u32> = None;
    let mut ping_wheel: Option<(Vector2, Vec2, bool)> = None; // (center_screen, world_pos, via_ctrl_lmb)
    let mut mouse_over_hud_prev = false;
    let mut mouse_over_minimap_prev = false;
    let mut recap_expanded = true;

    let world_shader = WorldShader::load();
    let fonts = UiFonts::load();
    let mut world_material = unsafe { LoadMaterialDefault() };
    world_material.shader = world_shader.shader;

    let map_render = MapRenderData::build(&shared_map);
    world_shader.set_torches(&map_render.torch_lights);
    world_shader.set_map_bounds([
        shared_map.origin.x,
        shared_map.origin.y,
        1.0 / (shared_map.width as f32 * shared_map.cell_size),
        1.0 / (shared_map.height as f32 * shared_map.cell_size),
    ]);

    let mut fog_renderer = FogOfWarRenderer::new(shared_map.width, shared_map.height);
    // Attach Fog of War texture to Material slot 0 (texture0) so every DrawMesh binds it automatically!
    let default_albedo_tex = unsafe { (*world_material.maps).texture };
    unsafe {
        (*world_material.maps).texture = fog_renderer.texture();
    }
    let champ_meshes = ChampionMeshLibrary::build_all();
    let proj_meshes = ProjectileMeshes::build_all();
    let portraits_lib = PortraitLibrary::bake_all(&champ_meshes, &map_render, &world_shader, world_material);
    let mut vfx = CombatVfx::new();
    let mut hud_state = HudState::new();

    let mut camera = MobaCamera::new(Vec2::new(-12.0, -12.0));
    if cli.showcase {
        camera.target = Vec2::ZERO;
        camera.distance = 13.5;
        camera.pitch_deg = 28.0;
        camera.locked = false;
    }

    let mut click_fx: Option<ClickIndicator> = None;
    let mut hold_move_cd: f32 = 0.0;
    let mut rmb_drag_mode = RmbDragMode::None;
    let mut debug_hud = false;
    let mut attack_move_mode = false;
    let mut aiming_slot: Option<SpellSlot> = None;
    let mut frame_counter: u32 = 0;
    let mut should_quit = false;
    let mut scene = SceneBuffers::new();

    while !should_quit && unsafe { !WindowShouldClose() } {
        frame_counter += 1;
        let dt = snap_frame_dt(unsafe { GetFrameTime() }.min(0.05));
        let now = unsafe { GetTime() } as f32;

        // Compute responsive UI scale for current window resolution (720p / 1080p / 1440p / 4K)
        let ui_scale = unsafe { settings.effective_ui_scale(GetScreenWidth(), GetScreenHeight()) };

        // Global display hotkeys (F4 VSync, F11 Borderless Fullscreen)
        unsafe {
            if IsKeyPressed(KEY_F4) {
                settings.vsync = !settings.vsync;
                if settings.vsync {
                    SetWindowState(FLAG_VSYNC_HINT);
                } else {
                    ClearWindowState(FLAG_VSYNC_HINT);
                }
                settings.save();
            }
            if IsKeyPressed(KEY_F11) {
                settings.borderless = !settings.borderless;
                ToggleBorderlessWindowed();
                HideCursor();
                applied_borderless = settings.borderless;
                settings.save();
            }
        }

        // Sync display settings toggled via Settings Modal
        if settings.borderless != applied_borderless {
            unsafe {
                ToggleBorderlessWindowed();
                HideCursor();
            }
            applied_borderless = settings.borderless;
        }
        unsafe {
            let currently_vsync = IsWindowState(FLAG_VSYNC_HINT);
            if settings.vsync != currently_vsync {
                if settings.vsync {
                    SetWindowState(FLAG_VSYNC_HINT);
                } else {
                    ClearWindowState(FLAG_VSYNC_HINT);
                }
            }
        }

        // Mouse lock: only during an unpaused match with the window focused,
        // so menus, the pause screen and alt-tab always get a free cursor.
        sync_mouse_lock(
            settings.lock_mouse
                && cli.screenshot.is_none()
                && unsafe { IsWindowFocused() }
                && matches!(screen, AppScreen::InGame { paused: false, .. }),
        );

        // Eco-Pacing (keeps Apple Silicon M1 & laptops cool!):
        // - 30 FPS when window is unfocused (if eco_unfocused enabled)
        // - 60 FPS in Main Menu / Lobby
        // - User FPS cap (default 120 FPS) during active matches
        let desired_fps = if cli.screenshot.is_some() {
            0
        } else if settings.eco_unfocused && unsafe { !IsWindowFocused() } {
            30
        } else if !matches!(screen, AppScreen::InGame { .. }) {
            60
        } else {
            settings.target_fps()
        };
        if desired_fps != applied_fps_cap {
            unsafe { SetTargetFPS(desired_fps) };
            applied_fps_cap = desired_fps;
        }

        // Screen transitions requested inside match arms
        let mut next_screen: Option<AppScreen> = None;

        match &mut screen {
            AppScreen::MainMenu => {
                if menu_state.view == MenuSubView::ServerBrowser {
                    lan_browser.poll();
                }

                let ang = now * 0.14;
                let cam_pos = Vector3::new(ang.cos() * 24.0, 14.5, ang.sin() * 24.0);
                let menu_cam = Camera3D {
                    position: cam_pos,
                    target: Vector3::new(0.0, 0.8, 0.0),
                    up: Vector3::new(0.0, 1.0, 0.0),
                    fovy: 34.0,
                    projection: CAMERA_PERSPECTIVE,
                };
                world_shader.set_fog_of_war_enabled(false);
                world_shader.set_frame_uniforms(cam_pos, now, settings.animated_env);

                unsafe {
                    BeginDrawing();
                    ClearBackground(Color::rgb(82, 102, 125));
                    reset_frame_stencil_ids();
                    BeginMode3D(menu_cam);
                }
                map_render.draw(&world_shader, world_material, now);
                draw_decorative_structures(&map_render, &shared_map, now, &world_shader, world_material);
                unsafe { EndMode3D() };

                match draw_main_menu(
                    &fonts,
                    &mut menu_state,
                    &mut settings,
                    &lan_browser.servers,
                    ui_scale,
                ) {
                    MainMenuAction::None => {}
                    MainMenuAction::ScanLan => {
                        lan_browser.scan_now();
                    }
                    MainMenuAction::OpenSettings => {
                        menu_state.settings_open = true;
                    }
                    MainMenuAction::HostMatch {
                        server_name,
                        port,
                        fill_bots,
                        options,
                    } => {
                        menu_state.status_error = None;
                        // The creator's identity token makes them the host: only
                        // they can change these settings later in the lobby.
                        let config = ServerConfig {
                            server_name,
                            fill_bots,
                            options,
                            rules: boba_sim::MatchRules::ARAM_3V3,
                            host_token: Some(settings.client_token),
                            surrender_after_secs: boba_server::SURRENDER_AFTER_SECS,
                        };
                        match EmbeddedServer::spawn(port, config) {
                            Ok(srv) => {
                                match NetClient::connect(
                                    "127.0.0.1",
                                    port,
                                    &menu_state.player_name,
                                    settings.client_token,
                                    &shared_map,
                                ) {
                                    Ok(net) => {
                                        next_screen = Some(AppScreen::Lobby {
                                            net,
                                            hosted_server: Some(srv),
                                        });
                                    }
                                    Err(err) => {
                                        menu_state.status_error = Some(err);
                                    }
                                }
                            }
                            Err(err) => {
                                menu_state.status_error = Some(err);
                            }
                        }
                    }
                    MainMenuAction::JoinAddr(addr) => {
                        menu_state.status_error = None;
                        let (host, port) = parse_host_port(&addr);
                        match NetClient::connect(
                            &host,
                            port,
                            &menu_state.player_name,
                            settings.client_token,
                            &shared_map,
                        ) {
                            Ok(net) => {
                                next_screen = Some(AppScreen::Lobby {
                                    net,
                                    hosted_server: None,
                                });
                            }
                            Err(err) => {
                                menu_state.status_error = Some(err);
                            }
                        }
                    }
                    MainMenuAction::StartSandbox => {
                        let (world, player_id) = World::new_aram_sandbox();
                        camera = MobaCamera::new(world.units[player_id].pos);
                        vfx = CombatVfx::new();
                        audio.reset_match_state();
                        audio.play_ui(SfxId::MatchStart);
                        next_screen = Some(AppScreen::InGame {
                            mode: GameMode::Local {
                                world,
                                player_id,
                                prev_pos: HashMap::new(),
                                accumulator: 0.0,
                                match_time: 0.0,
                            },
                            _hosted_server: None,
                            paused: false,
                        });
                    }
                    MainMenuAction::Quit => should_quit = true,
                }

                if menu_state.settings_open {
                    let close_via_esc =
                        !settings_ui.is_capturing_key() && unsafe { IsKeyPressed(KEY_ESCAPE) };
                    let s_act = if close_via_esc {
                        SettingsAction::Closed
                    } else {
                        draw_settings_modal(&fonts, &mut settings, &mut settings_ui, ui_scale)
                    };
                    match s_act {
                        SettingsAction::Open => {}
                        SettingsAction::Changed => {
                            audio.apply_settings(&settings);
                        }
                        SettingsAction::TestMumble => {
                            audio.apply_settings(&settings);
                            audio.preview_mumble();
                        }
                        SettingsAction::TestSfx => {
                            audio.apply_settings(&settings);
                            audio.preview_sfx();
                        }
                        SettingsAction::Closed => {
                            audio.apply_settings(&settings);
                            audio.play_ui(SfxId::UiClick);
                            settings_ui.reset_transient();
                            menu_state.settings_open = false;
                        }
                    }
                }

                if should_draw_custom_cursor() {
                    draw_custom_cursor(
                        unsafe { GetMousePosition() },
                        CursorKind::Default,
                        false,
                        ui_scale,
                        settings.cursor_scale_pct,
                    );
                }
                unsafe { EndDrawing() };
            }

            AppScreen::Lobby { net, hosted_server } => {
                net.poll(dt, &shared_map);
                let loc = settings.loc();

                // Only servers that actually answered go in the Recent list.
                if std::mem::take(&mut net.newly_connected) && hosted_server.is_none() {
                    settings.record_recent_server(&net.server_addr);
                }
                if net.disconnected {
                    menu_state.status_error = Some(if net.connect_failed {
                        format!("{} {}", loc.err_unreachable, net.server_addr)
                    } else {
                        loc.err_disconnected.to_string()
                    });
                    next_screen = Some(AppScreen::MainMenu);
                }

                let (preview_champ, preview_team) = net
                    .lobby
                    .as_ref()
                    .and_then(|l| {
                        net.player_slot_id
                            .and_then(|sid| l.slots.iter().find(|s| s.slot_id == sid))
                    })
                    .map_or((ChampionId::Mongo, net.player_team), |s| (s.champion, s.team));

                let cam_pos = Vector3::new(-6.4, 3.1, 0.0);
                let lobby_cam = Camera3D {
                    position: cam_pos,
                    target: Vector3::new(0.0, 1.05, 0.0),
                    up: Vector3::new(0.0, 1.0, 0.0),
                    fovy: 32.0,
                    projection: CAMERA_PERSPECTIVE,
                };
                world_shader.set_fog_of_war_enabled(false);
                world_shader.set_frame_uniforms(cam_pos, now, settings.animated_env);

                unsafe {
                    BeginDrawing();
                    ClearBackground(Color::rgb(82, 102, 125));
                    reset_frame_stencil_ids();
                    BeginMode3D(lobby_cam);
                }
                map_render.draw(&world_shader, world_material, now);
                draw_decorative_structures(&map_render, &shared_map, now, &world_shader, world_material);

                let spin_facing = std::f32::consts::PI + (now * 0.55).sin() * 0.65;
                if settings.shadows == ShadowQuality::PlanarStencil {
                    begin_flat_shadow_pass();
                    champ_meshes.draw_champion_shadow(
                        preview_champ,
                        preview_team,
                        Vec2::ZERO,
                        0.02,
                        0.0,
                        spin_facing,
                        now,
                        AnimState::Idle,
                        1.0,
                        &world_shader,
                        world_material,
                    );
                    end_flat_shadow_pass();
                } else if settings.shadows == ShadowQuality::SimpleDisc {
                    draw_simple_disc_shadow(Vec2::ZERO, 0.02, 0.72);
                }

                champ_meshes.draw_champion_body(
                    preview_champ,
                    preview_team,
                    Vec2::ZERO,
                    0.02,
                    0.0,
                    spin_facing,
                    now,
                    AnimState::Idle,
                    1.0,
                    false,
                    false,
                    StatusFlags::default(),
                    false,
                    None,
                    &world_shader,
                    world_material,
                );
                unsafe { EndMode3D() };

                let host_port = hosted_server.as_ref().map_or(DEFAULT_PORT, |s| s.port);
                match draw_lobby_screen(
                    &fonts,
                    loc,
                    net.lobby.as_ref(),
                    net.player_slot_id,
                    hosted_server.is_some(),
                    host_port,
                    net.ping_ms,
                    (!net.connected).then_some(net.server_addr.as_str()),
                    ui_scale,
                ) {
                    LobbyAction::None => {}
                    LobbyAction::SelectChampion(c) => {
                        net.lobby_select_champion(c);
                        audio.play_mumble(c, MumbleIntent::Cast, now, true, Vec2::ZERO, Vec2::ZERO);
                    }
                    LobbyAction::SwitchTeam => {
                        net.lobby_switch_team();
                        audio.play_ui(SfxId::UiClick);
                    }
                    LobbyAction::ToggleReady => {
                        net.lobby_toggle_ready();
                        audio.play_ui(SfxId::UiConfirm);
                    }
                    LobbyAction::ToggleFillBots => {
                        let cur = net.lobby.as_ref().map_or(true, |l| l.fill_bots);
                        net.lobby_set_fill_bots(!cur);
                        audio.play_ui(SfxId::UiClick);
                    }
                    LobbyAction::SetOptions(options) => {
                        net.lobby_set_options(options);
                        audio.play_ui(SfxId::UiClick);
                    }
                    LobbyAction::LeaveLobby => {
                        audio.play_ui(SfxId::UiCancel);
                        next_screen = Some(AppScreen::MainMenu);
                    }
                }

                if should_draw_custom_cursor() {
                    draw_custom_cursor(
                        unsafe { GetMousePosition() },
                        CursorKind::Default,
                        false,
                        ui_scale,
                        settings.cursor_scale_pct,
                    );
                }
                unsafe { EndDrawing() };
            }

            AppScreen::InGame {
                mode,
                _hosted_server: _,
                paused,
            } => {
                let loc = settings.loc();
                unsafe {
                    if IsKeyPressed(KEY_F3) {
                        debug_hud = !debug_hud;
                    }
                    if IsKeyPressed(KEY_F2) {
                        if let GameMode::Local { world, .. } = mode {
                            world.sparring_ai = !world.sparring_ai;
                        }
                    }
                    if IsKeyPressed(KEY_ESCAPE) {
                        if ping_wheel.is_some() {
                            ping_wheel = None;
                        } else if aiming_slot.is_some() || attack_move_mode {
                            aiming_slot = None;
                            attack_move_mode = false;
                        } else if pause_settings_open {
                            if !settings_ui.is_capturing_key() {
                                settings_ui.reset_transient();
                                pause_settings_open = false;
                            }
                        } else if champ_picker_open {
                            champ_picker_open = false;
                        } else if leave_confirm_open {
                            leave_confirm_open = false;
                        } else {
                            *paused = !*paused;
                        }
                    }
                }

                // Target Champions Only (Toggle or Hold mode)
                let tco_active = if *paused || settings.keys.target_champions_only == 0 {
                    false
                } else if settings.target_champs_only_toggle {
                    if unsafe { IsKeyPressed(settings.keys.target_champions_only) } {
                        tco_toggled = !tco_toggled;
                    }
                    tco_toggled
                } else {
                    unsafe { IsKeyDown(settings.keys.target_champions_only) }
                };

                let rl_cam_input = camera.to_raylib();
                let ground_cursor = camera.mouse_to_ground().unwrap_or(camera.target);
                let mouse_pos = unsafe { GetMousePosition() };
                let over_ui = mouse_over_minimap_prev || mouse_over_hud_prev;

                let hovered_net_id = if *paused || over_ui || ping_wheel.is_some() {
                    None
                } else {
                    pick_hovered_unit(mode, rl_cam_input, tco_active)
                };
                let hovering_self = !*paused
                    && !over_ui
                    && ping_wheel.is_none()
                    && hovered_net_id.is_none()
                    && is_cursor_over_self(mode, rl_cam_input);
                let cursor_kind = if *paused || over_ui || ping_wheel.is_some() {
                    CursorKind::Default
                } else if hovering_self && aiming_slot.is_some() {
                    CursorKind::AllyShield
                } else {
                    resolve_cursor_kind(mode, hovered_net_id, attack_move_mode)
                };

                // Gameplay input (disabled while Pause Menu is open)
                let mut fired_spell: Option<SpellSlot> = None;
                let mut self_cast_spell = false;
                let mut selected_champ: Option<ChampionId> = None;
                let mut cancel_consumed_rmb = false;
                let mut submitted_ping: Option<(boba_protocol::PingKind, Vec2)> = None;
                let (
                    mut rmb_pressed,
                    mut rmb_held,
                    mut lmb_pressed,
                    mut stop_pressed,
                    mut instant_attack_move_pressed,
                ) = (false, false, false, false, false);

                if !*paused {
                    let keys = &settings.keys;
                    unsafe {
                        let raw_rmb_pressed = IsMouseButtonPressed(MOUSE_BUTTON_RIGHT);
                        let raw_rmb_held = IsMouseButtonDown(MOUSE_BUTTON_RIGHT);
                        let raw_lmb_pressed = IsMouseButtonPressed(MOUSE_BUTTON_LEFT);
                        let raw_lmb_down = IsMouseButtonDown(MOUSE_BUTTON_LEFT);
                        let ctrl_held = IsKeyDown(KEY_LEFT_CONTROL);
                        let shift_held = IsKeyDown(KEY_LEFT_SHIFT) || IsKeyDown(KEY_RIGHT_SHIFT);
                        let alt_held = IsKeyDown(KEY_LEFT_ALT) || IsKeyDown(KEY_RIGHT_ALT);

                        // 4-Way Radial Ping Wheel (hold Ping key OR Ctrl + Left-Click drag)
                        if let Some((wheel_center, world_pos, via_ctrl)) = ping_wheel {
                            let released = if via_ctrl {
                                !raw_lmb_down
                            } else {
                                keys.ping_wheel == 0 || !IsKeyDown(keys.ping_wheel)
                            };
                            if raw_rmb_pressed {
                                ping_wheel = None;
                                cancel_consumed_rmb = true;
                            } else if released {
                                if let Some(kind) =
                                    pick_ping_wheel_selection(wheel_center, mouse_pos, ui_scale)
                                {
                                    submitted_ping = Some((kind, world_pos));
                                }
                                ping_wheel = None;
                            }
                        } else if !over_ui {
                            if keys.ping_wheel != 0 && IsKeyPressed(keys.ping_wheel) {
                                ping_wheel = Some((mouse_pos, ground_cursor, false));
                            } else if ctrl_held && raw_lmb_pressed {
                                ping_wheel = Some((mouse_pos, ground_cursor, true));
                            }
                        }

                        // Gate world mouse clicks when hovering minimap / bottom HUD / ping wheel
                        if ping_wheel.is_none() && !mouse_over_minimap_prev {
                            rmb_pressed = raw_rmb_pressed && !mouse_over_hud_prev;
                            rmb_held = raw_rmb_held && !mouse_over_hud_prev;
                            lmb_pressed = raw_lmb_pressed && !mouse_over_hud_prev;
                        }

                        stop_pressed = keys.stop != 0 && IsKeyPressed(keys.stop);
                        instant_attack_move_pressed = keys.attack_move_click != 0
                            && IsKeyPressed(keys.attack_move_click);

                        if keys.attack_move != 0 && IsKeyPressed(keys.attack_move) {
                            attack_move_mode = !attack_move_mode;
                            aiming_slot = None;
                        }
                        if instant_attack_move_pressed {
                            attack_move_mode = false;
                            aiming_slot = None;
                        }

                        for (key, slot) in [
                            (keys.spell_q, SpellSlot::Q),
                            (keys.spell_w, SpellSlot::W),
                            (keys.spell_e, SpellSlot::E),
                            (keys.spell_r, SpellSlot::R),
                        ] {
                            if key == 0 {
                                continue;
                            }
                            let base_mode = settings.cast_modes[slot.index()];
                            // Shift + Spell temporarily shows indicator even if slot is Smart Cast!
                            let eff_mode = if shift_held && base_mode == CastMode::SmartCast {
                                CastMode::QuickWithIndicator
                            } else {
                                base_mode
                            };
                            if IsKeyPressed(key) {
                                attack_move_mode = false;
                                if alt_held {
                                    fired_spell = Some(slot);
                                    self_cast_spell = true;
                                    aiming_slot = None;
                                } else {
                                    match eff_mode {
                                        CastMode::SmartCast => {
                                            fired_spell = Some(slot);
                                            aiming_slot = None;
                                        }
                                        CastMode::QuickWithIndicator => {
                                            if is_instant_self_spell(mode, slot) {
                                                fired_spell = Some(slot);
                                                aiming_slot = None;
                                            } else {
                                                aiming_slot = Some(slot);
                                            }
                                        }
                                        CastMode::NormalClick => {
                                            if is_instant_self_spell(mode, slot) {
                                                fired_spell = Some(slot);
                                                aiming_slot = None;
                                            } else if aiming_slot == Some(slot) {
                                                aiming_slot = None;
                                            } else {
                                                aiming_slot = Some(slot);
                                            }
                                        }
                                    }
                                }
                            }
                            if IsKeyReleased(key)
                                && aiming_slot == Some(slot)
                                && eff_mode != CastMode::NormalClick
                            {
                                fired_spell = Some(slot);
                                aiming_slot = None;
                            }
                        }

                        // Normal Cast confirmation via Left Click
                        if lmb_pressed {
                            if let Some(slot) = aiming_slot {
                                if settings.cast_modes[slot.index()] == CastMode::NormalClick {
                                    fired_spell = aiming_slot.take();
                                    lmb_pressed = false;
                                }
                            }
                        }
                    }

                    // Plain Left-Click on a unit selects it in the Target Frame (top-left)
                    if lmb_pressed && !attack_move_mode && aiming_slot.is_none() && ping_wheel.is_none() {
                        selected_target_net_id = hovered_net_id;
                    }

                    selected_champ = check_champion_hotkey();
                    if rmb_pressed && (aiming_slot.is_some() || attack_move_mode) {
                        aiming_slot = None;
                        attack_move_mode = false;
                        cancel_consumed_rmb = true;
                        rmb_drag_mode = RmbDragMode::None;
                    }
                    if !rmb_held {
                        rmb_drag_mode = RmbDragMode::None;
                    }
                }

                hold_move_cd = (hold_move_cd - dt).max(0.0);
                let mut focus_pos = camera.target;
                let mut disconnected_now = false;

                match mode {
                    GameMode::Local {
                        world,
                        player_id,
                        prev_pos,
                        accumulator,
                        match_time,
                    } => {
                        *match_time += dt;
                        if let Some(champ) = selected_champ {
                            world.set_champion(*player_id, champ);
                            aiming_slot = None;
                        }
                        if let Some(slot) = fired_spell {
                            let target_uid = if self_cast_spell {
                                Some(*player_id)
                            } else {
                                hovered_net_id
                                    .and_then(|nid| world.find_by_net_id(nid))
                                    .or_else(|| if hovering_self { Some(*player_id) } else { None })
                            };
                            let cast_pos = if self_cast_spell {
                                world.units[*player_id].pos
                            } else {
                                ground_cursor
                            };
                            world.order_cast_spell(*player_id, slot, cast_pos, target_uid);
                        }
                        if let Some((kind, ppos)) = submitted_ping {
                            vfx.push_ping(ppos, kind, menu_state.player_name.clone());
                            audio.play_ping(kind, ppos, camera.target);
                        }
                        if (attack_move_mode && lmb_pressed) || instant_attack_move_pressed {
                            attack_move_mode = false;
                            if let UnitKind::Champion(c) = world.units[*player_id].kind {
                                if world.units[*player_id].alive {
                                    audio.play_mumble(c, MumbleIntent::Move, now, true, world.units[*player_id].pos, camera.target);
                                }
                            }
                            if let Some(tid) = hovered_net_id
                                .and_then(|nid| world.find_by_net_id(nid))
                                .filter(|&id| world.units[id].team != world.units[*player_id].team)
                            {
                                let tpos = world.units[tid].pos;
                                selected_target_net_id = Some(world.units[tid].net_id);
                                world.order_attack_unit(*player_id, tid);
                                click_fx = Some(ClickIndicator {
                                    pos: tpos,
                                    timer: 0.0,
                                    duration: 0.36,
                                    is_attack: true,
                                });
                            } else {
                                world.order_attack_move_with_mode(
                                    *player_id,
                                    ground_cursor,
                                    settings.attack_move_on_cursor,
                                );
                                click_fx = Some(ClickIndicator {
                                    pos: ground_cursor,
                                    timer: 0.0,
                                    duration: 0.36,
                                    is_attack: true,
                                });
                            }
                        } else if stop_pressed {
                            world.order_stop(*player_id);
                        } else if !cancel_consumed_rmb && rmb_pressed {
                            hold_move_cd = 0.14;
                            if let UnitKind::Champion(c) = world.units[*player_id].kind {
                                if world.units[*player_id].alive {
                                    audio.play_mumble(c, MumbleIntent::Move, now, true, world.units[*player_id].pos, camera.target);
                                }
                            }
                            let clicked_enemy = hovered_net_id
                                .and_then(|nid| world.find_by_net_id(nid))
                                .filter(|&id| world.units[id].team != world.units[*player_id].team);
                            if let Some(enemy_id) = clicked_enemy {
                                rmb_drag_mode = RmbDragMode::Attacking;
                                selected_target_net_id = Some(world.units[enemy_id].net_id);
                                let epos = world.units[enemy_id].pos;
                                world.order_attack_unit(*player_id, enemy_id);
                                click_fx = Some(ClickIndicator {
                                    pos: epos,
                                    timer: 0.0,
                                    duration: 0.36,
                                    is_attack: true,
                                });
                            } else {
                                rmb_drag_mode = RmbDragMode::Moving;
                                world.order_move(*player_id, ground_cursor);
                                click_fx = Some(ClickIndicator {
                                    pos: ground_cursor,
                                    timer: 0.0,
                                    duration: 0.36,
                                    is_attack: false,
                                });
                            }
                        } else if !cancel_consumed_rmb
                            && rmb_held
                            && rmb_drag_mode == RmbDragMode::Moving
                            && hold_move_cd <= 0.0
                        {
                            hold_move_cd = 0.045;
                            world.order_move(*player_id, ground_cursor);
                        }

                        *accumulator += dt;
                        while *accumulator >= FIXED_DT {
                            prev_pos.clear();
                            for (id, u) in &world.units {
                                if u.alive {
                                    prev_pos.insert(id, u.pos);
                                }
                            }
                            world.step(FIXED_DT);
                            vfx.ingest_events(&world.events, loc);
                            let my_team_l = world.units[*player_id].team;
                            let my_nid_l = Some(world.units[*player_id].net_id);
                            let my_champ_l = match world.units[*player_id].kind {
                                UnitKind::Champion(c) => c,
                                _ => ChampionId::Mongo,
                            };
                            audio.ingest_events(&world.events, camera.target, my_team_l, my_nid_l, my_champ_l, now);
                            *accumulator -= FIXED_DT;
                        }

                        let alpha = (*accumulator / FIXED_DT).clamp(0.0, 1.0);
                        if let Some(u) = world.units.get(*player_id) {
                            focus_pos = safe_lerp_pos(prev_pos.get(player_id).copied(), u.pos, alpha);
                        }
                    }

                    GameMode::Online { net, anim_time } => {
                        *anim_time += dt;
                        if let Some(slot) = fired_spell {
                            let target_net_id = if self_cast_spell {
                                net.player_net_id
                            } else {
                                hovered_net_id.or_else(|| {
                                    if hovering_self {
                                        net.player_net_id
                                    } else {
                                        None
                                    }
                                })
                            };
                            let cast_pos = if self_cast_spell {
                                focus_pos
                            } else {
                                ground_cursor
                            };
                            net.send_command(
                                PlayerCommand::CastSpell {
                                    slot,
                                    target_pos: cast_pos,
                                    target_net_id,
                                },
                                &shared_map,
                            );
                        }
                        if let Some((kind, ppos)) = submitted_ping {
                            net.send_ping(kind, ppos);
                        }
                        if (attack_move_mode && lmb_pressed) || instant_attack_move_pressed {
                            attack_move_mode = false;
                            let clicked_enemy = hovered_net_id.filter(|&nid| {
                                net.latest_snapshot().is_some_and(|s| {
                                    s.units
                                        .iter()
                                        .find(|u| u.net_id == nid)
                                        .is_some_and(|u| u.team != net.player_team)
                                })
                            });
                            if let Some(eid) = clicked_enemy {
                                selected_target_net_id = Some(eid);
                                net.send_command(
                                    PlayerCommand::AttackUnit { target_net_id: eid },
                                    &shared_map,
                                );
                            } else {
                                net.send_command(
                                    PlayerCommand::AttackMove {
                                        dest: ground_cursor,
                                        on_cursor: settings.attack_move_on_cursor,
                                    },
                                    &shared_map,
                                );
                            }
                            click_fx = Some(ClickIndicator {
                                pos: ground_cursor,
                                timer: 0.0,
                                duration: 0.36,
                                is_attack: true,
                            });
                        } else if stop_pressed {
                            net.send_command(PlayerCommand::Stop, &shared_map);
                        } else if !cancel_consumed_rmb && rmb_pressed {
                            hold_move_cd = 0.14;
                            if let Some((c, true)) = net.player_net_id.and_then(|pid| {
                                net.latest_snapshot().and_then(|s| {
                                    s.units.iter().find(|u| u.net_id == pid).and_then(|u| match u.kind {
                                        UnitKind::Champion(c) => Some((c, u.alive())),
                                        _ => None,
                                    })
                                })
                            }) {
                                audio.play_mumble(c, MumbleIntent::Move, now, true, focus_pos, camera.target);
                            }
                            let clicked_enemy = hovered_net_id.filter(|&nid| {
                                net.latest_snapshot().is_some_and(|s| {
                                    s.units
                                        .iter()
                                        .find(|u| u.net_id == nid)
                                        .is_some_and(|u| u.team != net.player_team)
                                })
                            });
                            if let Some(eid) = clicked_enemy {
                                rmb_drag_mode = RmbDragMode::Attacking;
                                net.send_command(
                                    PlayerCommand::AttackUnit { target_net_id: eid },
                                    &shared_map,
                                );
                                click_fx = Some(ClickIndicator {
                                    pos: ground_cursor,
                                    timer: 0.0,
                                    duration: 0.36,
                                    is_attack: true,
                                });
                            } else {
                                rmb_drag_mode = RmbDragMode::Moving;
                                net.send_command(PlayerCommand::MoveTo(ground_cursor), &shared_map);
                                click_fx = Some(ClickIndicator {
                                    pos: ground_cursor,
                                    timer: 0.0,
                                    duration: 0.36,
                                    is_attack: false,
                                });
                            }
                        } else if !cancel_consumed_rmb
                            && rmb_held
                            && rmb_drag_mode == RmbDragMode::Moving
                            && hold_move_cd <= 0.0
                        {
                            hold_move_cd = 0.045;
                            net.send_command(PlayerCommand::MoveTo(ground_cursor), &shared_map);
                        }

                        net.poll(dt, &shared_map);
                        if net.disconnected {
                            disconnected_now = true;
                        }
                        if !net.pending_events.is_empty() {
                            let evs: Vec<_> = net.pending_events.drain(..).collect();
                            vfx.ingest_events(&evs, loc);
                            let my_champ_ev = net
                                .player_net_id
                                .and_then(|pid| {
                                    net.latest_snapshot().and_then(|s| {
                                        s.units.iter().find(|u| u.net_id == pid).and_then(|u| match u.kind {
                                            UnitKind::Champion(c) => Some(c),
                                            _ => None,
                                        })
                                    })
                                })
                                .unwrap_or(ChampionId::Mongo);
                            audio.ingest_events(&evs, camera.target, net.player_team, net.player_net_id, my_champ_ev, now);
                        }
                        if !net.pending_pings.is_empty() {
                            let pings: Vec<_> = net.pending_pings.drain(..).collect();
                            for p in pings {
                                let sender = net.display_name_for(p.sender_net_id, "Ally");
                                vfx.push_ping(p.pos, p.kind, sender);
                                audio.play_ping(p.kind, p.pos, camera.target);
                            }
                        }

                        if let (Some(pid), Some(snap)) = (net.player_net_id, net.render_snapshot())
                        {
                            if let Some(me) = snap.units.iter().find(|u| u.net_id == pid) {
                                let (pos, _, _) = net.sample_unit(me);
                                focus_pos = pos;
                                if me.alive() {
                                    net.last_death_recap = None;
                                }
                            }
                        }
                    }
                }

                if disconnected_now {
                    menu_state.status_error = Some(loc.err_connection_lost.to_string());
                    next_screen = Some(AppScreen::MainMenu);
                }

                if let Some(fx) = &mut click_fx {
                    fx.timer += dt;
                    if fx.timer >= fx.duration {
                        click_fx = None;
                    }
                }
                vfx.update(dt);

                let player_alive_now = match mode {
                    GameMode::Local {
                        world, player_id, ..
                    } => world.units[*player_id].alive,
                    GameMode::Online { net, .. } => net
                        .player_net_id
                        .and_then(|pid| {
                            net.latest_snapshot()
                                .and_then(|s| s.units.iter().find(|u| u.net_id == pid).map(|u| u.alive()))
                        })
                        .unwrap_or(true),
                };

                if !*paused {
                    camera.update(dt, focus_pos, &settings.keys, !player_alive_now);
                }
                let rl_cam = camera.to_raylib();
                world_shader.set_frame_uniforms(rl_cam.position, now, settings.animated_env);
                let cam_center = camera.target;
                let cull_r_sq = (camera.distance * 1.18 + 9.0).powi(2);

                // Update GPU Fog of War texture (disabled only in --showcase mode)
                if cli.showcase {
                    world_shader.set_fog_of_war_enabled(false);
                    minimap.update_fog(None, dt);
                } else {
                    match mode {
                        GameMode::Local {
                            world, player_id, ..
                        } => {
                            let my_team = world.units[*player_id].team;
                            let grid = world.vision.grid_for(my_team);
                            fog_renderer.update_from_grid(grid, dt);
                            minimap.update_fog(Some(grid), dt);
                        }
                        GameMode::Online { net, .. } => {
                            if let Some(snap) = net.render_snapshot() {
                                fog_renderer.update_from_online_units(
                                    &shared_map,
                                    &snap.units,
                                    net.player_team,
                                    dt,
                                );
                                minimap.update_fog(Some(fog_renderer.grid_slice()), dt);
                            }
                        }
                    }
                    world_shader.set_fog_of_war_enabled(true);
                }

                let player_hud = build_player_hud(mode, attack_move_mode, tco_active);
                let show_attack_range = !*paused
                    && (cli.show_range
                        || (settings.keys.show_range != 0
                            && unsafe { IsKeyDown(settings.keys.show_range) }));
                let (blue_kills, red_kills, match_time_secs) = match_banner_stats(mode);
                let (match_winner, my_team_val) = match mode {
                    GameMode::Local {
                        world, player_id, ..
                    } => (world.winner, world.units[*player_id].team),
                    GameMode::Online { net, .. } => (
                        net.latest_snapshot().and_then(|s| s.winner),
                        net.player_team,
                    ),
                };

                // ---- UNIFIED 3D RENDER PIPELINE (shared by Local Sandbox & Online Matches) ----
                scene.clear();
                let is_local_mode = matches!(mode, GameMode::Local { .. });
                let mut my_attack_range_opt: Option<(f32, ChampionId, bool)> = None;

                match mode {
                    GameMode::Local {
                        world,
                        player_id,
                        prev_pos,
                        accumulator,
                        ..
                    } => {
                        let alpha = (*accumulator / FIXED_DT).clamp(0.0, 1.0);
                        let fog_active = !cli.showcase;
                        let active_atk_target = world.units[*player_id].attack_target;

                        if let Some(me) = world.units.get(*player_id) {
                            if me.alive {
                                if let UnitKind::Champion(c) = me.kind {
                                    let q2 = c == ChampionId::Mongo
                                        && me.spells.slots[SpellSlot::Q.index()].recast_timer > 0.0;
                                    my_attack_range_opt = Some((me.stats.attack_range + me.radius, c, q2));
                                }
                            }
                        }

                        for r in &world.relics {
                            let avail = r.available();
                            scene.relic_states.push((r.pos, avail));
                            if avail {
                                scene.relics.push(r.pos);
                            }
                        }
                        for z in world.zones.values() {
                            scene.zones.push(SceneZone {
                                pos: z.pos,
                                radius: z.radius,
                                progress: (z.elapsed / z.duration.max(0.01)).clamp(0.0, 1.0),
                                visual: z.visual,
                            });
                        }
                        for (id, u) in &world.units {
                            if u.alive && matches!(u.kind, UnitKind::Turret { .. }) {
                                if let Some(tid) = u.attack_target {
                                    if let Some(t) = world.units.get(tid) {
                                        if t.alive
                                            && (!fog_active
                                                || world.vision.is_unit_visible_to(
                                                    &world.map,
                                                    my_team_val,
                                                    t,
                                                ))
                                        {
                                            let tpos = safe_lerp_pos(
                                                prev_pos.get(&tid).copied(),
                                                t.pos,
                                                alpha,
                                            );
                                            scene.lasers.push(SceneLaser {
                                                turret_pos: u.pos,
                                                target_pos: tpos,
                                                targeting_me: tid == *player_id,
                                                heat: u.turret_ramp,
                                            });
                                        }
                                    }
                                }
                            }
                            if u.alive
                                && fog_active
                                && !world.vision.is_unit_visible_to(&world.map, my_team_val, u)
                            {
                                continue;
                            }
                            let pos = if u.alive {
                                safe_lerp_pos(prev_pos.get(&id).copied(), u.pos, alpha)
                            } else {
                                u.pos
                            };
                            let label_name = match u.kind {
                                UnitKind::Champion(c) => c.meta().name.to_string(),
                                UnitKind::Dummy => "Dummy".to_string(),
                                k if k.is_structure() => structure_label(k, loc).0.to_string(),
                                _ => String::new(),
                            };
                            scene.units.push(SceneUnit {
                                net_id: u.net_id,
                                team: u.team,
                                kind: u.kind,
                                pos,
                                height: u.height,
                                raw_facing: u.facing,
                                radius: u.radius,
                                anim_time: u.anim_time,
                                anim_state: u.anim_state,
                                alive: u.alive,
                                in_bush: u.in_bush != 0,
                                hit_flash: u.hit_flash_timer > 0.0,
                                marked: u.buffs.has(BuffKind::MongoQMark),
                                status: u.status,
                                shield: u.shields.total(),
                                hp: u.hp,
                                max_hp: u.max_hp(),
                                mana: u.mana,
                                max_mana: u.max_mana(),
                                rick_r_executes: u.rick_r_executes,
                                primary_cc: u.primary_cc,
                                structure_invulnerable: u.structure_invulnerable,
                                turret_heat: u.turret_ramp,
                                turret_reinforced: u.turret_reinforced,
                                is_player: id == *player_id,
                                is_attack_target: active_atk_target == Some(id),
                                label_name,
                            });
                        }
                        for p in world.projectiles.values() {
                            if fog_active
                                && p.team != my_team_val
                                && !world.vision.is_point_visible_to(&world.map, my_team_val, p.pos)
                            {
                                continue;
                            }
                            let facing = match p.kind {
                                ProjectileKind::Linear { dir, .. } => dir.y.atan2(dir.x),
                                ProjectileKind::Homing { target } => world
                                    .units
                                    .get(target)
                                    .map_or(0.0, |t| (t.pos - p.pos).y.atan2((t.pos - p.pos).x)),
                            };
                            scene.projs.push(SceneProj {
                                net_id: p.net_id,
                                pos: p.pos,
                                facing,
                                visual: p.visual,
                            });
                        }
                    }
                    GameMode::Online { net, anim_time } => {
                        if let Some(snap) = net.render_snapshot() {
                            if player_hud.alive {
                                let r = snap.my_state.attack_range + player_hud.champ.meta().radius;
                                let q2 = player_hud.champ == ChampionId::Mongo
                                    && snap.my_state.recasts[SpellSlot::Q.index()] > 0.0;
                                my_attack_range_opt = Some((r, player_hud.champ, q2));
                            }
                            for r in &snap.relics {
                                let rpos = r.pos();
                                scene.relic_states.push((rpos, r.available));
                                if r.available {
                                    scene.relics.push(rpos);
                                }
                            }
                            for z in &snap.zones {
                                scene.zones.push(SceneZone {
                                    pos: z.pos(),
                                    radius: z.radius(),
                                    progress: z.progress(),
                                    visual: z.visual,
                                });
                            }
                            let atk_target_nid = snap.my_state.attack_target_net_id;
                            for u in &snap.units {
                                let alive = u.alive();
                                if alive && matches!(u.kind, UnitKind::Turret { .. }) {
                                    if let Some(tnid) = u.laser_target() {
                                        if let Some(tu) = snap
                                            .units
                                            .iter()
                                            .find(|x| x.net_id == tnid && x.alive())
                                        {
                                            let (tpos, _, _) = net.sample_unit(tu);
                                            scene.lasers.push(SceneLaser {
                                                turret_pos: u.pos(),
                                                target_pos: tpos,
                                                targeting_me: net.player_net_id == Some(tnid),
                                                heat: u.turret_heat(),
                                            });
                                        }
                                    }
                                }
                                let (pos, height, raw_facing) = if alive {
                                    net.sample_unit(u)
                                } else {
                                    (u.pos(), u.height(), u.facing())
                                };
                                let label_name = match u.kind {
                                    UnitKind::Champion(c) => {
                                        let meta = c.meta();
                                        format_unit_label(
                                            &net.display_name_for(u.net_id, meta.name),
                                            meta.name,
                                            settings.name_display,
                                        )
                                    }
                                    UnitKind::Dummy => "Dummy".to_string(),
                                    k if k.is_structure() => structure_label(k, loc).0.to_string(),
                                    _ => String::new(),
                                };
                                scene.units.push(SceneUnit {
                                    net_id: u.net_id,
                                    team: u.team,
                                    kind: u.kind,
                                    pos,
                                    height,
                                    raw_facing,
                                    radius: u.radius(),
                                    anim_time: *anim_time,
                                    anim_state: net.sample_unit_anim(u),
                                    alive,
                                    in_bush: u.in_bush != 0,
                                    hit_flash: u.hit_flash(),
                                    marked: u.marked(),
                                    status: u.status,
                                    shield: u.shield(),
                                    hp: u.hp(),
                                    max_hp: u.max_hp(),
                                    mana: u.mana(),
                                    max_mana: u.max_mana(),
                                    rick_r_executes: u.kills().min(255) as u8,
                                    primary_cc: u.primary_cc(),
                                    structure_invulnerable: u.structure_invulnerable(),
                                    turret_heat: u.turret_heat(),
                                    turret_reinforced: u.turret_reinforced(),
                                    is_player: net.player_net_id == Some(u.net_id),
                                    is_attack_target: atk_target_nid == Some(u.net_id),
                                    label_name,
                                });
                            }
                            for p in &snap.projectiles {
                                scene.projs.push(SceneProj {
                                    net_id: p.net_id,
                                    pos: net.sample_projectile(p),
                                    facing: p.facing(),
                                    visual: p.visual,
                                });
                            }
                        }
                    }
                }

                // Feed visible projectiles (with turret heat pitch) & relic transitions into generative audio!
                for u in &scene.units {
                    if u.alive && matches!(u.kind, UnitKind::Turret { .. }) {
                        scene.audio_turrets.push((u.pos, u.turret_heat));
                    }
                }
                for p in &scene.projs {
                    scene.audio_projs.push((p.net_id, p.pos, p.visual));
                }
                let turret_targeting_me = scene.lasers.iter().any(|l| l.targeting_me);
                audio.observe_projectiles(&scene.audio_projs, &scene.audio_turrets, cam_center);
                audio.observe_relics(&scene.relic_states, cam_center);
                audio.observe_local_player(
                    player_hud.champ,
                    player_hud.alive,
                    focus_pos,
                    player_hud.in_bush,
                    player_hud.cooldowns,
                    player_hud.recasts,
                    turret_targeting_me,
                    cam_center,
                    now,
                    *paused,
                );
                audio.update_ambience(cam_center, now, *paused);

                let active_map: &GameMap = match &*mode {
                    GameMode::Local { world, .. } => &world.map,
                    GameMode::Online { .. } => &shared_map,
                };

                unsafe {
                    BeginDrawing();
                    ClearBackground(Color::rgb(82, 102, 125));
                    reset_frame_stencil_ids();
                    BeginMode3D(rl_cam);
                }

                map_render.draw(&world_shader, world_material, now);

                // 1. Available Health Relic flames
                for &rpos in &scene.relics {
                    map_render.draw_relic_flame(rpos, now, &world_shader, world_material);
                }

                // 2. Single batched ground overlay pass (zones, bursts, pings, ranges, spell aim, lasers, marks)
                begin_ground_overlay_batch();
                for z in &scene.zones {
                    draw_ground_zone(z.pos, z.radius, z.progress, z.visual);
                }
                vfx.draw_ground_bursts();
                if let Some((atk_r, my_champ, q2_active)) = my_attack_range_opt {
                    let gy = active_map.height_at_world(focus_pos);
                    if q2_active {
                        draw_recast_range_circle(
                            focus_pos,
                            gy,
                            boba_sim::champions::mongo::Q2_RECAST_RANGE,
                        );
                    }
                    if attack_move_mode {
                        draw_attack_range_circle(focus_pos, gy, atk_r, true);
                    } else if show_attack_range {
                        draw_attack_range_circle(focus_pos, gy, atk_r, false);
                    }
                    if let Some(slot) = aiming_slot {
                        let shape = my_champ.spell_specs()[slot.index()].indicator;
                        draw_spell_indicator(focus_pos, gy, ground_cursor, shape);
                    }
                }
                // Sandbox-only turret danger range rings (never shown in real Online matches!)
                if is_local_mode {
                    for u in &scene.units {
                        if u.alive
                            && matches!(u.kind, UnitKind::Turret { .. })
                            && u.team != my_team_val
                            && u.pos.distance(focus_pos) <= 16.0
                        {
                            let targeting_me = scene
                                .lasers
                                .iter()
                                .any(|l| l.targeting_me && l.turret_pos.distance_squared(u.pos) < 0.25);
                            let col = if targeting_me {
                                Color::rgba(255, 62, 54, 195)
                            } else {
                                Color::rgba(232, 152, 68, 95)
                            };
                            let ty = active_map.height_at_world(u.pos) + 0.06;
                            let tr = boba_sim::world::TURRET_RANGE;
                            draw_ground_ring(u.pos, ty, tr - 0.14, tr, col);
                        }
                    }
                }
                for l in &scene.lasers {
                    draw_turret_laser(l.turret_pos, l.target_pos, l.targeting_me, l.heat, now);
                }
                for u in &scene.units {
                    if u.alive && u.marked && u.pos.distance_squared(cam_center) <= cull_r_sq {
                        let gy = active_map.height_at_world(u.pos);
                        draw_mark_indicator(u.pos, gy, now);
                    }
                }
                end_ground_overlay_batch();

                // Click marker & optional Sandbox F3 debug rings/waypoints
                if let Some(fx) = &click_fx {
                    let gy = active_map.height_at_world(fx.pos);
                    draw_move_click_indicator(
                        fx.pos,
                        gy,
                        fx.timer / fx.duration,
                        fx.is_attack,
                    );
                }
                if is_local_mode && debug_hud {
                    for u in &scene.units {
                        if !u.alive || u.kind.is_structure() || u.kind.is_minion() {
                            continue;
                        }
                        let gy = active_map.height_at_world(u.pos);
                        let is_hovered = hovered_net_id == Some(u.net_id);
                        draw_unit_ground_ring(
                            u.pos,
                            gy,
                            u.radius * if is_hovered { 1.12 } else { 1.0 },
                            ring_color_for(u.team, u.is_player, is_hovered),
                            u.is_player || is_hovered,
                        );
                    }
                    if let GameMode::Local {
                        world, player_id, ..
                    } = &*mode
                    {
                        if let Some(u) = world.units.get(*player_id) {
                            let wps = u.current_waypoints();
                            if !wps.is_empty() {
                                let mut prev = focus_pos;
                                for &wp in wps {
                                    unsafe {
                                        DrawLine3D(
                                            Vector3::new(prev.x, 0.25, prev.y),
                                            Vector3::new(wp.x, 0.25, wp.y),
                                            Color::rgb(245, 224, 66),
                                        );
                                    }
                                    prev = wp;
                                }
                            }
                        }
                    }
                }

                // 3. Unified Shadow Pass (PlanarStencil / SimpleDisc / Off) with 2D frustum culling
                match settings.shadows {
                    ShadowQuality::PlanarStencil => {
                        begin_flat_shadow_pass();
                        for u in &scene.units {
                            if !u.alive
                                || u.kind.is_structure()
                                || u.pos.distance_squared(cam_center) > cull_r_sq
                            {
                                continue;
                            }
                            let facing = visual_facing
                                .get(&u.net_id)
                                .copied()
                                .unwrap_or(u.raw_facing);
                            let gy = active_map.height_at_world(u.pos);
                            match u.kind {
                                UnitKind::Champion(champ) => {
                                    let scale = if champ == ChampionId::Rick {
                                        // Secret Easter Egg: subtle hat growth per R execution!
                                        1.0 + (u.rick_r_executes as f32 * 0.12).min(1.6)
                                    } else {
                                        (u.radius / champ.meta().radius).clamp(0.85, 1.85)
                                    };
                                    champ_meshes.draw_champion_shadow(
                                        champ,
                                        u.team,
                                        u.pos,
                                        gy,
                                        u.height,
                                        facing,
                                        u.anim_time,
                                        u.anim_state,
                                        scale,
                                        &world_shader,
                                        world_material,
                                    )
                                }
                                UnitKind::Dummy => champ_meshes.draw_dummy_shadow(
                                    u.pos,
                                    gy,
                                    u.height,
                                    facing,
                                    &world_shader,
                                    world_material,
                                ),
                                k if k.is_minion() => champ_meshes.draw_minion_shadow(
                                    k,
                                    u.team,
                                    u.pos,
                                    gy,
                                    u.height,
                                    facing,
                                    u.anim_time,
                                    u.anim_state,
                                    &world_shader,
                                    world_material,
                                ),
                                _ => {}
                            }
                        }
                        end_flat_shadow_pass();
                    }
                    ShadowQuality::SimpleDisc => {
                        for u in &scene.units {
                            if !u.alive
                                || u.kind.is_structure()
                                || u.pos.distance_squared(cam_center) > cull_r_sq
                            {
                                continue;
                            }
                            draw_simple_disc_shadow(
                                u.pos,
                                active_map.height_at_world(u.pos),
                                u.radius,
                            );
                        }
                    }
                    ShadowQuality::Off => {}
                }

                // 4. Unified Unit Body + Stencil Exterior Outline + Destroyed Turret Rubble + HUD Label Pass
                for u in &scene.units {
                    if !u.alive {
                        if matches!(u.kind, UnitKind::Turret { .. }) {
                            map_render.draw_turret_rubble(u.pos, &world_shader, world_material);
                        }
                        continue;
                    }
                    if !u.kind.is_structure() && u.pos.distance_squared(cam_center) > cull_r_sq {
                        continue;
                    }
                    let is_hovered = hovered_net_id == Some(u.net_id);
                    let facing = smooth_facing(&mut visual_facing, u.net_id, u.raw_facing, dt);
                    let gy = active_map.height_at_world(u.pos);
                    let outline_spec =
                        compute_outline_spec(is_hovered, u.is_attack_target, u.team == my_team_val);

                    match u.kind {
                        UnitKind::Champion(champ) => {
                            let scale = if champ == ChampionId::Rick {
                                1.0 + (u.rick_r_executes as f32 * 0.12).min(1.6)
                            } else {
                                (u.radius / champ.meta().radius).clamp(0.85, 1.85)
                            };
                            champ_meshes.draw_champion_body(
                                champ,
                                u.team,
                                u.pos,
                                gy,
                                u.height,
                                facing,
                                u.anim_time,
                                u.anim_state,
                                scale,
                                u.in_bush,
                                u.hit_flash,
                                u.status,
                                u.shield > 1.0,
                                outline_spec,
                                &world_shader,
                                world_material,
                            );
                            let meta = champ.meta();
                            scene.labels.push(UnitHudData {
                                net_id: u.net_id,
                                world_head: Vector3::new(
                                    u.pos.x,
                                    gy + u.height + 2.48 * meta.height_scale,
                                    u.pos.y,
                                ),
                                name: u.label_name.clone(),
                                hp: u.hp,
                                max_hp: u.max_hp,
                                shield: u.shield,
                                mana: u.mana,
                                max_mana: u.max_mana,
                                team: u.team,
                                is_player: u.is_player,
                                status: u.status,
                                primary_cc: u.primary_cc,
                                style: HealthBarStyle::Champion,
                            });
                        }
                        UnitKind::Dummy => {
                            champ_meshes.draw_dummy_body(
                                u.pos,
                                gy,
                                u.height,
                                facing,
                                u.hit_flash,
                                u.status,
                                outline_spec,
                                &world_shader,
                                world_material,
                            );
                            scene.labels.push(UnitHudData {
                                net_id: u.net_id,
                                world_head: Vector3::new(u.pos.x, gy + u.height + 2.35, u.pos.y),
                                name: u.label_name.clone(),
                                hp: u.hp,
                                max_hp: u.max_hp,
                                shield: u.shield,
                                mana: 0.0,
                                max_mana: 0.0,
                                team: u.team,
                                is_player: false,
                                status: u.status,
                                primary_cc: u.primary_cc,
                                style: HealthBarStyle::Champion,
                            });
                        }
                        k if k.is_minion() => {
                            champ_meshes.draw_minion_body(
                                k,
                                u.team,
                                u.pos,
                                gy,
                                u.height,
                                facing,
                                u.anim_time,
                                u.anim_state,
                                u.hit_flash,
                                u.status,
                                outline_spec,
                                &world_shader,
                                world_material,
                            );
                            let head_y = match k {
                                UnitKind::MinionSuper => 2.15,
                                UnitKind::MinionCannon => 1.55,
                                _ => 1.62,
                            };
                            scene.labels.push(UnitHudData {
                                net_id: u.net_id,
                                world_head: Vector3::new(u.pos.x, gy + u.height + head_y, u.pos.y),
                                name: String::new(),
                                hp: u.hp,
                                max_hp: u.max_hp,
                                shield: 0.0,
                                mana: 0.0,
                                max_mana: 0.0,
                                team: u.team,
                                is_player: false,
                                status: u.status,
                                primary_cc: None,
                                style: HealthBarStyle::Minion,
                            });
                        }
                        k if k.is_structure() => {
                            map_render.draw_structure(
                                k,
                                u.team,
                                u.pos,
                                u.hit_flash,
                                u.structure_invulnerable,
                                u.turret_heat,
                                if u.structure_invulnerable {
                                    None
                                } else {
                                    outline_spec
                                },
                                now,
                                &world_shader,
                                world_material,
                            );
                            let (_, head_y) = structure_label(k, loc);
                            scene.labels.push(UnitHudData {
                                net_id: u.net_id,
                                world_head: Vector3::new(u.pos.x, head_y, u.pos.y),
                                name: u.label_name.clone(),
                                hp: u.hp,
                                max_hp: u.max_hp,
                                shield: 0.0,
                                mana: 0.0,
                                max_mana: 0.0,
                                team: u.team,
                                is_player: false,
                                status: u.status,
                                primary_cc: None,
                                style: HealthBarStyle::Structure {
                                    invulnerable: u.structure_invulnerable,
                                    heat: u.turret_heat,
                                    reinforced: u.turret_reinforced,
                                },
                            });
                        }
                        _ => {}
                    }
                }

                // 4b. Jester W Wind-Up Chasing Toys & R 3D Standing Decoy Clones!
                for z in &scene.zones {
                    let gy = active_map.height_at_world(z.pos);
                    match z.visual {
                        boba_sim::ZoneVisual::JesterToy => {
                            proj_meshes.draw_jester_toy(
                                z.pos,
                                gy,
                                now,
                                &world_shader,
                                world_material,
                            );
                        }
                        boba_sim::ZoneVisual::JesterDecoy => {
                            champ_meshes.draw_champion_body(
                                ChampionId::Jester,
                                my_team_val,
                                z.pos,
                                gy,
                                0.0,
                                (now * 0.4).sin() * 0.15,
                                now,
                                AnimState::Idle,
                                1.0,
                                false,
                                false,
                                StatusFlags::default(),
                                false,
                                None,
                                &world_shader,
                                world_material,
                            );
                        }
                        _ => {}
                    }
                }

                // 5. Unified Projectile Pass (+ Catch-o Q Hook chain & retract animation!)
                let mut active_hooks = [(0u32, Vec2::ZERO, 0.0f32); 8];
                let mut active_hook_count = 0usize;
                for p in &scene.projs {
                    let gy = active_map.height_at_world(p.pos);
                    proj_meshes.draw(
                        p.visual,
                        p.pos,
                        gy,
                        p.facing,
                        now,
                        &world_shader,
                        world_material,
                    );
                    if p.visual == boba_sim::ProjectileVisual::RustHook
                        && active_hook_count < active_hooks.len()
                    {
                        active_hooks[active_hook_count] = (p.net_id, p.pos, p.facing);
                        active_hook_count += 1;
                    }
                    // Arcane stardust trails on Rick's projectiles (StormOrb AA/Q & RickUlt R)!
                    if matches!(
                        p.visual,
                        boba_sim::ProjectileVisual::StormOrb
                            | boba_sim::ProjectileVisual::RickUlt
                    ) && ((now * 30.0) as u32 != ((now - dt).max(0.0) * 30.0) as u32)
                    {
                        let is_r = p.visual == boba_sim::ProjectileVisual::RickUlt;
                        vfx.push_smoke_puff(
                            p.pos,
                            if is_r { 1.25 } else { 0.62 },
                            if is_r { 0.30 } else { 0.20 },
                            if is_r {
                                boba_sim::ZoneVisual::RuneCage
                            } else {
                                boba_sim::ZoneVisual::ArcaneDrop
                            },
                        );
                    }
                    // Gunpowder smoke trail puffs for Berso Q (PowderShell) & R (HeavyShell)!
                    if matches!(
                        p.visual,
                        boba_sim::ProjectileVisual::PowderShell
                            | boba_sim::ProjectileVisual::HeavyShell
                    ) && ((now * 28.0) as u32 != ((now - dt).max(0.0) * 28.0) as u32)
                    {
                        let is_r = p.visual == boba_sim::ProjectileVisual::HeavyShell;
                        vfx.push_smoke_puff(
                            p.pos,
                            if is_r { 1.45 } else { 0.95 },
                            if is_r { 0.36 } else { 0.26 },
                            boba_sim::ZoneVisual::SmokeCloud,
                        );
                        if is_r {
                            vfx.push_smoke_puff(
                                p.pos,
                                0.85,
                                0.16,
                                boba_sim::ZoneVisual::PowderBlast,
                            );
                        }
                    }
                }
                let mut catcho_arms = [(0u32, Vec2::ZERO, 0.0f32); 4];
                let mut catcho_arm_count = 0usize;
                for u in &scene.units {
                    if u.alive
                        && u.kind == UnitKind::Champion(ChampionId::Catcho)
                        && catcho_arm_count < catcho_arms.len()
                    {
                        let u_gy = active_map.height_at_world(u.pos);
                        let arm_2d = u.pos + Vec2::from_angle(u.raw_facing + 0.52) * 0.42;
                        catcho_arms[catcho_arm_count] = (u.net_id, arm_2d, u_gy + 1.05);
                        catcho_arm_count += 1;
                    }
                }
                vfx.sync_and_draw_hooks(
                    dt,
                    &active_hooks[..active_hook_count],
                    &catcho_arms[..catcho_arm_count],
                    &proj_meshes,
                    |pt| active_map.height_at_world(pt),
                    now,
                    &world_shader,
                    world_material,
                );
                // Parabolic lobbed smoke-canister grenade for Berso W (Dust Cloud)!
                let mut active_smokes = [(Vec2::ZERO, 0.0f32); 6];
                let mut active_smoke_count = 0usize;
                for z in &scene.zones {
                    if z.visual == boba_sim::ZoneVisual::SmokeCloud
                        && active_smoke_count < active_smokes.len()
                    {
                        active_smokes[active_smoke_count] = (z.pos, z.progress);
                        active_smoke_count += 1;
                    }
                }
                if active_smoke_count > 0 {
                    let mut berso_hands = [Vec2::ZERO; 4];
                    let mut berso_hand_count = 0usize;
                    for u in &scene.units {
                        if u.alive
                            && u.kind == UnitKind::Champion(ChampionId::Berso)
                            && berso_hand_count < berso_hands.len()
                        {
                            berso_hands[berso_hand_count] =
                                u.pos + Vec2::from_angle(u.raw_facing - 0.35) * 0.40;
                            berso_hand_count += 1;
                        }
                    }
                    vfx.sync_and_draw_canisters(
                        &active_smokes[..active_smoke_count],
                        &berso_hands[..berso_hand_count],
                        &proj_meshes,
                        |pt| active_map.height_at_world(pt),
                        now,
                        &world_shader,
                        world_material,
                    );
                } else {
                    vfx.sync_and_draw_canisters(
                        &[],
                        &[],
                        &proj_meshes,
                        |pt| active_map.height_at_world(pt),
                        now,
                        &world_shader,
                        world_material,
                    );
                }

                vfx.draw_confetti_3d();
                let mut rick_mouths = [(Vec3::ZERO, 0.0f32); 4];
                let mut rick_mouth_count = 0usize;
                for u in &scene.units {
                    if u.alive
                        && u.kind == UnitKind::Champion(ChampionId::Rick)
                        && rick_mouth_count < rick_mouths.len()
                    {
                        let gy = active_map.height_at_world(u.pos);
                        let f = u.raw_facing;
                        let m_pos = Vec3::new(
                            u.pos.x + f.cos() * 0.16,
                            gy + u.height + 1.80,
                            u.pos.y + f.sin() * 0.16,
                        );
                        rick_mouths[rick_mouth_count] = (m_pos, f);
                        rick_mouth_count += 1;
                    }
                }
                vfx.draw_rick_party_horns(&rick_mouths[..rick_mouth_count]);

                unsafe { EndMode3D() };

                if !cli.no_hud {
                for lbl in &scene.labels {
                    hud_state.draw_unit_healthbar(lbl, rl_cam, &fonts, loc, dt, ui_scale);
                }
                vfx.draw_floating_texts(rl_cam, &fonts, loc, ui_scale);

                draw_top_match_banner(&fonts, loc, blue_kills, red_kills, match_time_secs, ui_scale);

                // Target Frame (top-left) when a visible unit is selected
                if let Some(tid) = selected_target_net_id {
                    if let Some(tf) = build_target_frame(mode, tid, loc) {
                        if !debug_hud {
                            draw_target_frame(&fonts, &portraits_lib, &tf, ui_scale);
                        }
                    } else {
                        selected_target_net_id = None;
                    }
                }

                // Minimap + Team Portraits (bottom-right, click-through protected!)
                let (mm_units, mm_relics, portraits) = build_minimap_and_portraits(mode, cli.showcase);
                let mm_scale = unsafe { settings.effective_minimap_scale(GetScreenWidth(), GetScreenHeight()) };
                let mm_rect = minimap.rect(mm_scale, settings.minimap_left);
                // Bottom width taken by the minimap, so the combat bar can slide clear of it.
                let mm_reserved = if settings.minimap_left {
                    (mm_rect.0 + mm_rect.2, 0)
                } else {
                    (0, unsafe { GetScreenWidth() } - mm_rect.0)
                };
                let mm_inter = minimap.draw_and_interact(
                    &mm_units,
                    &mm_relics,
                    &vfx.active_pings,
                    camera.target,
                    camera.distance,
                    settings.minimap_right_click_move,
                    *paused || match_winner.is_some(),
                    mm_scale,
                    settings.minimap_left,
                );
                mouse_over_minimap_prev = mm_inter.hovered;
                if let Some(pan_pos) = mm_inter.pan_world {
                    camera.locked = false;
                    camera.target = pan_pos;
                }
                if let Some(mv_pos) = mm_inter.move_world {
                    match mode {
                        GameMode::Local {
                            world, player_id, ..
                        } => {
                            world.order_move(*player_id, mv_pos);
                        }
                        GameMode::Online { net, .. } => {
                            net.send_command(PlayerCommand::MoveTo(mv_pos), &shared_map);
                        }
                    }
                    click_fx = Some(ClickIndicator {
                        pos: mv_pos,
                        timer: 0.0,
                        duration: 0.36,
                        is_attack: false,
                    });
                }
                draw_team_portraits(&fonts, &portraits_lib, &portraits, mm_rect.1, settings.minimap_left, ui_scale);

                let death_recap_owned = match mode {
                    GameMode::Local {
                        world, player_id, ..
                    } => world.units[*player_id].last_death_recap.clone(),
                    GameMode::Online { net, .. } => net.last_death_recap.clone(),
                };
                mouse_over_hud_prev = draw_combat_hud(
                    &fonts,
                    loc,
                    &portraits_lib,
                    &player_hud,
                    camera.locked,
                    debug_hud,
                    dt,
                    focus_pos,
                    map_render.total_triangles,
                    matches!(mode, GameMode::Online { .. }),
                    &settings.keys,
                    death_recap_owned.as_ref(),
                    &mut recap_expanded,
                    ui_scale,
                    mm_reserved,
                );
                }

                // Team surrender vote panel (online)
                if let GameMode::Online { net, .. } = mode
                    && let Some((info, at)) = net.surrender
                    && match_winner.is_none()
                {
                    let (vote, hovered) =
                        draw_surrender_panel(&fonts, loc, &info, at.elapsed().as_secs_f32(), ui_scale);
                    mouse_over_hud_prev |= hovered && !*paused;
                    if let Some(yes) = vote.filter(|_| !*paused) {
                        net.send_command(PlayerCommand::SurrenderVote(yes), &shared_map);
                    }
                }

                // 4-Way Radial Ping Wheel overlay
                if let Some((wheel_center, _, _)) = ping_wheel {
                    let sel = pick_ping_wheel_selection(wheel_center, mouse_pos, ui_scale);
                    draw_ping_wheel(&fonts, loc, wheel_center, sel, ui_scale);
                }

                // Hold TAB for 3v3 Scoreboard
                if unsafe { IsKeyDown(KEY_TAB) } && !*paused && match_winner.is_none() {
                    let rows = build_scoreboard_rows(mode, loc);
                    draw_scoreboard(&fonts, loc, &rows, ui_scale);
                }

                if let Some(winner) = match_winner {
                    if draw_match_outcome(&fonts, loc, winner, my_team_val, blue_kills, red_kills, ui_scale)
                    {
                        next_screen = Some(AppScreen::MainMenu);
                    }
                } else if *paused {
                    if pause_settings_open {
                        match draw_settings_modal(&fonts, &mut settings, &mut settings_ui, ui_scale) {
                            SettingsAction::Open => {}
                            SettingsAction::Changed => {
                                audio.apply_settings(&settings);
                            }
                            SettingsAction::TestMumble => {
                                audio.apply_settings(&settings);
                                audio.preview_mumble();
                            }
                            SettingsAction::TestSfx => {
                                audio.apply_settings(&settings);
                                audio.preview_sfx();
                            }
                            SettingsAction::Closed => {
                                audio.apply_settings(&settings);
                                audio.play_ui(SfxId::UiClick);
                                pause_settings_open = false;
                            }
                        }
                    } else if leave_confirm_open {
                        let online = matches!(mode, GameMode::Online { .. });
                        match draw_leave_confirm(&fonts, loc, online, ui_scale) {
                            ConfirmAction::None => {}
                            ConfirmAction::Cancel => leave_confirm_open = false,
                            ConfirmAction::Confirm => next_screen = Some(AppScreen::MainMenu),
                        }
                    } else if champ_picker_open {
                        if let GameMode::Online { net, .. } = mode {
                            // Server is authoritative; this only greys out the cards.
                            let me = net.player_net_id.and_then(|id| {
                                net.latest_snapshot()?.units.iter().find(|u| u.net_id == id)
                            });
                            let current = me.and_then(|u| match u.kind { UnitKind::Champion(c) => Some(c), _ => None });
                            let can_swap = me.is_some_and(|u| {
                                !u.alive() || shared_map.on_own_fountain(net.player_team, u.pos())
                            });
                            match draw_champion_picker(&fonts, loc, current, can_swap, ui_scale) {
                                PickerAction::None => {}
                                PickerAction::Back => champ_picker_open = false,
                                PickerAction::Pick(champ) => {
                                    net.send_command(PlayerCommand::SelectChampion(champ), &shared_map);
                                    champ_picker_open = false;
                                    *paused = false;
                                }
                            }
                        } else {
                            champ_picker_open = false;
                        }
                    } else {
                        let (team_swap, champ_swap, online) = match mode {
                            GameMode::Online { net, .. } => (net.options.allow_team_swap, net.options.allow_champion_swap, true),
                            _ => (false, false, false),
                        };
                        match draw_pause_menu(&fonts, loc, ui_scale, team_swap, champ_swap, online && match_winner.is_none()) {
                            PauseAction::None => {}
                            PauseAction::Resume => {
                                *paused = false;
                                pause_settings_open = false;
                            }
                            PauseAction::OpenSettings => {
                                pause_settings_open = true;
                            }
                            PauseAction::MainMenu => leave_confirm_open = true,
                            PauseAction::ChangeChampion => champ_picker_open = true,
                            PauseAction::Surrender => {
                                if let GameMode::Online { net, .. } = mode {
                                    net.send_command(PlayerCommand::SurrenderVote(true), &shared_map);
                                }
                                *paused = false;
                            }
                            PauseAction::SwitchTeam => {
                                if let GameMode::Online { net, .. } = mode {
                                    net.send_command(PlayerCommand::SwitchTeam, &shared_map);
                                }
                                *paused = false;
                            }
                        }
                    }
                }

                if should_draw_custom_cursor() {
                    draw_custom_cursor(
                        unsafe { GetMousePosition() },
                        if match_winner.is_some() || *paused {
                            CursorKind::Default
                        } else {
                            cursor_kind
                        },
                        tco_active && !*paused && match_winner.is_none(),
                        ui_scale,
                        settings.cursor_scale_pct,
                    );
                }

                unsafe { EndDrawing() };
            }
        }

        // Clean ownership transition from Lobby -> InGame when MatchStarted arrived!
        if matches!(&screen, AppScreen::Lobby { net, .. } if net.in_match) && next_screen.is_none()
        {
            let old = std::mem::replace(&mut screen, AppScreen::MainMenu);
            if let AppScreen::Lobby { net, hosted_server } = old {
                let spawn = match net.player_team {
                    Team::Red => shared_map.red_spawns[0],
                    _ => shared_map.blue_spawns[0],
                };
                camera = MobaCamera::new(spawn);
                vfx = CombatVfx::new();
                visual_facing.clear();
                audio.reset_match_state();
                audio.play_ui(SfxId::MatchStart);
                screen = AppScreen::InGame {
                    mode: GameMode::Online {
                        net,
                        anim_time: 0.0,
                    },
                    _hosted_server: hosted_server,
                    paused: false,
                };
            }
        }

        if let Some(ns) = next_screen {
            screen = ns;
            audio.reset_match_state();
            aiming_slot = None;
            attack_move_mode = false;
            rmb_drag_mode = RmbDragMode::None;
            pause_settings_open = false;
            champ_picker_open = false;
            leave_confirm_open = false;
            ping_wheel = None;
            selected_target_net_id = None;
            tco_toggled = false;
            visual_facing.clear();
        }

        if let Some(ref path) = cli.screenshot {
            if frame_counter >= 4 {
                if let Ok(cs) = CString::new(path.as_str()) {
                    unsafe { TakeScreenshot(cs.as_ptr()) };
                }
                break;
            }
        }
    }

    unsafe { ShowCursor() };
    drop(screen);
    unsafe {
        // Restore default texture before UnloadMaterial so FogOfWarRenderer drops its own texture cleanly
        (*world_material.maps).texture = default_albedo_tex;
    }
    drop(portraits_lib);
    drop(minimap);
    drop(fog_renderer);
    drop(fonts);
    drop(proj_meshes);
    drop(champ_meshes);
    drop(map_render);
    unsafe {
        world_material.shader.id = 0;
        world_material.shader.locs = std::ptr::null_mut();
        UnloadMaterial(world_material);
    }
    drop(world_shader);

    unsafe { CloseWindow() };
}

fn structure_label(kind: UnitKind, loc: &Locale) -> (&'static str, f32) {
    let head_y = match kind {
        UnitKind::Turret { .. } => 5.55,
        UnitKind::Inhibitor => 3.15,
        UnitKind::Nexus => 6.05,
        _ => 4.0,
    };
    (loc.structure_name(kind), head_y)
}

fn format_unit_label(player_name: &str, champ_name: &str, mode: NameDisplayMode) -> String {
    match mode {
        NameDisplayMode::ChampionName => champ_name.to_string(),
        NameDisplayMode::PlayerName => player_name.to_string(),
        NameDisplayMode::Both => {
            if player_name == champ_name {
                champ_name.to_string()
            } else {
                format!("{player_name} ({champ_name})")
            }
        }
    }
}

fn build_minimap_and_portraits(
    mode: &GameMode,
    showcase: bool,
) -> (Vec<MinimapUnit>, Vec<(Vec2, bool)>, Vec<TeamPortraitData>) {
    let mut mm_units = Vec::with_capacity(64);
    let mut mm_relics = Vec::with_capacity(4);
    let mut portraits = Vec::with_capacity(4);

    match mode {
        GameMode::Local {
            world, player_id, ..
        } => {
            let my_team = world.units[*player_id].team;
            let fog_active = !showcase;
            for r in &world.relics {
                mm_relics.push((r.pos, r.available()));
            }
            for (id, u) in &world.units {
                if u.alive
                    && (!fog_active || world.vision.is_unit_visible_to(&world.map, my_team, u))
                {
                    mm_units.push(MinimapUnit {
                        pos: u.pos,
                        team: u.team,
                        kind: u.kind,
                        is_player: id == *player_id,
                        invulnerable: u.structure_invulnerable,
                    });
                }
                if id != *player_id && u.team == my_team {
                    if let UnitKind::Champion(c) = u.kind {
                        portraits.push(TeamPortraitData {
                            name: c.meta().name.to_string(),
                            champ: c,
                            hp: u.hp,
                            max_hp: u.max_hp(),
                            mana: u.mana,
                            max_mana: u.max_mana(),
                            alive: u.alive,
                            respawn_timer: u.respawn_timer,
                            ult_cd: u.spells.slots[3].cooldown,
                        });
                    }
                }
            }
        }
        GameMode::Online { net, .. } => {
            if let Some(snap) = net.render_snapshot() {
                for r in &snap.relics {
                    mm_relics.push((r.pos(), r.available));
                }
                for u in &snap.units {
                    if u.alive() {
                        let (pos, _, _) = net.sample_unit(u);
                        mm_units.push(MinimapUnit {
                            pos,
                            team: u.team,
                            kind: u.kind,
                            is_player: net.player_net_id == Some(u.net_id),
                            invulnerable: u.structure_invulnerable(),
                        });
                    }
                    if net.player_net_id != Some(u.net_id) && u.team == net.player_team {
                        if let UnitKind::Champion(c) = u.kind {
                            portraits.push(TeamPortraitData {
                                name: net.display_name_for(u.net_id, c.meta().name),
                                champ: c,
                                hp: u.hp(),
                                max_hp: u.max_hp(),
                                mana: u.mana(),
                                max_mana: u.max_mana(),
                                alive: u.alive(),
                                respawn_timer: u.respawn_timer(),
                                ult_cd: u.ult_cd(),
                            });
                        }
                    }
                }
            }
        }
    }

    (mm_units, mm_relics, portraits)
}

fn build_target_frame(mode: &GameMode, target_net_id: u32, loc: &Locale) -> Option<TargetFrameData> {
    match mode {
        GameMode::Local {
            world, player_id, ..
        } => {
            let uid = world.find_by_net_id(target_net_id)?;
            let u = world.units.get(uid)?;
            let my_team = world.units[*player_id].team;
            if !u.alive || !world.vision.is_unit_visible_to(&world.map, my_team, u) {
                return None;
            }
            let name = match u.kind {
                UnitKind::Champion(c) => c.meta().name.to_string(),
                UnitKind::Dummy => loc.hud_target_frame_dummy.to_string(),
                k if k.is_minion() => loc.hud_target_frame_minion.to_string(),
                k if k.is_structure() => loc.structure_name(k).to_string(),
                _ => loc.hud_target_frame_minion.to_string(),
            };
            Some(TargetFrameData {
                name,
                kind: u.kind,
                team: u.team,
                hp: u.hp,
                max_hp: u.max_hp(),
                shield: u.shields.total(),
                mana: u.mana,
                max_mana: u.max_mana(),
                ad: u.stats.ad,
                ap: u.stats.ap,
                armor: u.stats.armor,
                mr: u.stats.mr,
                move_speed: u.stats.move_speed,
            })
        }
        GameMode::Online { net, .. } => {
            let snap = net.latest_snapshot()?;
            let u = snap.units.iter().find(|u| u.net_id == target_net_id && u.alive())?;
            let name = match u.kind {
                UnitKind::Champion(c) => net.display_name_for(u.net_id, c.meta().name),
                UnitKind::Dummy => loc.hud_target_frame_dummy.to_string(),
                k if k.is_minion() => loc.hud_target_frame_minion.to_string(),
                k if k.is_structure() => loc.structure_name(k).to_string(),
                _ => loc.hud_target_frame_minion.to_string(),
            };
            Some(TargetFrameData {
                name,
                kind: u.kind,
                team: u.team,
                hp: u.hp(),
                max_hp: u.max_hp(),
                shield: u.shield(),
                mana: u.mana(),
                max_mana: u.max_mana(),
                ad: u.ad(),
                ap: u.ap(),
                armor: u.armor(),
                mr: u.mr(),
                move_speed: u.move_speed(),
            })
        }
    }
}

fn draw_decorative_structures(
    map_render: &MapRenderData,
    map: &GameMap,
    time: f32,
    shader: &WorldShader,
    mat: ffi::Material,
) {
    for st in &map.structures {
        match st.kind {
            StructureType::HealthRelic => {
                map_render.draw_relic_flame(st.pos, time, shader, mat);
            }
            StructureType::OuterTurret => {
                map_render.draw_structure(
                    UnitKind::Turret {
                        is_nexus_turret: false,
                    },
                    st.team,
                    st.pos,
                    false,
                    false,
                    0,
                    None,
                    time,
                    shader,
                    mat,
                );
            }
            StructureType::NexusTurret => {
                map_render.draw_structure(
                    UnitKind::Turret {
                        is_nexus_turret: true,
                    },
                    st.team,
                    st.pos,
                    false,
                    false,
                    0,
                    None,
                    time,
                    shader,
                    mat,
                );
            }
            StructureType::Inhibitor => {
                map_render.draw_structure(
                    UnitKind::Inhibitor,
                    st.team,
                    st.pos,
                    false,
                    false,
                    0,
                    None,
                    time,
                    shader,
                    mat,
                );
            }
            StructureType::Nexus => {
                map_render.draw_structure(
                    UnitKind::Nexus,
                    st.team,
                    st.pos,
                    false,
                    false,
                    0,
                    None,
                    time,
                    shader,
                    mat,
                );
            }
        }
    }
}

/// Whether the pointer is currently captured by the window (see `sync_mouse_lock`).
static MOUSE_LOCKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn mouse_locked() -> bool {
    MOUSE_LOCKED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Locks the mouse to the window while `want` holds. Uses GLFW's captured
/// ("disabled") cursor, the only kind of confinement every platform supports
/// (Wayland cannot confine a free cursor). The OS cursor is hidden anyway, the
/// game draws its own; while captured the virtual position is clamped to the
/// window each frame, so the cursor stops at the edges and edge-panning works.
fn sync_mouse_lock(want: bool) {
    unsafe {
        let pos = GetMousePosition();
        if want != mouse_locked() {
            // raylib recenters the pointer on both calls; keep it where it was.
            if want {
                DisableCursor();
            } else {
                EnableCursor();
                HideCursor();
            }
            SetMousePosition(pos.x as i32, pos.y as i32);
            MOUSE_LOCKED.store(want, std::sync::atomic::Ordering::Relaxed);
        }
        if want {
            let max_x = (GetScreenWidth() - 1).max(0) as f32;
            let max_y = (GetScreenHeight() - 1).max(0) as f32;
            let p = GetMousePosition();
            let (cx, cy) = (p.x.clamp(0.0, max_x), p.y.clamp(0.0, max_y));
            if cx != p.x || cy != p.y {
                SetMousePosition(cx as i32, cy as i32);
            }
        }
    }
}

/// Returns true whenever the custom cursor should be rendered:
/// does NOT wait for GLFW's initial mouse-enter callback, so the cursor is immediately
/// visible on fresh launch AND right after toggling F11/Borderless Fullscreen!
#[inline]
fn should_draw_custom_cursor() -> bool {
    unsafe {
        if mouse_locked() || IsCursorOnScreen() {
            return true;
        }
        if !IsWindowFocused() {
            return false;
        }
        let m = GetMousePosition();
        let sw = GetScreenWidth() as f32;
        let sh = GetScreenHeight() as f32;
        m.x >= 0.0 && m.y >= 0.0 && m.x <= sw && m.y <= sh
    }
}

/// Crisp LoL-style circular attack range indicator around the player (`X` = sky-blue, `A` = red).
#[inline]
fn draw_attack_range_circle(center: Vec2, ground_y: f32, radius: f32, is_attack_move: bool) {
    let (fill, rim) = if is_attack_move {
        (Color::rgba(245, 76, 68, 36), Color::rgba(255, 92, 82, 230))
    } else {
        (Color::rgba(110, 196, 255, 36), Color::rgba(154, 226, 255, 235))
    };
    draw_ground_disc(center, ground_y + 0.068, radius, fill);
    draw_ground_ring(center, ground_y + 0.074, (radius - 0.13).max(0.05), radius, rim);
}

/// Ultra-subtle translucent range circle for active recast dashes (e.g. Mongo Q2 Resonating Strike).
#[inline]
fn draw_recast_range_circle(center: Vec2, ground_y: f32, radius: f32) {
    draw_ground_disc(center, ground_y + 0.058, radius, Color::rgba(255, 226, 138, 12));
    draw_ground_ring(
        center,
        ground_y + 0.062,
        (radius - 0.11).max(0.05),
        radius,
        Color::rgba(255, 224, 128, 92),
    );
}

#[inline]
fn safe_lerp_pos(prev: Option<Vec2>, curr: Vec2, alpha: f32) -> Vec2 {
    match prev {
        // Never interpolate across respawns or long teleports (> 5m in a single tick)
        Some(p0) if p0.distance_squared(curr) <= 25.0 => p0.lerp(curr, alpha),
        _ => curr,
    }
}

/// Purely visual 35 ms exponential shortest-angle rotation smoothing:
/// zero gameplay turn-rate delay (sim stays instant 0ms), silky LoL-style visual turn!
#[inline]
fn smooth_facing(map: &mut HashMap<u32, f32>, net_id: u32, target: f32, dt: f32) -> f32 {
    let entry = map.entry(net_id).or_insert(target);
    let mut diff = (target - *entry).rem_euclid(std::f32::consts::TAU);
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    let t = 1.0 - (-dt * 28.0).exp();
    *entry += diff * t;
    *entry
}

fn compute_outline_spec(
    is_hovered: bool,
    is_attack_target: bool,
    is_ally: bool,
) -> Option<([f32; 4], f32)> {
    if is_hovered {
        let col = if is_ally {
            [0.36, 0.80, 1.0, 1.0]
        } else {
            [0.96, 0.24, 0.20, 1.0]
        };
        Some((col, 0.046))
    } else if is_attack_target {
        Some(([0.94, 0.40, 0.22, 1.0], 0.032))
    } else {
        None
    }
}

fn match_banner_stats(mode: &GameMode) -> (u16, u16, f32) {
    match mode {
        GameMode::Local {
            world, match_time, ..
        } => {
            let mut b = 0u16;
            let mut r = 0u16;
            for u in world.units.values() {
                match u.team {
                    Team::Blue => b = b.saturating_add(u.kills),
                    Team::Red => r = r.saturating_add(u.kills),
                    Team::Neutral => {}
                }
            }
            (b, r, *match_time)
        }
        GameMode::Online { net, .. } => net
            .latest_snapshot()
            .map_or((0, 0, 0.0), |s| (s.blue_kills, s.red_kills, s.match_time_secs)),
    }
}

fn build_scoreboard_rows(mode: &GameMode, loc: &Locale) -> Vec<ScoreboardRow> {
    match mode {
        GameMode::Local {
            world, player_id, ..
        } => world
            .units
            .iter()
            .filter_map(|(id, u)| {
                let UnitKind::Champion(c) = u.kind else {
                    return None;
                };
                Some(ScoreboardRow {
                    name: if id == *player_id {
                        format!("{} {}", c.meta().name, loc.lobby_you_tag)
                    } else {
                        format!("{} (AI)", c.meta().name)
                    },
                    champ_name: c.meta().name,
                    team: u.team,
                    kills: u.kills,
                    deaths: u.deaths,
                    alive: u.alive,
                    respawn_timer: u.respawn_timer,
                    hp_ratio: (u.hp / u.max_hp().max(1.0)).clamp(0.0, 1.0),
                    is_me: id == *player_id,
                })
            })
            .collect(),
        GameMode::Online { net, .. } => net
            .latest_snapshot()
            .map(|s| build_online_scoreboard(&net.roster, &s.units, net.player_net_id))
            .unwrap_or_default(),
    }
}

fn is_instant_self_spell(mode: &GameMode, slot: SpellSlot) -> bool {
    let champ = match mode {
        GameMode::Local {
            world, player_id, ..
        } => match world
            .units
            .get(*player_id)
            .map(|u| (u.kind, u.spells.slots[slot.index()].recast_timer))
        {
            Some((UnitKind::Champion(c), recast)) => {
                if recast > 0.0 {
                    return true;
                }
                c
            }
            _ => return false,
        },
        GameMode::Online { net, .. } => {
            if let Some(snap) = net.latest_snapshot() {
                if snap.my_state.recasts[slot.index()] > 0.0 {
                    return true;
                }
                if let Some(pid) = net.player_net_id {
                    if let Some(me) = snap.units.iter().find(|u| u.net_id == pid) {
                        if let UnitKind::Champion(c) = me.kind {
                            c
                        } else {
                            return false;
                        }
                    } else {
                        return false;
                    }
                } else {
                    return false;
                }
            } else {
                return false;
            }
        }
    };

    let spec = &champ.spell_specs()[slot.index()];
    matches!(
        spec.indicator,
        boba_sim::IndicatorShape::None | boba_sim::IndicatorShape::SelfCircle { .. }
    )
}

fn ray_capsule_hit(ro: Vec3, rd: Vec3, pos: Vec2, y0: f32, y1: f32, hit_r: f32) -> Option<f32> {
    let a = Vec3::new(pos.x, y0, pos.y);
    let u = Vec3::new(0.0, y1 - y0, 0.0);
    let w = ro - a;

    let a_dot = rd.dot(rd);
    let b_dot = rd.dot(u);
    let c_dot = u.dot(u);
    let d_dot = rd.dot(w);
    let e_dot = u.dot(w);
    let denom = a_dot * c_dot - b_dot * b_dot;

    let (t_ray, s_seg) = if denom.abs() < 1e-6 {
        (0.0_f32, (e_dot / c_dot.max(1e-6)).clamp(0.0, 1.0))
    } else {
        let mut s = (a_dot * e_dot - b_dot * d_dot) / denom;
        s = s.clamp(0.0, 1.0);
        let t = (b_dot * s - d_dot) / a_dot;
        if t < 0.0 {
            let s2 = (e_dot / c_dot.max(1e-6)).clamp(0.0, 1.0);
            (0.0, s2)
        } else {
            (t, s)
        }
    };

    let p_ray = ro + rd * t_ray;
    let p_seg = a + u * s_seg;
    if p_ray.distance_squared(p_seg) <= hit_r * hit_r && t_ray > 0.0 {
        Some(t_ray)
    } else {
        None
    }
}

/// Returns true if the cursor ray hits the player's own champion capsule (enables aiming self-shields!).
fn is_cursor_over_self(mode: &GameMode, cam: Camera3D) -> bool {
    let mouse = unsafe { GetMousePosition() };
    let ray = unsafe { GetScreenToWorldRay(mouse, cam) };
    let ro = Vec3::new(ray.position.x, ray.position.y, ray.position.z);
    let rd = Vec3::new(ray.direction.x, ray.direction.y, ray.direction.z).normalize_or_zero();

    let self_info = match mode {
        GameMode::Local {
            world, player_id, ..
        } => world
            .units
            .get(*player_id)
            .filter(|u| u.alive)
            .map(|u| (u.pos, u.radius, u.height)),
        GameMode::Online { net, .. } => net.player_net_id.and_then(|pid| {
            net.render_snapshot().and_then(|snap| {
                snap.units.iter().find(|u| u.net_id == pid && u.alive()).map(|u| {
                    let (pos, h, _) = net.sample_unit(u);
                    (pos, u.radius(), h)
                })
            })
        }),
    };

    if let Some((pos, radius, height)) = self_info {
        let hit_r = (radius * 1.42).max(0.88);
        ray_capsule_hit(ro, rd, pos, height + 0.25, height + 2.15, hit_r).is_some()
    } else {
        false
    }
}

fn pick_hovered_unit(mode: &GameMode, cam: Camera3D, tco_active: bool) -> Option<u32> {
    let mouse = unsafe { GetMousePosition() };
    let ray = unsafe { GetScreenToWorldRay(mouse, cam) };
    let ro = Vec3::new(ray.position.x, ray.position.y, ray.position.z);
    let rd = Vec3::new(ray.direction.x, ray.direction.y, ray.direction.z).normalize_or_zero();

    let mut best: Option<(u32, bool, f32)> = None;
    let mut test_unit =
        |net_id: u32, is_enemy: bool, kind: UnitKind, pos: Vec2, radius: f32, height: f32| {
            // Target Champions Only ignores minions and structures cleanly!
            if tco_active && !(kind.is_champion() || kind == UnitKind::Dummy) {
                return;
            }
            let (y0, y1, hit_r) = if kind.is_structure() {
                (0.2, 4.8, (radius * 1.15).max(1.55))
            } else if kind.is_minion() {
                (height + 0.15, height + 1.35, (radius * 1.55).max(0.68))
            } else {
                (height + 0.25, height + 2.15, (radius * 1.42).max(0.88))
            };
            if let Some(t) = ray_capsule_hit(ro, rd, pos, y0, y1, hit_r) {
                let better = match best {
                    None => true,
                    Some((_, best_enemy, best_t)) => {
                        (is_enemy && !best_enemy) || (is_enemy == best_enemy && t < best_t)
                    }
                };
                if better {
                    best = Some((net_id, is_enemy, t));
                }
            }
        };

    match mode {
        GameMode::Local {
            world, player_id, ..
        } => {
            let my_team = world.units[*player_id].team;
            for (id, u) in &world.units {
                if !u.alive
                    || id == *player_id
                    || u.structure_invulnerable
                    || !world.vision.is_unit_visible_to(&world.map, my_team, u)
                {
                    continue;
                }
                test_unit(u.net_id, u.team != my_team, u.kind, u.pos, u.radius, u.height);
            }
        }
        GameMode::Online { net, .. } => {
            if let Some(snap) = net.render_snapshot() {
                for u in &snap.units {
                    if !u.alive()
                        || net.player_net_id == Some(u.net_id)
                        || u.structure_invulnerable()
                    {
                        continue;
                    }
                    let (pos, h, _) = net.sample_unit(u);
                    test_unit(u.net_id, u.team != net.player_team, u.kind, pos, u.radius(), h);
                }
            }
        }
    }

    best.map(|(id, _, _)| id)
}

fn resolve_cursor_kind(
    mode: &GameMode,
    hovered_net_id: Option<u32>,
    attack_move_mode: bool,
) -> CursorKind {
    if attack_move_mode {
        return CursorKind::AttackMoveReticle;
    }
    if let Some(hid) = hovered_net_id {
        let is_ally = match mode {
            GameMode::Local {
                world, player_id, ..
            } => {
                let my_team = world.units[*player_id].team;
                world
                    .find_by_net_id(hid)
                    .is_some_and(|uid| world.units[uid].team == my_team)
            }
            GameMode::Online { net, .. } => net.latest_snapshot().is_some_and(|s| {
                s.units
                    .iter()
                    .find(|u| u.net_id == hid)
                    .is_some_and(|u| u.team == net.player_team)
            }),
        };
        if is_ally {
            CursorKind::AllyShield
        } else {
            CursorKind::AttackSword
        }
    } else {
        CursorKind::Default
    }
}

fn build_player_hud(
    mode: &GameMode,
    attack_move_mode: bool,
    tco_active: bool,
) -> PlayerHudSnapshot {
    match mode {
        GameMode::Local {
            world, player_id, ..
        } => {
            let u = &world.units[*player_id];
            let champ = match u.kind {
                UnitKind::Champion(c) => c,
                _ => ChampionId::Mongo,
            };
            PlayerHudSnapshot {
                champ,
                hp: u.hp,
                max_hp: u.max_hp(),
                shield: u.shields.total(),
                mana: u.mana,
                max_mana: u.max_mana(),
                ad: u.stats.ad,
                ap: u.stats.ap,
                armor: u.stats.armor,
                mr: u.stats.mr,
                attack_speed: u.stats.attack_speed,
                move_speed: u.stats.move_speed,
                cooldowns: [
                    u.spells.slots[0].cooldown,
                    u.spells.slots[1].cooldown,
                    u.spells.slots[2].cooldown,
                    u.spells.slots[3].cooldown,
                ],
                max_cooldowns: [
                    u.spells.slots[0].max_cooldown,
                    u.spells.slots[1].max_cooldown,
                    u.spells.slots[2].max_cooldown,
                    u.spells.slots[3].max_cooldown,
                ],
                recasts: [
                    u.spells.slots[0].recast_timer,
                    u.spells.slots[1].recast_timer,
                    u.spells.slots[2].recast_timer,
                    u.spells.slots[3].recast_timer,
                ],
                buffered_slot: u.buffered_input.map(|b| b.slot),
                cast_progress: u
                    .cast_state
                    .map(|c| (1.0 - c.remaining / c.duration.max(0.01)).clamp(0.0, 1.0))
                    .unwrap_or(0.0),
                passive_stacks: u.spells.passive_stacks,
                passive_cd: u.spells.passive_cd,
                in_bush: u.in_bush,
                alive: u.alive,
                respawn_timer: u.respawn_timer,
                kills: u.kills,
                deaths: u.deaths,
                attack_move_mode,
                tco_active,
                sparring_ai: world.sparring_ai,
                ping_ms: None,
            }
        }
        GameMode::Online { net, .. } => {
            if let (Some(pid), Some(snap)) = (net.player_net_id, net.latest_snapshot()) {
                if let Some(u) = snap.units.iter().find(|u| u.net_id == pid) {
                    let champ = match u.kind {
                        UnitKind::Champion(c) => c,
                        _ => ChampionId::Mongo,
                    };
                    let ms = snap.my_state;
                    return PlayerHudSnapshot {
                        champ,
                        hp: u.hp(),
                        max_hp: u.max_hp(),
                        shield: u.shield(),
                        mana: u.mana(),
                        max_mana: u.max_mana(),
                        ad: ms.ad,
                        ap: ms.ap,
                        armor: ms.armor,
                        mr: ms.mr,
                        attack_speed: ms.attack_speed,
                        move_speed: ms.move_speed,
                        cooldowns: ms.cooldowns,
                        max_cooldowns: ms.max_cooldowns,
                        recasts: ms.recasts,
                        buffered_slot: ms.buffered_slot,
                        cast_progress: ms.cast_progress,
                        passive_stacks: ms.passive_stacks,
                        passive_cd: ms.passive_cd,
                        in_bush: u.in_bush,
                        alive: u.alive(),
                        respawn_timer: u.respawn_timer(),
                        kills: ms.kills,
                        deaths: ms.deaths,
                        attack_move_mode,
                        tco_active,
                        sparring_ai: false,
                        ping_ms: Some(net.ping_ms),
                    };
                }
            }
            let meta = ChampionId::Mongo.meta();
            PlayerHudSnapshot {
                champ: ChampionId::Mongo,
                hp: meta.base_hp(),
                max_hp: meta.base_hp(),
                shield: 0.0,
                mana: meta.base_mana(),
                max_mana: meta.base_mana(),
                ad: meta.base_stats.ad,
                ap: meta.base_stats.ap,
                armor: meta.base_stats.armor,
                mr: meta.base_stats.mr,
                attack_speed: meta.base_stats.attack_speed,
                move_speed: meta.base_move_speed(),
                cooldowns: [0.0; 4],
                max_cooldowns: [1.0; 4],
                recasts: [0.0; 4],
                buffered_slot: None,
                cast_progress: 0.0,
                passive_stacks: 0,
                passive_cd: 0.0,
                in_bush: 0,
                alive: true,
                respawn_timer: 0.0,
                kills: 0,
                deaths: 0,
                attack_move_mode,
                tco_active,
                sparring_ai: false,
                ping_ms: Some(net.ping_ms),
            }
        }
    }
}

fn ring_color_for(team: Team, is_player: bool, is_hovered: bool) -> Color {
    if is_hovered {
        return match team {
            Team::Blue => Color::rgba(112, 226, 255, 245),
            Team::Red => Color::rgba(255, 88, 76, 250),
            Team::Neutral => Color::rgba(255, 224, 96, 250),
        };
    }
    if is_player {
        Color::rgba(242, 224, 68, 225)
    } else {
        match team {
            Team::Blue => Color::rgba(74, 156, 232, 185),
            Team::Red => Color::rgba(220, 62, 52, 185),
            Team::Neutral => Color::rgba(222, 196, 86, 175),
        }
    }
}

fn check_champion_hotkey() -> Option<ChampionId> {
    const KEYS: [(i32, ChampionId); 10] = [
        (KEY_ONE, ChampionId::Mongo),
        (KEY_TWO, ChampionId::Walldo),
        (KEY_THREE, ChampionId::Catcho),
        (KEY_FOUR, ChampionId::Kitena),
        (KEY_FIVE, ChampionId::Berso),
        (KEY_SIX, ChampionId::Pyra),
        (KEY_SEVEN, ChampionId::Rick),
        (KEY_EIGHT, ChampionId::Jester),
        (KEY_NINE, ChampionId::Sorora),
        (KEY_ZERO, ChampionId::Pathovic),
    ];
    for (k, champ) in KEYS {
        if unsafe { IsKeyPressed(k) } {
            return Some(champ);
        }
    }
    None
}
