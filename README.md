# BOBA — MOBA 3v3 ARAM en Rust + Raylib

MOBA competitivo inspirado en la respuesta mecánica de **League of Legends** y la estética low-poly de **Old School RuneScape + 117 HD**, construido en Rust sobre bindings FFI directos a **Raylib (5.0 / 5.5 / 6.0)** y **ENet (UDP)** para máximo rendimiento.

---

## Instalación rápida (Linux y macOS)

Necesitás **Rust** (`rustup.rs`), **`raylib`**, **`enet`** y **`pkg-config`**.

### Linux

**Arch / Manjaro / EndeavourOS:**
```bash
sudo pacman -S --needed raylib enet pkgconf base-devel
```

**Fedora:**
```bash
sudo dnf install raylib-devel enet-devel pkgconf-pkg-config mesa-libGL-devel libX11-devel
```

**Ubuntu / Debian / Pop!_OS:**
```bash
sudo apt update && sudo apt install -y build-essential pkg-config libenet-dev libgl1-mesa-dev libx11-dev libraylib-dev
```
*(Si tu versión de Ubuntu/Debian no trae `libraylib-dev` en apt, podés compilar Raylib 5.5 en 20 segundos: `git clone --depth 1 --branch 5.5 https://github.com/raysan5/raylib.git /tmp/raylib && cd /tmp/raylib/src && make PLATFORM=PLATFORM_DESKTOP RAYLIB_LIBTYPE=SHARED -j && sudo make install RAYLIB_LIBTYPE=SHARED && sudo ldconfig`)*

### macOS (Homebrew)
```bash
brew install raylib enet pkg-config
```

### Windows (compilar `.exe` standalone desde macOS o Linux)
```bash
# 1 sola vez: instalar mingw-w64 (brew install mingw-w64 / sudo apt install mingw-w64)
./scripts/build-windows.sh
```
Genera **`dist/boba-windows-x64.zip`** con `boba.exe` y `boba-server.exe` 100% autocontenidos (sin `.dll` sueltas ni instaladores: doble click y a jugar). También se generan automáticamente como artifacts en **GitHub Actions** (`.github/workflows/build.yml`).

---

## Cómo jugar con amigos ahora mismo

1. Clonar y compilar en modo release:
```bash
git clone https://github.com/rgnswg/boba.git
cd boba
cargo run --release -p boba-client
```
2. **Host (quien crea la sala):**
   - Escribí tu nombre y apretá **`CREAR PARTIDA 3v3 (HOST)`** (escucha en **UDP puerto `7777`**).
3. **Amigos (quienes se unen):**
   - Pongan la **IP:7777** del Host (en LAN, **Tailscale / ZeroTier**, o IP pública con UDP `7777` abierto) y aprieten **`UNIRSE A SERVIDOR`**.
4. En el **Lobby 3v3**:
   - Elijan campeón (**Mongo**, **Valkor** y **Sylva** ya tienen kit completo `P + Q/W/E/R`), cambien de equipo si quieren jugar `1v1` o juntos contra Bots, y aprieten **`¡LISTO PARA PELEAR!`**.

### Atajos por consola
```bash
# Entrar directo al Sandbox offline (con Dummies e IA Sparring F2)
cargo run --release -p boba-client -- --sandbox

# Levantar servidor dedicado headless (ideal para VPS en Linux)
cargo run --release -p boba-server 7777

# Conectarse directo a un servidor
cargo run --release -p boba-client -- --connect IP_SERVIDOR:7777 --name TuNombre

# Ver los 10 campeones OSRS de cerca
cargo run --release -p boba-client -- --showcase

# Ejecutar sin audio (mute completo)
cargo run --release -p boba-client -- --mute
```

---

## Audio 100% Generativo (cero assets)

Todo el sonido del juego se sintetiza matematicamente en RAM al arrancar (< 10 ms, sin `.wav`/`.mp3` externos ni DLLs adicionales) usando `raudio` incluido en Raylib:

- **Murmullos de campeones (estilo aldeano)**: sintetizador de formantes vocales (`F0` + filtros resonantes) con timbre unico por campeon (baritono de Mongo, yelmo metalico de Valkor, registro aireado de Sylva, eco de cripta de Vexar, etc.) y anti-spam al clickear.
- **Combate estilo OSRS**: cuerda de arco Karplus-Strong para Sylva, impactos modales de madera/martillo/muro, tono creciente de torreta segun su calor (*Warming Up* `0..3`) y pings tacticos diferenciados (`?`, `!`, `>>`, `+`).
- **Configuracion en vivo**: en **Settings -> Audio** podes regular 4 sliders independientes (`Master`, `Combat SFX`, `UI & Pings`, `Champion Mumbles`) con botones de prueba, guardados en `boba_settings.cfg`.

Ver documentacion tecnica completa en **[`docs/audio.md`](docs/audio.md)** y fichas de diseno de campeones en **[`docs/champions/ROSTER.md`](docs/champions/ROSTER.md)**.

---

## Controles en partida

- **Click Derecho** en suelo: Moverse (cancela post-animación para *orb-walking*)
- **Click Derecho** en enemigo/dummy: Atacar / perseguir
- **A + Click Izquierdo**: *Attack-Move* (muestra rango de ataque)
- **Q / W / E / R** (mantener y soltar): *Quick Cast* con indicador táctico en el suelo (Click Derecho cancela)
- **S**: Detenerse (*Stop*)
- **TAB** (mantener): Scoreboard 3v3
- **ESC**: Cancelar apuntado / Menú de Pausa
- **Espacio / Y / Rueda**: Cámara | **F2**: IA Sparring (Sandbox) | **F3**: Debug | **F4**: VSync

## Arquitectura (Cargo Workspace)

- `crates/boba-sim`: Simulación 2D determinista (60 Hz) sin gráficos ni red. Mapa ARAM ("El Puente de Gielinor"), `SpatialHash` O(1), A* con suavizado, Stats, Escudos, Buffs/CC, ataques con *windup/orb-walking*, proyectiles, dashes con muros y kits completos para **Mongo**, **Valkor** y **Sylva**.
- `crates/boba-protocol`: Protocolo binario compacto (`serde` + `postcard`) con canal confiable para Lobby/Comandos/Eventos y canal no confiable secuenciado para Snapshots 60 Hz y Ping/Pong.
- `crates/boba-net`: Wrapper Rust seguro y mínimo sobre `libenet`.
- `crates/boba-server`: Servidor autoritativo headless 60 Hz + `EmbeddedServer` para hostear desde el cliente.
- `crates/boba-client`: Cliente Raylib (compatible con Raylib 5.0, 5.5 y 6.0) con shader Gouraud OSRS, sombras/contornos por Stencil, cursor minimalista propio, Menú, Lobby 3v3 con vista previa 3D e interpolación + reconciliación suave.
