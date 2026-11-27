mod camera;
mod ffi;
mod map_render;
mod mesh_builder;
mod net_client;
mod rig;
mod screens;
mod shader;
mod ui;
mod vfx;

use boba_protocol::{DEFAULT_PORT, PlayerCommand};
use boba_server::EmbeddedServer;
use boba_sim::{
    AnimState, BuffKind, ChampionId, FIXED_DT, GameMap, ProjectileKind, SpellSlot, StatusFlags,
    Team, UnitId, UnitKind, World,
};
use camera::MobaCamera;
use ffi::{
    BeginDrawing, BeginMode3D, CAMERA_PERSPECTIVE, Camera3D, ClearBackground, ClearWindowState,
    CloseWindow, Color, DrawLine3D, EndDrawing, EndMode3D, FLAG_MSAA_4X_HINT, FLAG_VSYNC_HINT,
    FLAG_WINDOW_RESIZABLE, GetFrameTime, GetMousePosition, GetScreenToWorldRay, GetTime,
    HideCursor, InitWindow, IsCursorOnScreen, IsKeyDown, IsKeyPressed, IsKeyReleased,
    IsMouseButtonDown, IsMouseButtonPressed, IsWindowState, KEY_A, KEY_E, KEY_EIGHT, KEY_ESCAPE,
    KEY_F2, KEY_F3, KEY_F4, KEY_FIVE, KEY_FOUR, KEY_NINE, KEY_NULL, KEY_ONE, KEY_Q, KEY_R, KEY_S,
    KEY_SEVEN, KEY_SIX, KEY_TAB, KEY_THREE, KEY_TWO, KEY_W, KEY_ZERO, LOG_WARNING,
    LoadMaterialDefault, MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT, SetConfigFlags, SetExitKey,
    SetTraceLogLevel, SetWindowState, ShowCursor, TakeScreenshot, UiFonts, UnloadMaterial, Vector3,
    WindowShouldClose, begin_flat_shadow_pass, end_flat_shadow_pass, rlDrawRenderBatchActive,
};
use glam::{Vec2, Vec3};
use map_render::MapRenderData;
use net_client::NetClient;
use rig::{ChampionMeshLibrary, draw_move_click_indicator, draw_unit_ground_ring};
use screens::{
    LobbyAction, MainMenuAction, MainMenuState, PauseAction, ScoreboardRow,
    build_online_scoreboard, draw_lobby_screen, draw_main_menu, draw_pause_menu, draw_scoreboard,
    draw_top_match_banner,
};
use shader::WorldShader;
use std::collections::HashMap;
use std::ffi::CString;
use ui::{
    CursorKind, HudState, PlayerHudSnapshot, UnitHudData, draw_combat_hud, draw_custom_cursor,
};
use vfx::{
    CombatVfx, ProjectileMeshes, draw_ground_ring, draw_ground_zone, draw_mark_indicator,
    draw_spell_indicator,
};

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
    sandbox: bool,
    name: Option<String>,
}

fn parse_cli_args() -> CliArgs {
    let mut out = CliArgs {
        connect: None,
        screenshot: None,
        showcase: false,
        sandbox: false,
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
            "--sandbox" | "--offline" => {
                out.sandbox = true;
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

    let mut menu_state = MainMenuState::new();
    if let Some(name) = cli.name {
        menu_state.player_name = name;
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
                u.facing = std::f32::consts::PI - 0.55;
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
        match NetClient::connect(&host, port, &menu_state.player_name, &shared_map) {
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
        SetConfigFlags(FLAG_WINDOW_RESIZABLE | FLAG_MSAA_4X_HINT);
        let title = CString::new("BOBA - El Puente de Gielinor (OSRS HD + MOBA 3v3)").unwrap();
        InitWindow(1280, 720, title.as_ptr());
        SetExitKey(KEY_NULL);
        HideCursor();
    }

    let world_shader = WorldShader::load();
    let fonts = UiFonts::load();
    let mut world_material = unsafe { LoadMaterialDefault() };
    world_material.shader = world_shader.shader;

    let map_render = MapRenderData::build(&shared_map);
    world_shader.set_torches(&map_render.torch_lights);

    let champ_meshes = ChampionMeshLibrary::build_all();
    let proj_meshes = ProjectileMeshes::build_all();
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

    while !should_quit && unsafe { !WindowShouldClose() } {
        frame_counter += 1;
        let dt = unsafe { GetFrameTime() }.min(0.05);
        let now = unsafe { GetTime() } as f32;

        unsafe {
            if IsKeyPressed(KEY_F4) {
                if IsWindowState(FLAG_VSYNC_HINT) {
                    ClearWindowState(FLAG_VSYNC_HINT);
                } else {
                    SetWindowState(FLAG_VSYNC_HINT);
                }
            }
        }

        // Screen transitions requested inside match arms
        let mut next_screen: Option<AppScreen> = None;

        match &mut screen {
            AppScreen::MainMenu => {
                // Orbiting 3D showcase camera over the live bridge behind the menu
                let ang = now * 0.14;
                let cam_pos = Vector3::new(ang.cos() * 24.0, 14.5, ang.sin() * 24.0);
                let menu_cam = Camera3D {
                    position: cam_pos,
                    target: Vector3::new(0.0, 0.8, 0.0),
                    up: Vector3::new(0.0, 1.0, 0.0),
                    fovy: 34.0,
                    projection: CAMERA_PERSPECTIVE,
                };
                world_shader.set_frame_uniforms(cam_pos, now);

                unsafe {
                    BeginDrawing();
                    ClearBackground(Color::rgb(82, 102, 125));
                    BeginMode3D(menu_cam);
                }
                map_render.draw(&world_shader, world_material, now);
                unsafe { EndMode3D() };

                match draw_main_menu(&fonts, &mut menu_state) {
                    MainMenuAction::None => {}
                    MainMenuAction::HostMatch => {
                        menu_state.status_error = None;
                        let (_, port) = parse_host_port(&menu_state.server_addr);
                        match EmbeddedServer::spawn(port) {
                            Ok(srv) => {
                                match NetClient::connect(
                                    "127.0.0.1",
                                    port,
                                    &menu_state.player_name,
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
                    MainMenuAction::JoinMatch => {
                        menu_state.status_error = None;
                        let (host, port) = parse_host_port(&menu_state.server_addr);
                        match NetClient::connect(
                            &host,
                            port,
                            &menu_state.player_name,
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

                if unsafe { IsCursorOnScreen() } {
                    draw_custom_cursor(unsafe { GetMousePosition() }, CursorKind::Default);
                }
                unsafe { EndDrawing() };
            }

            AppScreen::Lobby { net, hosted_server } => {
                net.poll(dt, &shared_map);

                if net.disconnected {
                    menu_state.status_error = Some("Desconectado del servidor.".to_string());
                    next_screen = Some(AppScreen::MainMenu);
                }

                // Live 3D champion preview pedestal in the center of the bridge!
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
                world_shader.set_frame_uniforms(cam_pos, now);

                unsafe {
                    BeginDrawing();
                    ClearBackground(Color::rgb(82, 102, 125));
                    BeginMode3D(lobby_cam);
                }
                map_render.draw(&world_shader, world_material, now);

                let spin_facing = std::f32::consts::PI + (now * 0.55).sin() * 0.65;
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
                    &world_shader,
                    world_material,
                );
                end_flat_shadow_pass();

                champ_meshes.draw_champion_body(
                    preview_champ,
                    preview_team,
                    Vec2::ZERO,
                    0.02,
                    0.0,
                    spin_facing,
                    now,
                    AnimState::Idle,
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
                    net.lobby.as_ref(),
                    net.player_slot_id,
                    hosted_server.is_some(),
                    host_port,
                    net.ping_ms,
                ) {
                    LobbyAction::None => {}
                    LobbyAction::SelectChampion(c) => net.lobby_select_champion(c),
                    LobbyAction::SwitchTeam => net.lobby_switch_team(),
                    LobbyAction::ToggleReady => net.lobby_toggle_ready(),
                    LobbyAction::ToggleFillBots => {
                        let cur = net.lobby.as_ref().map_or(true, |l| l.fill_bots);
                        net.lobby_set_fill_bots(!cur);
                    }
                    LobbyAction::LeaveLobby => {
                        next_screen = Some(AppScreen::MainMenu);
                    }
                }

                if unsafe { IsCursorOnScreen() } {
                    draw_custom_cursor(unsafe { GetMousePosition() }, CursorKind::Default);
                }
                unsafe { EndDrawing() };
            }

            AppScreen::InGame {
                mode,
                _hosted_server: _,
                paused,
            } => {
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
                        if aiming_slot.is_some() || attack_move_mode {
                            aiming_slot = None;
                            attack_move_mode = false;
                        } else {
                            *paused = !*paused;
                        }
                    }
                }

                let rl_cam_input = camera.to_raylib();
                let ground_cursor = camera.mouse_to_ground().unwrap_or(camera.target);
                let hovered_net_id = if *paused {
                    None
                } else {
                    pick_hovered_unit(mode, rl_cam_input)
                };
                let cursor_kind = if *paused {
                    CursorKind::Default
                } else {
                    resolve_cursor_kind(mode, hovered_net_id, attack_move_mode)
                };

                // Gameplay input (disabled while Pause Menu is open)
                let mut fired_spell: Option<SpellSlot> = None;
                let mut selected_champ: Option<ChampionId> = None;
                let mut cancel_consumed_rmb = false;
                let (mut rmb_pressed, mut rmb_held, mut lmb_pressed, mut stop_pressed) =
                    (false, false, false, false);

                if !*paused {
                    unsafe {
                        if IsKeyPressed(KEY_A) {
                            attack_move_mode = !attack_move_mode;
                            aiming_slot = None;
                        }
                        for (key, slot) in [
                            (KEY_Q, SpellSlot::Q),
                            (KEY_W, SpellSlot::W),
                            (KEY_E, SpellSlot::E),
                            (KEY_R, SpellSlot::R),
                        ] {
                            if IsKeyPressed(key) {
                                attack_move_mode = false;
                                if is_instant_self_spell(mode, slot) {
                                    fired_spell = Some(slot);
                                    aiming_slot = None;
                                } else {
                                    aiming_slot = Some(slot);
                                }
                            }
                            if IsKeyReleased(key) && aiming_slot == Some(slot) {
                                fired_spell = Some(slot);
                                aiming_slot = None;
                            }
                        }
                        rmb_pressed = IsMouseButtonPressed(MOUSE_BUTTON_RIGHT);
                        rmb_held = IsMouseButtonDown(MOUSE_BUTTON_RIGHT);
                        lmb_pressed = IsMouseButtonPressed(MOUSE_BUTTON_LEFT);
                        stop_pressed = IsKeyPressed(KEY_S);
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
                            let target_uid =
                                hovered_net_id.and_then(|nid| world.find_by_net_id(nid));
                            world.order_cast_spell(*player_id, slot, ground_cursor, target_uid);
                        }
                        if attack_move_mode && lmb_pressed {
                            attack_move_mode = false;
                            if let Some(tid) = hovered_net_id
                                .and_then(|nid| world.find_by_net_id(nid))
                                .filter(|&id| world.units[id].team != world.units[*player_id].team)
                            {
                                let tpos = world.units[tid].pos;
                                world.order_attack_unit(*player_id, tid);
                                click_fx = Some(ClickIndicator {
                                    pos: tpos,
                                    timer: 0.0,
                                    duration: 0.36,
                                    is_attack: true,
                                });
                            } else {
                                world.order_attack_move(*player_id, ground_cursor);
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
                            let clicked_enemy = hovered_net_id
                                .and_then(|nid| world.find_by_net_id(nid))
                                .filter(|&id| world.units[id].team != world.units[*player_id].team);
                            if let Some(enemy_id) = clicked_enemy {
                                rmb_drag_mode = RmbDragMode::Attacking;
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
                            hold_move_cd = 0.12;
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
                            vfx.ingest_events(&world.events);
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
                            net.send_command(
                                PlayerCommand::CastSpell {
                                    slot,
                                    target_pos: ground_cursor,
                                    target_net_id: hovered_net_id,
                                },
                                &shared_map,
                            );
                        }
                        if attack_move_mode && lmb_pressed {
                            attack_move_mode = false;
                            net.send_command(
                                PlayerCommand::AttackMove(ground_cursor),
                                &shared_map,
                            );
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
                            hold_move_cd = 0.12;
                            net.send_command(PlayerCommand::MoveTo(ground_cursor), &shared_map);
                        }

                        net.poll(dt, &shared_map);
                        if net.disconnected {
                            disconnected_now = true;
                        }
                        if !net.pending_events.is_empty() {
                            let evs: Vec<_> = net.pending_events.drain(..).collect();
                            vfx.ingest_events(&evs);
                        }

                        if let (Some(pid), Some(snap)) = (net.player_net_id, net.render_snapshot())
                        {
                            if let Some(me) = snap.units.iter().find(|u| u.net_id == pid) {
                                let (pos, _, _) = net.sample_unit(me);
                                focus_pos = pos;
                            }
                        }
                    }
                }

                if disconnected_now {
                    menu_state.status_error = Some("Conexión con el servidor perdida.".to_string());
                    next_screen = Some(AppScreen::MainMenu);
                }

                if let Some(fx) = &mut click_fx {
                    fx.timer += dt;
                    if fx.timer >= fx.duration {
                        click_fx = None;
                    }
                }
                vfx.update(dt);

                if !*paused {
                    camera.update(dt, focus_pos);
                }
                let rl_cam = camera.to_raylib();
                world_shader.set_frame_uniforms(rl_cam.position, now);

                let player_hud = build_player_hud(mode, attack_move_mode);
                let (blue_kills, red_kills, match_time_secs) = match_banner_stats(mode);

                // ---- RENDER IN-GAME ----
                unsafe {
                    BeginDrawing();
                    ClearBackground(Color::rgb(82, 102, 125));
                    BeginMode3D(rl_cam);
                }

                map_render.draw(&world_shader, world_material, now);

                let mut draw_labels: Vec<UnitHudData> = Vec::with_capacity(16);

                match mode {
                    GameMode::Local {
                        world,
                        player_id,
                        prev_pos,
                        accumulator,
                        ..
                    } => {
                        let alpha = (*accumulator / FIXED_DT).clamp(0.0, 1.0);

                        for z in world.zones.values() {
                            let prog = (z.elapsed / z.duration.max(0.01)).clamp(0.0, 1.0);
                            draw_ground_zone(z.pos, z.radius, prog, z.visual);
                        }
                        vfx.draw_ground_bursts();

                        if let Some(me) = world.units.get(*player_id) {
                            if me.alive {
                                if attack_move_mode {
                                    let r = me.stats.attack_range + me.radius;
                                    draw_ground_ring(
                                        focus_pos,
                                        0.065,
                                        r - 0.12,
                                        r,
                                        Color::rgba(245, 92, 82, 195),
                                    );
                                }
                                if let Some(slot) = aiming_slot {
                                    if let UnitKind::Champion(c) = me.kind {
                                        let shape = c.spell_specs()[slot.index()].indicator;
                                        draw_spell_indicator(focus_pos, ground_cursor, shape);
                                    }
                                }
                            }
                        }

                        if let Some(fx) = &click_fx {
                            let gy = world.map.height_at_world(fx.pos);
                            draw_move_click_indicator(
                                fx.pos,
                                gy,
                                fx.timer / fx.duration,
                                fx.is_attack,
                            );
                        }

                        if debug_hud {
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

                        begin_flat_shadow_pass();
                        for (id, u) in &world.units {
                            if !u.alive {
                                continue;
                            }
                            let pos = safe_lerp_pos(prev_pos.get(&id).copied(), u.pos, alpha);
                            let gy = world.map.height_at_world(pos);
                            match u.kind {
                                UnitKind::Champion(champ) => champ_meshes.draw_champion_shadow(
                                    champ,
                                    u.team,
                                    pos,
                                    gy,
                                    u.height,
                                    u.facing,
                                    u.anim_time,
                                    u.anim_state,
                                    &world_shader,
                                    world_material,
                                ),
                                UnitKind::Dummy => champ_meshes.draw_dummy_shadow(
                                    pos,
                                    gy,
                                    u.height,
                                    u.facing,
                                    &world_shader,
                                    world_material,
                                ),
                                _ => {}
                            }
                        }
                        end_flat_shadow_pass();

                        for (id, u) in &world.units {
                            if !u.alive {
                                continue;
                            }
                            let is_player = id == *player_id;
                            let is_hovered = hovered_net_id == Some(u.net_id);
                            let pos = safe_lerp_pos(prev_pos.get(&id).copied(), u.pos, alpha);
                            let gy = world.map.height_at_world(pos);
                            draw_unit_ground_ring(
                                pos,
                                gy,
                                u.radius * if is_hovered { 1.12 } else { 1.0 },
                                ring_color_for(u.team, is_player, is_hovered),
                                is_player || is_hovered,
                            );
                            if u.buffs.has(BuffKind::MongoQMark) {
                                draw_mark_indicator(pos, gy, now);
                            }
                        }
                        unsafe { rlDrawRenderBatchActive() };

                        let player_team = world.units[*player_id].team;
                        let active_attack_target = world.units[*player_id].attack_target;
                        for (id, u) in &world.units {
                            if !u.alive {
                                continue;
                            }
                            let is_player = id == *player_id;
                            let is_hovered = hovered_net_id == Some(u.net_id);
                            let is_attack_target = active_attack_target == Some(id);
                            let pos = safe_lerp_pos(prev_pos.get(&id).copied(), u.pos, alpha);
                            let gy = world.map.height_at_world(pos);
                            let shield = u.shields.total();

                            let outline_spec = compute_outline_spec(
                                is_hovered,
                                is_attack_target,
                                u.team == player_team,
                            );

                            match u.kind {
                                UnitKind::Champion(champ) => {
                                    champ_meshes.draw_champion_body(
                                        champ,
                                        u.team,
                                        pos,
                                        gy,
                                        u.height,
                                        u.facing,
                                        u.anim_time,
                                        u.anim_state,
                                        u.in_bush != 0,
                                        u.hit_flash_timer > 0.0,
                                        u.status,
                                        shield > 1.0,
                                        outline_spec,
                                        &world_shader,
                                        world_material,
                                    );
                                    let meta = champ.meta();
                                    draw_labels.push(UnitHudData {
                                        net_id: u.net_id,
                                        world_head: Vector3::new(
                                            pos.x,
                                            gy + u.height + 2.48 * meta.height_scale,
                                            pos.y,
                                        ),
                                        name: meta.name.to_string(),
                                        hp: u.hp,
                                        max_hp: u.max_hp(),
                                        shield,
                                        mana: u.mana,
                                        max_mana: u.max_mana(),
                                        team: u.team,
                                        is_player,
                                        status: u.status,
                                        primary_cc: u.primary_cc,
                                    });
                                }
                                UnitKind::Dummy => {
                                    champ_meshes.draw_dummy_body(
                                        pos,
                                        gy,
                                        u.height,
                                        u.facing,
                                        u.hit_flash_timer > 0.0,
                                        u.status,
                                        outline_spec,
                                        &world_shader,
                                        world_material,
                                    );
                                    draw_labels.push(UnitHudData {
                                        net_id: u.net_id,
                                        world_head: Vector3::new(
                                            pos.x,
                                            gy + u.height + 2.35,
                                            pos.y,
                                        ),
                                        name: "Dummy".to_string(),
                                        hp: u.hp,
                                        max_hp: u.max_hp(),
                                        shield,
                                        mana: 0.0,
                                        max_mana: 0.0,
                                        team: u.team,
                                        is_player: false,
                                        status: u.status,
                                        primary_cc: u.primary_cc,
                                    });
                                }
                                _ => {}
                            }
                        }

                        for p in world.projectiles.values() {
                            let facing = match p.kind {
                                ProjectileKind::Linear { dir, .. } => dir.y.atan2(dir.x),
                                ProjectileKind::Homing { target } => world
                                    .units
                                    .get(target)
                                    .map_or(0.0, |t| (t.pos - p.pos).y.atan2((t.pos - p.pos).x)),
                            };
                            let gy = world.map.height_at_world(p.pos);
                            proj_meshes.draw(
                                p.visual,
                                p.pos,
                                gy,
                                facing,
                                now,
                                &world_shader,
                                world_material,
                            );
                        }
                    }

                    GameMode::Online { net, anim_time } => {
                        if let Some(fx) = &click_fx {
                            let gy = shared_map.height_at_world(fx.pos);
                            draw_move_click_indicator(
                                fx.pos,
                                gy,
                                fx.timer / fx.duration,
                                fx.is_attack,
                            );
                        }
                        vfx.draw_ground_bursts();

                        if let Some(snap) = net.render_snapshot() {
                            for z in &snap.zones {
                                draw_ground_zone(z.pos, z.radius, z.progress, z.visual);
                            }
                            if attack_move_mode && player_hud.alive {
                                let r = snap.my_state.attack_range + 0.65;
                                draw_ground_ring(
                                    focus_pos,
                                    0.065,
                                    r - 0.12,
                                    r,
                                    Color::rgba(245, 92, 82, 195),
                                );
                            }
                            if let Some(slot) = aiming_slot {
                                let shape = player_hud.champ.spell_specs()[slot.index()].indicator;
                                draw_spell_indicator(focus_pos, ground_cursor, shape);
                            }

                            begin_flat_shadow_pass();
                            for u in &snap.units {
                                if !u.alive {
                                    continue;
                                }
                                let (pos, h, facing) = net.sample_unit(u);
                                let gy = shared_map.height_at_world(pos);
                                match u.kind {
                                    UnitKind::Champion(champ) => champ_meshes.draw_champion_shadow(
                                        champ,
                                        u.team,
                                        pos,
                                        gy,
                                        h,
                                        facing,
                                        *anim_time,
                                        u.anim_state,
                                        &world_shader,
                                        world_material,
                                    ),
                                    UnitKind::Dummy => champ_meshes.draw_dummy_shadow(
                                        pos,
                                        gy,
                                        h,
                                        facing,
                                        &world_shader,
                                        world_material,
                                    ),
                                    _ => {}
                                }
                            }
                            end_flat_shadow_pass();

                            for u in &snap.units {
                                if !u.alive {
                                    continue;
                                }
                                let is_player = net.player_net_id == Some(u.net_id);
                                let is_hovered = hovered_net_id == Some(u.net_id);
                                let (pos, _, _) = net.sample_unit(u);
                                let gy = shared_map.height_at_world(pos);
                                draw_unit_ground_ring(
                                    pos,
                                    gy,
                                    u.radius * if is_hovered { 1.12 } else { 1.0 },
                                    ring_color_for(u.team, is_player, is_hovered),
                                    is_player || is_hovered,
                                );
                                if u.marked {
                                    draw_mark_indicator(pos, gy, now);
                                }
                            }
                            unsafe { rlDrawRenderBatchActive() };

                            let atk_target_nid = snap.my_state.attack_target_net_id;
                            for u in &snap.units {
                                if !u.alive {
                                    continue;
                                }
                                let is_player = net.player_net_id == Some(u.net_id);
                                let is_hovered = hovered_net_id == Some(u.net_id);
                                let is_atk_target = atk_target_nid == Some(u.net_id);
                                let (pos, h, facing) = net.sample_unit(u);
                                let gy = shared_map.height_at_world(pos);
                                let outline_spec = compute_outline_spec(
                                    is_hovered,
                                    is_atk_target,
                                    u.team == net.player_team,
                                );

                                match u.kind {
                                    UnitKind::Champion(champ) => {
                                        champ_meshes.draw_champion_body(
                                            champ,
                                            u.team,
                                            pos,
                                            gy,
                                            h,
                                            facing,
                                            *anim_time,
                                            u.anim_state,
                                            u.in_bush != 0,
                                            u.hit_flash,
                                            u.status,
                                            u.shield > 1.0,
                                            outline_spec,
                                            &world_shader,
                                            world_material,
                                        );
                                        let meta = champ.meta();
                                        draw_labels.push(UnitHudData {
                                            net_id: u.net_id,
                                            world_head: Vector3::new(
                                                pos.x,
                                                gy + h + 2.48 * meta.height_scale,
                                                pos.y,
                                            ),
                                            name: net.display_name_for(u.net_id, meta.name),
                                            hp: u.hp,
                                            max_hp: u.max_hp,
                                            shield: u.shield,
                                            mana: u.mana,
                                            max_mana: u.max_mana,
                                            team: u.team,
                                            is_player,
                                            status: u.status,
                                            primary_cc: u.primary_cc(),
                                        });
                                    }
                                    UnitKind::Dummy => {
                                        champ_meshes.draw_dummy_body(
                                            pos,
                                            gy,
                                            h,
                                            facing,
                                            u.hit_flash,
                                            u.status,
                                            outline_spec,
                                            &world_shader,
                                            world_material,
                                        );
                                        draw_labels.push(UnitHudData {
                                            net_id: u.net_id,
                                            world_head: Vector3::new(pos.x, gy + h + 2.35, pos.y),
                                            name: "Dummy".to_string(),
                                            hp: u.hp,
                                            max_hp: u.max_hp,
                                            shield: u.shield,
                                            mana: 0.0,
                                            max_mana: 0.0,
                                            team: u.team,
                                            is_player: false,
                                            status: u.status,
                                            primary_cc: u.primary_cc(),
                                        });
                                    }
                                    _ => {}
                                }
                            }

                            for p in &snap.projectiles {
                                let ppos = net.sample_projectile(p);
                                let gy = shared_map.height_at_world(ppos);
                                proj_meshes.draw(
                                    p.visual,
                                    ppos,
                                    gy,
                                    p.facing,
                                    now,
                                    &world_shader,
                                    world_material,
                                );
                            }
                        }
                    }
                }

                unsafe { EndMode3D() };

                for lbl in &draw_labels {
                    hud_state.draw_unit_healthbar(lbl, rl_cam, &fonts, dt);
                }
                vfx.draw_floating_texts(rl_cam, &fonts);

                draw_top_match_banner(&fonts, blue_kills, red_kills, match_time_secs);
                draw_combat_hud(
                    &fonts,
                    &player_hud,
                    camera.locked,
                    debug_hud,
                    dt,
                    focus_pos,
                    map_render.total_triangles,
                    matches!(mode, GameMode::Online { .. }),
                );

                // Hold TAB for 3v3 Scoreboard
                if unsafe { IsKeyDown(KEY_TAB) } && !*paused {
                    let rows = build_scoreboard_rows(mode);
                    draw_scoreboard(&fonts, &rows);
                }

                if *paused {
                    match draw_pause_menu(&fonts) {
                        PauseAction::None => {}
                        PauseAction::Resume => *paused = false,
                        PauseAction::MainMenu => {
                            next_screen = Some(AppScreen::MainMenu);
                        }
                        PauseAction::Quit => should_quit = true,
                    }
                }

                if unsafe { IsCursorOnScreen() } {
                    draw_custom_cursor(unsafe { GetMousePosition() }, cursor_kind);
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
            aiming_slot = None;
            attack_move_mode = false;
            rmb_drag_mode = RmbDragMode::None;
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

#[inline]
fn safe_lerp_pos(prev: Option<Vec2>, curr: Vec2, alpha: f32) -> Vec2 {
    match prev {
        // Never interpolate across respawns or long teleports (> 5m in a single tick)
        Some(p0) if p0.distance_squared(curr) <= 25.0 => p0.lerp(curr, alpha),
        _ => curr,
    }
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

fn build_scoreboard_rows(mode: &GameMode) -> Vec<ScoreboardRow> {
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
                        format!("{} (Vos)", c.meta().name)
                    } else {
                        format!("{} (IA)", c.meta().name)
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

fn pick_hovered_unit(mode: &GameMode, cam: Camera3D) -> Option<u32> {
    let mouse = unsafe { GetMousePosition() };
    let ray = unsafe { GetScreenToWorldRay(mouse, cam) };
    let ro = Vec3::new(ray.position.x, ray.position.y, ray.position.z);
    let rd = Vec3::new(ray.direction.x, ray.direction.y, ray.direction.z).normalize_or_zero();

    let mut best: Option<(u32, bool, f32)> = None;
    let mut test_unit = |net_id: u32, is_enemy: bool, pos: Vec2, radius: f32, height: f32| {
        let hit_r = (radius * 1.42).max(0.88);
        if let Some(t) = ray_capsule_hit(ro, rd, pos, height + 0.25, height + 2.15, hit_r) {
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
                if !u.alive || id == *player_id {
                    continue;
                }
                test_unit(u.net_id, u.team != my_team, u.pos, u.radius, u.height);
            }
        }
        GameMode::Online { net, .. } => {
            if let Some(snap) = net.render_snapshot() {
                for u in &snap.units {
                    if !u.alive || net.player_net_id == Some(u.net_id) {
                        continue;
                    }
                    let (pos, h, _) = net.sample_unit(u);
                    test_unit(u.net_id, u.team != net.player_team, pos, u.radius, h);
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

fn build_player_hud(mode: &GameMode, attack_move_mode: bool) -> PlayerHudSnapshot {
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
                passive_stacks: u.spells.passive_stacks,
                passive_cd: u.spells.passive_cd,
                in_bush: u.in_bush,
                alive: u.alive,
                respawn_timer: u.respawn_timer,
                kills: u.kills,
                deaths: u.deaths,
                attack_move_mode,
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
                        hp: u.hp,
                        max_hp: u.max_hp,
                        shield: u.shield,
                        mana: u.mana,
                        max_mana: u.max_mana,
                        ad: ms.ad,
                        ap: ms.ap,
                        armor: ms.armor,
                        mr: ms.mr,
                        attack_speed: ms.attack_speed,
                        move_speed: ms.move_speed,
                        cooldowns: ms.cooldowns,
                        max_cooldowns: ms.max_cooldowns,
                        recasts: ms.recasts,
                        passive_stacks: ms.passive_stacks,
                        passive_cd: ms.passive_cd,
                        in_bush: u.in_bush,
                        alive: u.alive,
                        respawn_timer: u.respawn_timer,
                        kills: ms.kills,
                        deaths: ms.deaths,
                        attack_move_mode,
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
                passive_stacks: 0,
                passive_cd: 0.0,
                in_bush: 0,
                alive: true,
                respawn_timer: 0.0,
                kills: 0,
                deaths: 0,
                attack_move_mode,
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
        (KEY_TWO, ChampionId::Valkor),
        (KEY_THREE, ChampionId::Krag),
        (KEY_FOUR, ChampionId::Sylva),
        (KEY_FIVE, ChampionId::Flint),
        (KEY_SIX, ChampionId::Pyra),
        (KEY_SEVEN, ChampionId::Zephyr),
        (KEY_EIGHT, ChampionId::Nyx),
        (KEY_NINE, ChampionId::Solara),
        (KEY_ZERO, ChampionId::Vexar),
    ];
    for (k, champ) in KEYS {
        if unsafe { IsKeyPressed(k) } {
            return Some(champ);
        }
    }
    None
}
