# Berso (ex-Flint) -- El Pistolero / The Bridge Outlaw

- **ID / Estado**: `ChampionId::Berso` (`4`) | `Implementado (Kit Completo + Rig 3D Cowboy)`
- **Rol Principal / Secundario**: `Marksman` / `Skirmisher`
- **Recurso**: `Mana` (`340` max) + posible tambor de balas (`6` tiros)
- **Estilo de Ataque**: `Ranged` intermedio (`~6.2m - 7.0m`, tipo Graves; proyectil `Bullet` vel `30.0`) -- Arma: **Revolver**
- **Dificultad**: `Media`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Cowboy seco de rango intermedio con revolver que pelea a quemarropa con disparos pesados y movilidad agil.
- **Guino / Tono Meta**: Nombre por **Bersa** (fabricante argentino de pistolas). Estetica **cowboy estilo Clint Eastwood** (Spaghetti Western en version low-poly OSRS): sombrero de ala ancha, poncho o abrigo largo polvoriento y un **revolver** bien marcado en la mano (reemplaza las pistolas gemelas de enano).
- **Silueta y Paleta**: `height_scale: 1.00`, `body_width: 0.96` (proporciones de vaquero alto/seco, no enano), cuero cobrizo/marron (`[176, 110, 56]`), poncho oscuro y acento laton/dorado (`[242, 198, 72]`).
- **Voz Generativa (Murmullo)**: Registro medio-rasposo y seco (`F0 = 168 Hz`).

---

## 2. Estadisticas Base Actuales (`champions/mod.rs`)

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `585` / `1.4/s` | Mas robusto que Kitena para pelear en rango medio |
| Mana / Regen | `340` / `3.6/s` | |
| AD / AP Base | `64` / `0` | `10%` critico base; golpes contundentes |
| Armadura / MR | `28` / `30` | |
| Vel. Ataque / Windup | `0.88` / `0.19s` | Windup muy agil |
| Rango AA / Proyectil | `~6.50m - 7.20m` (ajustar desde `7.80m`) / `(30.0, Bullet)` | Rango intermedio tipo Graves |
| Vel. Movimiento / Radio | `6.20` / `0.60m` | `ghosted_passive: false` |

---

## 3. Kit de Habilidades (Implementado)

### [P] Pasiva -- Tambor de Seis / Six-Shooter
- **Efecto**: Cada ataque basico carga el tambor (`1..5`); el **6to disparo** es un **Critico garantizado** (`1.75x`) con `+15% AD` de dano fisico extra y reinicia el tambor.

### [Q] -- Tiro de Polvora / Powder Shot
- **Stats**: `55 Mana` | `7.5s CD` | `0.14s` cast | `8.2m` alcance | `Line`
- **Efecto**: Disparo perforante (`65 + 75% AD` fisico) que detona en una explosion de polvora (`2.5m` radio, `95 + 90% AD` fisico) tras `0.45s` al final del recorrido, o casi al instante (`0.18s`) si golpea contra la baranda del puente.

### [W] -- Polvareda / Dust Cloud
- **Stats**: `55 Mana` | `11.0s CD` | `0.12s` cast | `9.5m` alcance | `CircleAoe (2.9m)`
- **Efecto**: Frasco de polvora que estalla en humo denso infligiendo `70 + 60% AP + 35% AD` (`Magic`), `45% Slow` (`2.2s`) y `0.75s Silence`.

### [E] -- Desenfunde Rapido / Quickdraw
- **Stats**: `40 Mana` | `9.0s CD` | `0.0s` cast | `4.6m` dash | `Line`
- **Efecto**: Dash tactico que **resetea el ataque basico**, avanza `+1` bala el tambor y otorga **Temple** (`+18 Armor / +12 MR` por `4.5s`, acumulable hasta `3` cargas).

### [R] Definitiva -- Calibre Pesado / High Noon Blast
- **Stats**: `90 Mana` | `34.0s CD` | `0.18s` cast | `13.0m` alcance | `Line`
- **Efecto**: Disparo explosivo (`210 + 115% AD` fisico al primer campeon) que estalla en un **cono trasero de `5.5m`** (`155 + 85% AD` fisico) mientras el retroceso empuja a Berso `2.6m` hacia atras.

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `AA -> E (reset) -> Q (rebote en baranda) -> AA -> R`.
- **Sinergias en 3v3**: Excelente con `Walldo` o `Catch-o` que fijan al objetivo en su rango medio optimo.
- **Debilidades / Contrajuego**: Out-rangeado por `Kitena` o magos de poke (`Rick`, `Pyra`) si no puede cerrar distancia con `E`.
