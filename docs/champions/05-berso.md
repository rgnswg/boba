# Berso (ex-Flint) -- El Pistolero / The Bridge Outlaw

- **ID / Estado**: `ChampionId::Flint` -> renombrar a `Berso` (`4`) | `En Diseno (Rig 3D + Stats Base implementados)`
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

## 3. Kit de Habilidades (En Diseno)

### [P] Pasiva -- Tambor de Seis / Heavy Cylinder (Sugerencia)
- **Idea / Mecanica**: Revolver de disparos pesados de rango intermedio (estilo Graves): tiros con gran pegada (opcional: la 6ta bala del tambor hace critico garantizado o perfora un poco de armadura).

### [Q] -- Tiro de Polvora / Ricochet Shot
- **Idea / Mecanica**: Disparo en linea que explota en un segundo estallido al final del recorrido o al chocar contra la baranda del puente (guiño directo al Q de Graves).

### [W] -- Cortina de Humo / Polvareda
- **Idea / Mecanica**: Lanza un frasco de polvora que crea una zona de humo/polvo ralentizando enemigos y reduciendo visibilidad.

### [E] -- Desenfunde Rapido / Quickdraw Dash
- **Idea / Mecanica**: Dash corto tactico que recarga balas / resetea el basico y otorga armadura temporal para aguantar peleas de rango medio.

### [R] Definitiva -- Calibre Pesado / High Noon Blast
- **Idea / Mecanica**: Disparo masivo de revolver en linea que explota en cono detras del primer campeon impactado y empuja a Berso ligeramente hacia atras por el retroceso.

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `AA -> E (reset) -> Q (rebote en baranda) -> AA -> R`.
- **Sinergias en 3v3**: Excelente con `Walldo` o `Catch-o` que fijan al objetivo en su rango medio optimo.
- **Debilidades / Contrajuego**: Out-rangeado por `Kitena` o magos de poke (`Rick`, `Pyra`) si no puede cerrar distancia con `E`.
