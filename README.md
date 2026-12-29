# BOBA: 3v3 moba

A fast, minimalist **3v3 ARAM MOBA** built in pure **Rust**, **Raylib**, and **ENet (UDP)** — combining the crisp mechanical feel of *League of Legends* with the low-poly *Old School RuneScape + 117 HD* aesthetic.

Zero external 3D models. Zero texture files. Zero audio files. Everything is generated mathematically in RAM in under 10 ms.

---

## Download & Play

Click your operating system below to download the latest standalone build (unzip and run — no installer or extra DLLs required):

<p align="left">
  <a href="https://github.com/rgnswg/boba/releases/download/latest/boba-windows-x64.zip">
    <img src="https://img.shields.io/badge/Windows_x64-Download-0078D6?style=for-the-badge&logo=windows&logoColor=white" alt="Download for Windows x64" />
  </a>
  <a href="https://github.com/rgnswg/boba/releases/download/latest/boba-macos-arm64.zip">
    <img src="https://img.shields.io/badge/macOS_Apple_Silicon-Download-000000?style=for-the-badge&logo=apple&logoColor=white" alt="Download for macOS Apple Silicon" />
  </a>
  <a href="https://github.com/rgnswg/boba/releases/download/latest/boba-linux-x64.zip">
    <img src="https://img.shields.io/badge/Linux_x64-Download-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Download for Linux x64" />
  </a>
</p>

> Looking for all builds or versioned tags? See the [Releases page](https://github.com/rgnswg/boba/releases).

### Playing with Friends
1. **Host**: Launch `boba`, enter your name, and click **HOST 3v3 MATCH** (listens on UDP port `7777` with LAN auto-discovery).
2. **Friends**: Join from the **Server Browser** on LAN, or enter `HOST_IP:7777` (over LAN, Tailscale, ZeroTier, or port-forwarded UDP `7777`).
3. **Solo Practice**: Click **PRACTICE SANDBOX (OFFLINE)** to test champions, combos, turrets, and sparring bots (`F2`).

---

## Screenshots

![In-game 3v3 ARAM bridge combat and HUD](docs/screenshots/gameplay.png)

![Procedural OSRS-HD champion roster showcase](docs/screenshots/champions.png)

![Main menu](docs/screenshots/menu.png)

---

## Minimalist Philosophy & Tech

BOBA is engineered to stay tiny (~2.8 MB executable), deterministic, stutter-free, and cool on laptops and integrated GPUs — borrowing heavily from **demoscene** techniques rather than shipping gigabytes of assets.

### Demoscene Rendering
- **1 draw call per champion**: All 7 articulated limbs/torso/weapon parts are merged into a single VAO using a 7-bone Matrix Palette (`uBoneMats[7]`) for body, planar shadow, and stencil outline.
- **Ultra-lean fragment shader**: Zero loops, zero `sin()`, and zero `sqrt()` in the main world/bush fragment passes. Torch point-lights use branchless polynomial attenuation evaluated per-vertex.
- **Single stencil clear per frame**: Incremental stencil IDs (`1` for planar shadows, `2..=250` for exterior unit outlines) keep tiled GPUs (such as Apple Silicon) inside a single render pass.
- **Uniform dirty-caching**: Unchanged GPU shader state never triggers redundant driver calls.

### 100% Generative Graphics
- **Zero `.obj`, `.glb`, or `.png` assets**: The ARAM bridge, surrounding valley, trees, bushes, sparse OSRS ground pebbles/tufts, medieval turrets, and all 10 champions are procedurally built from constructive low-poly lofts and faceted geometry with crease-aware Gouraud normals.
- **Pre-baked 3D portraits**: Champion, minion, and structure HUD portraits are rendered once at startup into `96x96` render textures and drawn as 2D quads at runtime.

### 100% Generative Audio
- **Zero `.wav`, `.ogg`, or `.mp3` assets**: Every sound is synthesized in pure Rust into 16-bit PCM in RAM at startup (`< 10 ms`, ~2.5 MB) and played with 0% hot-path DSP via Raylib's `raudio` alias pools.
- **Organic living soundscape**: Villager-style formant voice mumbles per champion (`VoiceProfile`), Karplus-Strong bowstrings, Velvet Noise bush rustles, modal blade/armor impacts, turret Warming Up pitch ladder + tritone aggro lock warning, seamless low-passed river ambience, and choral respawn swells.
- Full technical breakdown in [`docs/audio.md`](docs/audio.md).

### Architecture
BOBA is split into 5 small, focused Rust crates:

| Crate | Responsibility |
|---|---|
| `boba-sim` | Pure 2D 60 Hz deterministic simulation (`glam` + `slotmap`), flat L1 `SpatialHash`, A* pathing, Fog of War, Riot-style minion/turret AI, and all 10 full champion kits (`Mongo`, `Walldo`, `Catch-o`, `Kitena`, `Berso`, `Pyra`, `Rick`, `Jester`, `Sorora`, `Pat'hovic` — see [`docs/champions/ROSTER.md`](docs/champions/ROSTER.md)). Zero rendering or network dependencies. |
| `boba-protocol` | Compact binary wire protocol (`serde` + `postcard`) keeping team-filtered 60 Hz snapshots under 1,200 bytes (single UDP MTU) with anti-maphack visibility filtering. |
| `boba-net` | Thin zero-copy Rust FFI wrapper over `libenet`. |
| `boba-server` | Authoritative 60 Hz headless & embeddable server with hybrid spin-sleep pacing and UDP `7778` LAN discovery. |
| `boba-client` | Raylib (`5.0 / 5.5 / 6.0`) renderer, unified Sandbox/Online scene pipeline, procedural audio, HUD, and EN/ES localization. |

---

## Controls

- **Right Click**: Move / attack enemy or structure (orb-walk cancel)
- **A + Left Click**: Attack-Move (shows attack range)
- **Q / W / E / R** (hold & release): Quick Cast with ground indicator (Right Click cancels)
- **S**: Stop | **TAB**: Scoreboard | **ESC**: Cancel / Pause Menu
- **Space / Y / Scroll**: Camera | **F2**: Sparring AI (Sandbox) | **F3**: Debug | **F4**: VSync

---

## Building from Source

Requires **Rust** (`rustup.rs`), **Raylib**, **ENet**, and **pkg-config** (e.g. `brew install raylib enet pkg-config` on macOS, or your distro's `raylib` + `enet` dev packages on Linux):

```bash
git clone https://github.com/rgnswg/boba.git
cd boba
cargo run --release -p boba-client
```

For dedicated servers, offline sandbox, and standalone Windows cross-compilation (`./scripts/build-windows.sh`), see [`AGENTS.md`](AGENTS.md) and [`docs/`](docs/).
