# Pat'hovic (ex-Vexar) -- The Masked Executioner / El Verdugo Imparable

- **ID / Estado**: `ChampionId::Vexar` -> renombrar a `Pathovic` (`9`) | `En Diseno (Rig 3D + Stats Base implementados)`
- **Rol Principal / Secundario**: `Tank` / `Juggernaut`
- **Recurso**: `Sin Mana` (`0` max -- enfriamientos o costo de vida estilo Mundo)
- **Estilo de Ataque**: `Melee` (`1.40m`) -- Arma: `CryptMace` (arma pesada de verdugo)
- **Dificultad**: `Baja - Media`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Coloso ultra musculoso con un casco extraño de verdugo que persigue sin descanso, salta encima con CC, paraliza la velocidad de ataque enemiga y se vuelve virtualmente inmortal con su definitiva.
- **Direccion Visual (Rework)**:
  - Fisico **muy musculoso** (brazos y torso enormes descubiertos o con correas/arnes pesado).
  - En la cabeza, un **casco extraño tipo verdugo** (silueta iconica e inquietante en low-poly: capucha/yelmo geometrico asimetrico con visor angosto o reja de hierro).
  - Deja atras el estilo "esqueleto espectral verde" por una estetica brutal de verdugo/coloso pesado.
- **Silueta y Paleta**: `height_scale: 1.14`, `body_width: 1.18`, hierro oscuro/gris ceniza (`[64, 68, 72]`), correas de cuero oscuro y acento carmesi/acero frio (`[176, 58, 52]`).
- **Voz Generativa (Murmullo)**: Bajo profundo y resonante dentro del casco (`F0 = 76 Hz`) con eco seco corto.

---

## 2. Estadisticas Base Actuales (`champions/mod.rs`)

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `740 - 780` (ajustar desde `710`) / `2.4/s` | Tanque puro de gran regeneracion |
| Recurso / Regen | `0` / `0.0/s` | Sin mana (enfriamientos puros o pequeno costo de vida) |
| AD / AP Base | `70` / `20` | Gran pegada base en cuerpo a cuerpo |
| Armadura / MR | `42` / `36` | |
| Vel. Ataque / Windup | `0.72` / `0.26s` | |
| Rango AA / Proyectil | `1.40m` / `None` | Mayor alcance melee del roster |
| Vel. Movimiento / Radio | `6.00` / `0.74m` | `ghosted_passive: false` |

---

## 3. Kit de Habilidades (En Diseno -- Mundo + Malphite + Alistar)

### [P] Pasiva -- Piel de Verdugo / Unstoppable Grit
- **Idea / Mecanica**: Regeneracion de vida pasiva alta que aumenta mientras mas vida le falte (estilo Dr. Mundo), permitiendo aguantar el desgaste constante del puente.

### [Q] -- Hacha / Cuchilla de Persecucion (Chase Tool -- estilo Mundo)
- **Idea / Mecanica**: Arroja un proyectil lineal pesado a medio alcance que inflige dano porcentual de vida actual y aplica un **`Slow` fuerte (`40%` por `2.0s`)**, permitiendo a Pat'hovic *chasear* objetivos que intentan kitearlo.

### [W] -- Salto del Verdugo (Gap Closer con CC)
- **Idea / Mecanica**: Embestida / salto corto hacia adelante (`~6.0m`) que al impactar contra un enemigo lo golpea con fuerza y aplica **`Stun` (`0.85s`)** o micro-knockup, asegurando que se pegue al objetivo tras acertar `Q`.

### [E] -- Onda de Impacto / Ground Slam (Aguante + -AS en area -- estilo Malphite E)
- **Idea / Mecanica**: Golpea el suelo alrededor suyo infligiendo dano en area, ganando armadura/escudo breve y **reduciendo la Velocidad de Ataque (`-35% AS` por `3.0s`)** de todos los enemigos cercanos — counter directo a tiradores (`Kitena`, `Berso`) y luchadores de basicos (`Mongo`).

### [R] Definitiva -- Voluntad Inquebrantable (Aguante masivo -- estilo Alistar R)
- **Idea / Mecanica**: Al activarla, **limpia instantaneamente todo el CC activo** (*Cleanse*) y durante `6.0s` obtiene **reduccion masiva de todo el dano recibido (`50% - 60%` de reduccion de dano)** + bonus leve de AD/regeneracion, permitiendole tanquear torretas y teamfights enteras.

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `Q (Slow 40%) -> W (Gap closer + Stun) -> E (reducir AS del carry) -> AA`; usar `R` apenas reciba el primer CC fuerte o al divear bajo torreta.
- **Sinergias en 3v3**: Pesadilla absoluta junto a `Sorora` (curaciones sobre `55%` de reduccion de dano de `R` multiplican la vida efectiva).
- **Debilidades / Contrajuego**: No quemar habilidades de burst durante los `6.0s` de `R`; kitearlo esquivando `Q` y separandose de su `E`.
