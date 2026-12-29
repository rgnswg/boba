# Pat'hovic -- The Masked Executioner / El Verdugo Imparable

- **ID / Estado**: `ChampionId::Pathovic` (`9`) | **Implementado (`P+QWER` + Rig 3D Verdugo + VFX/SFX)**
- **Rol Principal / Secundario**: `Tank` / `Juggernaut`
- **Recurso**: `Sin Mana` (`0` max -- enfriamientos puros)
- **Estilo de Ataque**: `Melee` (`1.40m`) -- Arma: `ExecutionerAxe` (gran hacha de verdugo)
- **Dificultad**: `Baja - Media`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Coloso ultra musculoso con un casco extrano de verdugo que persigue sin descanso, salta encima con CC, paraliza la velocidad de ataque enemiga y se vuelve virtualmente inmortal con su definitiva.
- **Direccion Visual**:
  - Fisico **muy musculoso** (`hs: 1.14, bw: 1.24`), pecho y brazos enormes descubiertos con correas cruzadas de cuero/hierro oscuro y hombreras de acero oscuro.
  - En la cabeza, una **capucha medieval de tela oscura de verdugo** con punta caida hacia atras, borde carmesi y dos aberturas oscuras para los ojos.
  - En mano derecha, gran **Hacha de Verdugo** con filo carmesi forjado.
- **Voz Generativa (Murmullo)**: Bajo profundo y resonante dentro del casco (`F0 = 76 Hz`) con eco seco corto.

---

## 2. Estadisticas Base Implementadas (`champions/mod.rs`)

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `760` / `2.8/s` | Tanque puro de gran regeneracion |
| Recurso / Regen | `0` / `0.0/s` | Sin mana (enfriamientos puros) |
| AD / AP Base | `70` / `20` | Gran pegada base en cuerpo a cuerpo |
| Armadura / MR | `42` / `36` | |
| Vel. Ataque / Windup | `0.72` / `0.26s` | |
| Rango AA / Proyectil | `1.40m` / `None` | Mayor alcance melee del roster |
| Vel. Movimiento / Radio | `6.00` / `0.74m` | `ghosted_passive: false` |

---

## 3. Kit de Habilidades Implementado (`crates/boba-sim/src/champions/pathovic.rs`)

### [P] Pasiva -- Piel de Verdugo / Unstoppable Grit
- **Mecanica**: Regeneracion pasiva de vida que aumenta proporcionalmente a la vida faltante (`missing_frac * max_hp * 0.024/s`, estilo Dr. Mundo).

### [Q] -- Hacha de Verdugo / Executioner's Cleaver
- **CD / Rango**: `4.5s CD` | `10.5m` linea (`ProjectileVisual::ExecutionerAxe`).
- **Mecanica**: Arroja un hacha giratoria pesada que inflige `55 + 16% de la vida actual` (min `75`, max `240` a minions) como dano magico y aplica **`40% Slow` por `2.0s`**.

### [W] -- Salto del Verdugo / Brutal Lunge
- **CD / Rango**: `9.5s CD` | `6.2m` salto (`is_movement: true`).
- **Mecanica**: Salto parabolico brutal que impacta en `2.3m`, infligiendo `80 + 55% AD` dano fisico y aplicando **`0.85s Stun`**.

### [E] -- Golpe Sismico / Iron Tremor
- **CD / Radio**: `10.0s CD` | `4.0m` radio alrededor.
- **Mecanica**: Inflige `75 + 45% AD + 35% Armadura` dano fisico, otorga escudo (`85 + 8% HP Max`, `3.0s`) + `+25 Armadura` (`3.5s`), y reduce **`-35% Velocidad de Ataque`** (`BuffKind::AttackSpeedSlow`, `3.0s`) a todos los enemigos cercanos.

### [R] Definitiva -- Voluntad Inquebrantable / Unbreakable Will
- **CD**: `52.0s CD` | **Usable bajo CC!**
- **Mecanica**: Limpia al instante todo el CC activo (*Cleanse*: Stun, Root, Silence, Slow, Taunt) y durante `6.0s` otorga **`55%` de reduccion de todo el dano fisico y magico recibido** + `+15 AD` + `+10% MS` + aumento de tamano (`1.14x`).

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `Q (Slow 40%) -> W (Salto + Stun 0.85s) -> E (-35% AS + Escudo) -> AA`; usar `R` apenas reciba el primer CC fuerte o al divear bajo torreta.
- **Sinergias en 3v3**: Pesadilla absoluta junto a `Sorora` (curaciones sobre `55%` de reduccion de dano de `R` multiplican la vida efectiva).
- **Debilidades / Contrajuego**: No quemar habilidades de burst durante los `6.0s` de `R`; kitearlo esquivando `Q` y separandose de su `E`.
