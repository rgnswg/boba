# Walldo (ex-Valkor) -- The Walking Wall / La Muralla Andante

- **ID / Estado**: `ChampionId::Valkor` -> renombrar a `Walldo` (`1`) | `Implementado (Rework visual + W bodyblock planificados)`
- **Rol Principal / Secundario**: `Tank` / `Vanguard Bodyblocker`
- **Recurso**: `Mana` (`340` max)
- **Estilo de Ataque**: `Melee` (`1.10m`) -- Arma: `WarhammerShield` (evolucionable a arma pesada de guerrero)
- **Dificultad**: `Baja - Media`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Guerrero colosal de espalda gigantesca que se planta en medio del puente para bloquear fisicamente el paso y los proyectiles enemigos con su propio cuerpo.
- **Direccion Visual (Rework)**: Abandonar el look de caballero enlatado full-plate para pasar a un **guerrero grandote y muy musculoso** con espalda enorme y armadura parcial (hombreras pesadas, cinturon, brazales) que deje ver claramente los musculos y el ancho de hombros.
- **Silueta y Paleta**: `height_scale: 1.08`, `body_width: 1.16` (espalda notablemente mas ancha), acero azulado (`[82, 118, 168]`) con piel/musculatura visible y rebordes dorados (`[224, 194, 94]`).
- **Voz Generativa (Murmullo)**: Bajo potente y seco (`F0 = 92 Hz`, `"hrrrm"`, `"HRAAH!"`).

---

## 2. Perfil de Poder y Estadisticas Base
- **Fortalezas clave**:
  - Mayor durabilidad base del roster (`780 HP`, `46 Armor`, `38 MR`) + escudo pasivo recargable fuera de combate.
  - Reset instantaneo de auto-ataque con `Stun` garantizado en `Q`.
  - Iniciacion en area que salta muros (`R`) + reflejo de dano magico contra ataques basicos (`W`).
- **Debilidades / Ventanas de castigo**:
  - `E` se detiene en el primer campeon enemigo y no cruza muros (bloqueable por otro tanque).
  - `R` dibuja un telegrafo circular (`0.32s - 0.62s`), permitiendo esquivarlo con dashes rapidos.
  - Sin poke a distancia: sufre desgaste constante si le rompen el escudo pasivo antes de iniciar.

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `780` / `2.2/s` | Mayor vida base del juego |
| Mana / Regen | `340` / `3.5/s` | Alcanza para 2-3 rotaciones completas |
| AD / AP Base | `64` / `0` | Golpes lentos pero pesados |
| Armadura / MR | `46` / `38` | Resistencias maximas de linea |
| Vel. Ataque / Windup | `0.72` / `0.25s` | Compensa AS lento con el AA-reset de `Q` |
| Rango AA / Proyectil | `1.10m` / `None` | Melee cuerpo a cuerpo |
| Vel. Movimiento / Radio | `6.00` / `0.74m` | Radio grande ideal para bodyblockear proyectiles |

---

## 3. Kit de Habilidades

### [P] Pasiva -- Baluarte de Runita / Runite Bulwark
- **Resumen**: Tras pasar `7.0s` sin recibir dano y con la pasiva lista, genera automaticamente un escudo protector.
- **Reglas exactas y numeros**: Escudo de `10% Max HP` durante `4.5s`. Enfriamiento interno `10.0s`.
- **Feedback visual / HUD / Audio**: Barra blanca de escudo + aura translucida en el modelo 3D.

### [Q] -- Mazo Aplastante / Crushing Blow
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `30` | `6.0s` | `0.00s` | `Auto` | `Free` | `None` | `false` |
- **Efecto**: Reinicia instantaneamente el temporizador de ataque basico (`reset_attack_timer`) y potencia el proximo golpe dentro de `4.0s` para infligir `+55 + 35% AD` (`Physical`) y aturdir (`Stun`) `0.75s`.

### [W] -- Espalda de Muralla / Bodyblock Stance (Rework sobre Iron Wall)
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `40` | `11.0s` | `0.00s` | `Self` | `Free` | `SelfCircle (1.80m)` | `false` |
- **Efecto actual**: Durante `3.5s` gana `+35 Armor`, `+35 MR` y Espinas Reactivas.
- **Rework planificado (Bodyblock)**: Al activar `W`, Walldo se planta / ensancha su postura convirtiendose en una **habilidad dedicada de bodyblock**:
  - Aumenta temporalmente su **radio de colision / pathing** (ej. `0.74m -> 1.15m`) para tapar pasillos, encerrar rivales contra la baranda y comerse skillshots destinados a sus carries.
  - Mantiene las resistencias defensivas (`+Armor / +MR`) y reduccion de desplazamientos/empuje mientras dura la postura.

### [E] -- Carga Implacable / Relentless Charge
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `45` | `9.0s` | `0.08s` | `7.5m` | `Free` | `Line (8m, 1.40m)` | `true` |
- **Efecto**: Embiste hacia adelante (`vel 20.0`, no cruza muros). Se detiene al chocar con el primer campeon enemigo (radio `1.45m`), infligiendo `85 + 65% AD` (`Physical`) y `35% Slow` por `2.0s`.

### [R] Definitiva -- Salto Sismico / Seismic Leap
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `80` | `34.0s` | `0.12s` | `9.5m` | `Free` | `CircleAoe (10m rango, 3.40m radio)` | `true` |
- **Efecto**: Salta en arco alto (`3.4m`, cruza muros, duracion `0.32s..0.62s` con telegrafo en el suelo) y al caer inflige `175 + 90% AD` (`Magic`) y `1.00s Airborne` a todos los enemigos en `3.4m`.

---

## 4. Combos y Expresion de Habilidad
- **Combo Basico (AA-Reset)**: `E -> AA -> Q (reset) -> AA (Stun 0.75s) -> W` -- Maximiza burst y prende `W` justo cuando el rival recupera el control.
- **Combo Iniciacion Teamfight**: `W -> R (sobre backline) -> AA -> Q (Stun al carry) -> E (cortar escape)` -- Encadena `1.0s Airborne + 0.75s Stun + 2.0s Slow` tanqueando con `+35 Armor/MR`.
- **Combo Peel Defensivo**: Quedarse pegado a tu tirador usando el radio de `0.74m` para bloquear skillshots y castigar divers con `AA -> Q -> E`.

---

## 5. Sinergias de Equipo (3v3 ARAM y 5v5)
- **Sylva**: `Valkor R` garantiza `Sylva R` y `W` gratis sobre objetivos agrupados; Valkor bloquea proyectiles y tanqueara dives bajo torreta.
- **Mongo**: Valkor sirve de faro delantero para `Mongo W` y encierra enemigos pateados hacia el equipo con `Q + E`.
- **Composicion ideal**: `Front-to-Back` o `Hard Engage / Tower Dive`.

---

## 6. Matchups y Contrajuego
- **Fuerte contra**: Tiradores de alta velocidad de ataque (`Sylva`, `Flint`) por las espinas de `W`, y divers melee (`Mongo`, `Nyx`).
- **Sufre contra**: Magos de poke que le quitan el escudo pasivo cada 6s sin pegarle basicos (`Zephyr`, `Pyra`).
- **Como jugarle en contra**: Picarlo antes de la pelea para cancelar `Baluarte de Runita`, no quemar rafagas de basicos durante `W (3.5s)` y separarse para evitar un `R` multiple.

---

## 7. Notas de Implementacion (`boba-sim` / `boba-client`)
- Archivo sim: `crates/boba-sim/src/champions/valkor.rs`.
- Tests cubiertos en `world.rs`: `valkor_full_combo_q_reset_w_thorns_e_charge_r_knockup`, `turret_dive_juggling_keeps_first_tank_and_preserves_heat`.
