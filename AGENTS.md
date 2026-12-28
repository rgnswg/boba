# BOBA Engineering & Optimization Guide (AGENTS.md)

This document defines the mandatory engineering standards, performance budgets, architectural invariants, and coding rules for **BOBA**. Every contributor and coding agent must follow these rules.

---

## 1. Core Philosophy & Hard Performance Budgets

BOBA is an ultra-fast, low-poly OSRS-HD MOBA built in pure Rust + Raylib FFI + ENet UDP. The binary must stay tiny, deterministic, stutter-free, and cool on laptops (including Apple Silicon M1 and integrated GPUs).

- **Simulation budget (`boba-sim`)**: 60 Hz fixed tick (`FIXED_DT = 1/60`). A full 60-unit teamfight tick must complete in **< 0.25 ms** with **0 heap allocations** in the hot path once initialized.
- **Network budget (`boba-protocol`, `boba-server`, `boba-net`)**:
  - Snapshots must stay **under 1,200 bytes (single UDP MTU)** to prevent IP fragmentation and Wi-Fi latency spikes.
  - Zero per-peer `Vec::clone()` or per-packet `Vec<u8>` allocations in the 60 Hz server tick loop.
  - Server loop pacing uses **hybrid spin-sleep** (OS sleep until `1.5 ms` before deadline, then `std::hint::spin_loop()`) so Windows does not suffer 15.6 ms timer jitter.
- **Render budget (`boba-client`)**:
  - **0 heap allocations** in text rendering/measurement (`with_stack_cstr` stack buffer).
  - **1 draw call per articulated champion** via 7-bone Matrix Palette (`uBoneMats[7]`), for body, planar shadow, and outline.
  - **0 loops, 0 `sqrt()`, 0 `sin()`** inside the main fragment shader (`PASS_NORMAL`, `PASS_BUSH`).
  - **1 stencil clear per frame** (immediately after `ClearBackground`, before `BeginMode3D`) + incremental stencil IDs (`1` = shadows, `2..=250` = per-unit exterior outlines) so TBDR GPUs stay in a single render pass.
  - **Uniform dirty-caching** on `WorldShader` so unchanged GPU state never issues redundant `SetShaderValue` calls.
- **Zero-DLL standalone Windows builds**: never bind OpenGL 2.0+ symbols directly via `extern "system"` (`opengl32.dll` on Windows only exports OpenGL 1.1). Always use Raylib's `rlgl` wrappers (`rlEnableShader`, `rlSetUniformMatrices`, etc.).
- **Zero bloat**: do not add heavy crates or frameworks when a clean < 100-line deterministic solution works.

---

## 2. Workspace Architecture & Responsibilities

| Crate | Role | Key Rules |
|---|---|---|
| `boba-sim` | Pure 2D 60 Hz deterministic simulation (`glam` + `slotmap`) | Zero rendering, zero networking, zero OS clock/RNG dependencies. Uses fixed-seed deterministic PRNG. |
| `boba-protocol` | Compact wire types (`serde` + `postcard`) | Fixed-point quantized snapshots (`i16` cm coords, `i16` angles, `u8` bitflags). Never leak hidden enemy data (Fog of War, enemy R cooldowns). |
| `boba-net` | Thin safe FFI wrapper over static `libenet` | Zero-copy packet inspection via `poll_with` callback; no heap clone per incoming datagram. |
| `boba-server` | Headless & embeddable authoritative server + UDP 7778 LAN discovery | Authoritative 60 Hz tick, team-filtered Fog of War snapshots, anti-spam ping relay, hybrid spin-sleep. |
| `boba-client` | Raylib/rlgl renderer, input, generative audio (`raudio`), HUD, LAN browser, `i18n` | Unified `SceneUnit` render pipeline shared by Local Sandbox and Online modes; never duplicate render loops. 100% procedural bake-in-RAM audio (0 external sound assets). |

---

## 3. Simulation & Event Pipeline (`boba-sim`)

`World::step(dt)` executes deterministically in strict order every tick:

1. **Spawners & AI**: staggered single-file minion spawner (`0.68 s` intervals), Health Relics, 0.25 s Riot-style minion AI (Target Stickiness, 3.0 s Frustration, Distribute Fire, Frontline Priority), turret AI (First Diver Locks, Reinforced Armor), and optional bot AI.
2. **Timers, Buffs, Regen & Stats**: buff ticks, turret Warming Up decay (`5.0 s`), respawn, stat recomputation (applying `ChampionMeta::ghosted_passive`).
3. **Spell Cast Windups & Input Buffering**: 180 ms input buffer + Post-Cast Resume of saved movement waypoints.
4. **Forced Movement**: dashes, leaps, knockbacks, wall-slams, and post-dash auto-attack lock clearing when disengaging away from the target.
5. **Basic Attacks**: Attack-Move (on-cursor or nearest), windup/orb-walking, turret Tower Tethering windup cancel, concave surround slots for melees, backline arc spreading for casters.
6. **Normal Movement & Bodyblock**: dual-radius collision (`radius` for combat/clicks vs `pathing_radius` for minions), solid immovable stationary champions, tangential steering, `StatusFlags::GHOSTED` pass-through, anti-stuck termination.
7. **Projectiles & Zones**: linear skillshots, homing attacks, turret Clutch Fizzle on turret death mid-flight, delayed AoE zones.
8. **Combat Queue Flush**: single deterministic damage/heal resolution pass with Armor/MR mitigation, 30% turret Penetrating Bullets, 66.6% Reinforced Armor (including True Damage), Call for Help, reactive thorns, 12-second Death Recap capture, and Victory check.
9. **Pruning & Vision**: remove permanently dead minions, immediately clear stale targeted recast windows (`prune_invalid_recasts`), recompute `TeamVision` (Fog of War, bushes, turret True Sight).
10. **Animation States**: derive deterministic `AnimState` for client rendering.

### Simulation Data-Structure Rules
- **Scratch Buffers**: never call `.collect::<Vec<_>>()` inside `World::step`. Reuse pre-allocated scratch buffers on `World` (`unit_ids_scratch`, `proj_ids_scratch`, `query_scratch`, `separation_scratch`, `next_states_scratch`, `ally_target_counts`, etc.).
- **Flat L1 `SpatialHash`**: use a contiguous `heads: Vec<i16>` index grid + flat `entries: Vec<SpatialNode>` linked list (`clear()` = `heads.fill(-1)` + `entries.clear()`). Never allocate nested `Vec<Vec<_>>` grids.
- **Single Source of Truth**: map geometry (`GameMap::bush_zones`, `GameMap::structures`, `TURRET_RANGE`) lives exclusively in `boba-sim`. Client renderers read directly from `GameMap` and never hardcode duplicate coordinates.
- **No non-deterministic iteration**: never rely on `HashMap` iteration order in `boba-sim`; use `SlotMap` or sorted vectors.

---

## 4. Networking Protocol & Anti-Cheat Rules

- **Channel 0 (`CHANNEL_RELIABLE`)**: lobby transitions, player commands, `CombatEvents` (popups, VFX bursts, kills), `TeamPing` (rate-limited 5 per 6 s), and `DeathRecap` (sent once on champion death).
- **Channel 1 (`CHANNEL_UNRELIABLE`, sequenced)**: 60 Hz quantized `WorldSnapshot` and RTT `Ping`/`Pong`.
- **Anti-Maphack & Info Integrity**:
  - Server filters `WorldSnapshot::units` and `projectiles` per team using `TeamVision` before encoding.
  - Enemy ultimate cooldowns (`ult_cd`) are always zeroed (`0`) for opposing viewers.
  - Never display enemy turret range rings, enemy cooldowns, or enemy attack ranges in real Online matches (turret range rings are Sandbox-only).

---

## 5. GPU, Rendering & UI Rules (`boba-client`)

- **Unified Render Pipeline**: Local Sandbox and Online matches convert their visible state into a single reused `Vec<SceneUnit>` buffer and share ONE 3D/2D rendering pass.
- **Horizontal Ground Overlays (`rlgl`)**: all ground rings, discs, and indicators must emit **CCW upward-facing (`+Y` normal)** triangles and flush cleanly before restoring depth mask / cull state.
- **Fonts & Sharpness**: triple-tier `UiFonts` (`20 px` / `36 px` / `64 px`) with `GenTextureMipmaps` + `TEXTURE_FILTER_TRILINEAR`, integer-snapped coordinates, and stack-allocated null-terminated C strings.
- **Zero-Overhead Portraits**: pre-bake 3D champion/minion/turret/dummy face portraits once at startup into `96x96` `RenderTexture2D`s; render as 2D quads at runtime.
- **Generative Audio (`audio.rs`, see `docs/audio.md`)**:
  - 100% procedural PCM synthesis baked into RAM once at startup (`< 10 ms`, ~`2.5 MB`, 0 external `.wav`/`.ogg` files, 0 extra crates/DLLs) via Raylib's built-in `raudio` (`LoadSoundFromWave` + `LoadSoundAlias`).
  - Villager-style formant voice mumbles per champion (`VoiceProfile`) with strict anti-spam cooldowns (`5.5 s` move/attack, immediate `R`/death).
  - OSRS-style modal impacts, Karplus-Strong bowstring, turret heat pitch ladder (`heat 0..3`), and distinct 4-way tactical pings.
  - Cross-version pan mapping (`#[cfg(raylib_mesh_v6)]` for `[-1..+1]` vs Raylib 5.0/5.5 `[1..0]`).
  - Strictly driven by `TeamVision`-filtered events/snapshots (never leaks enemies hidden in Fog of War).
  - Disabled automatically under `--screenshot` and `--mute`.
- **Localization (`i18n/`)**: English (`Language::En`) is default; every user-facing string lives in the compiler-checked `Locale` struct (`en.rs`, `es.rs`, extensible to any new language).
- **Champion Design Docs (`docs/champions/`)**: Master template (`_TEMPLATE.md`), roster overview (`ROSTER.md`), and per-champion specs (`01-mongo.md` .. `10-vexar.md`) mapping 1:1 to `boba-sim`.
- **No Emojis**: never use emojis in UI strings, code comments, commit messages, or documentation.

---

## 6. Verification Checklist Before Pushing

1. `cargo test --workspace` passes with **0 warnings** and **0 failures** (add deterministic `boba-sim` unit tests for every new gameplay rule or bug fix).
2. `cargo build --release --workspace` compiles cleanly with **0 warnings**.
3. Visual changes are verified via `--screenshot` captures (rendered in the temp folder).
4. Windows standalone package rebuilt via `./scripts/build-windows.sh` and verified with `objdump -p` to import only standard Windows system DLLs.
