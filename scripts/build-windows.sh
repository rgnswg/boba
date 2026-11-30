#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEPS_DIR="$ROOT_DIR/target/win64-deps"
DIST_DIR="$ROOT_DIR/dist"
TARGET="x86_64-pc-windows-gnu"

RAYLIB_VER="5.5"
RAYLIB_URL="https://github.com/raysan5/raylib/releases/download/${RAYLIB_VER}/raylib-${RAYLIB_VER}_win64_mingw-w64.zip"
ENET_VER="1.3.18"
ENET_URL="http://enet.bespin.org/download/enet-${ENET_VER}.tar.gz"
ENET_GH_URL="https://github.com/lsalzman/enet/archive/refs/tags/v${ENET_VER}.tar.gz"

echo "==> [BOBA] Building standalone Windows x64 binaries..."

if ! command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
    echo "ERROR: x86_64-w64-mingw32-gcc not found."
    echo "Install it with: brew install mingw-w64   (macOS) or sudo apt install mingw-w64 (Ubuntu/Debian)"
    exit 1
fi

if ! rustup target list --installed | grep -q "^${TARGET}$"; then
    echo "==> Installing Rust target ${TARGET}..."
    rustup target add "${TARGET}"
fi

mkdir -p "$DEPS_DIR/lib" "$DEPS_DIR/include" "$DIST_DIR"

# 1. Fetch & cache official Raylib 5.5 Win64 MinGW static library
if [ ! -f "$DEPS_DIR/lib/libraylib.a" ] || [ ! -f "$DEPS_DIR/include/raylib.h" ]; then
    echo "==> Downloading Raylib ${RAYLIB_VER} (win64_mingw-w64)..."
    TMP_RL="$(mktemp -d)"
    curl -fSL "$RAYLIB_URL" -o "$TMP_RL/raylib.zip"
    unzip -q "$TMP_RL/raylib.zip" -d "$TMP_RL"
    cp "$TMP_RL"/raylib-*/lib/libraylib.a "$DEPS_DIR/lib/libraylib.a"
    cp "$TMP_RL"/raylib-*/include/raylib.h "$DEPS_DIR/include/raylib.h"
    rm -rf "$TMP_RL"
    echo "==> Cached $DEPS_DIR/lib/libraylib.a"
fi

# 2. Fetch & cross-compile ENet 1.3.18 static library for Win64
if [ ! -f "$DEPS_DIR/lib/libenet.a" ]; then
    echo "==> Building ENet ${ENET_VER} static library for Windows x64..."
    TMP_ENET="$(mktemp -d)"
    if ! curl -fSL "$ENET_GH_URL" -o "$TMP_ENET/enet.tar.gz"; then
        curl -fSL "$ENET_URL" -o "$TMP_ENET/enet.tar.gz"
    fi
    tar -xzf "$TMP_ENET/enet.tar.gz" -C "$TMP_ENET"
    ENET_SRC="$(find "$TMP_ENET" -maxdepth 1 -type d -name 'enet-*' | head -n 1)"
    mkdir -p "$TMP_ENET/obj"
    for f in callbacks.c compress.c host.c list.c packet.c peer.c protocol.c win32.c; do
        x86_64-w64-mingw32-gcc -O2 -I"$ENET_SRC/include" -DWIN32 -D_WIN32 -c "$ENET_SRC/$f" -o "$TMP_ENET/obj/${f%.c}.o"
    done
    x86_64-w64-mingw32-ar rcs "$DEPS_DIR/lib/libenet.a" "$TMP_ENET/obj"/*.o
    rm -rf "$TMP_ENET"
    echo "==> Cached $DEPS_DIR/lib/libenet.a"
fi

# 3. Cross-compile boba-client.exe & boba-server.exe with zero external DLL dependencies
echo "==> Compiling boba-client.exe & boba-server.exe (${TARGET})..."
export BOBA_WIN_DEPS_DIR="$DEPS_DIR"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="x86_64-w64-mingw32-gcc"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C link-arg=-static-libgcc -C link-arg=-Wl,-Bstatic -C link-arg=-lwinpthread -C link-arg=-Wl,-Bdynamic"

cd "$ROOT_DIR"
cargo build --release --target "$TARGET" -p boba-client -p boba-server

# 4. Package ready-to-share zip
STAGE_DIR="$DIST_DIR/boba-windows-x64"
rm -rf "$STAGE_DIR" "$DIST_DIR/boba-windows-x64.zip"
mkdir -p "$STAGE_DIR"

cp "$ROOT_DIR/target/$TARGET/release/boba-client.exe" "$STAGE_DIR/boba.exe"
cp "$ROOT_DIR/target/$TARGET/release/boba-server.exe" "$STAGE_DIR/boba-server.exe"

cat > "$STAGE_DIR/LEEME.txt" <<'EOF'
BOBA - El Puente de Gielinor (MOBA 3v3 ARAM)
============================================

COMO JUGAR:
1. Hace doble click en "boba.exe" (no requiere instalar nada ni DLLs extra).
2. Para crear sala: escribi tu nombre y toca "CREAR PARTIDA 3v3 (HOST)" (UDP 7777).
3. Para unirte: pone la IP:7777 del Host (por LAN, Tailscale o ZeroTier) y toca "UNIRSE A SERVIDOR".
4. Para probar solo: toca "SANDBOX DE PRACTICA (OFFLINE)".

CONTROLES:
- Click Derecho: Moverse / Atacar enemigo o estructura
- A + Click Izquierdo: Attack-Move
- Q / W / E / R (mantener y soltar): Habilidades con indicador (Click Derecho cancela)
- S: Detenerse | TAB: Scoreboard | ESC: Pausa
- Espacio / Y / Rueda del mouse: Camara | F2: Bots IA (Sandbox) | F3: Debug | F4: VSync

NOTA WINDOWS DEFENDER:
Si Windows SmartScreen muestra "Windows protegio su PC" por ser un ejecutable nuevo sin firma paga,
toca "Mas informacion" -> "Ejecutar de todas formas".
EOF

(cd "$DIST_DIR" && zip -qr "boba-windows-x64.zip" "boba-windows-x64")

echo ""
echo "==> DONE! Standalone Windows package ready:"
ls -lh "$STAGE_DIR/boba.exe" "$STAGE_DIR/boba-server.exe" "$DIST_DIR/boba-windows-x64.zip"
echo ""
echo "==> Verifying DLL imports (should ONLY be standard Windows system DLLs):"
x86_64-w64-mingw32-objdump -p "$STAGE_DIR/boba.exe" | grep "DLL Name:" || true
