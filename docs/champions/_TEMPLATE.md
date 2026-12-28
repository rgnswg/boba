# [Nombre] -- [Title EN / Titulo ES]

- **ID / Estado**: `ChampionId::Nombre` | `[Concepto | En Diseno | Implementado]`
- **Rol Principal / Secundario**: `[Fighter | Tank | Catcher | Marksman | BurstMage | ControlMage | Assassin | Support | Juggernaut]`
- **Recurso**: `[Mana | Energia Marcial | Sin Recurso]`
- **Estilo de Ataque**: `[Melee | Ranged]` -- Arma: `[WeaponStyle]`
- **Dificultad**: `[Baja | Media | Alta]`

---

## 1. Fantasia, Tono OSRS y Silueta Visual
- **Fantasia en 1 frase**: Que se siente jugar este campeon cuando sale todo bien.
- **Guino / Parodia OSRS**: Referencia seca al mundo low-poly clasico sin romper la seriedad competitiva.
- **Silueta y Paleta**: `height_scale`, `body_width`, colores primario/acento RGB, rasgo distintivo desde camara isometrica.
- **Voz Generativa (Murmullo)**: Registro (`F0` Hz), timbre (seco, yelmo metalico, aireado, eco de cripta) y actitud de los murmullos al moverse/castear.

---

## 2. Perfil de Poder y Estadisticas Base
- **Fortalezas clave**:
  - (Punto 1)
  - (Punto 2)
- **Debilidades / Ventanas de castigo** (obligatorio para mantener contrajuego):
  - (Punto 1)
  - (Punto 2)

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `000` / `0.0/s` | |
| Recurso / Regen | `000` / `0.0/s` | |
| AD / AP Base | `00` / `0` | |
| Armadura / MR | `00` / `00` | |
| Vel. Ataque / Windup | `0.00` / `0.00s` | |
| Rango AA / Proyectil | `0.00m` / `None o (vel, visual)` | |
| Vel. Movimiento / Radio | `0.00` / `0.00m` | `ghosted_passive: false` |

---

## 3. Kit de Habilidades

### [P] Pasiva -- [Nombre ES] / [Name EN]
- **Resumen**:
- **Reglas exactas y numeros**:
- **Feedback visual / HUD / Audio**:

### [Q] -- [Nombre ES] / [Name EN]
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `00` | `0.0s` | `0.00s` | `0.0m` | `Free / EnemyUnit / EnemyChampion / AllyUnitOrSelf` | `Line / Cone / CircleAoe / SelfCircle / Targeted / None` | `true/false` |
- **Efecto**:
- **Escalado y Tipo de Dano**: (`Physical` / `Magic` / `True`)
- **Edge Cases** (input buffer, interrupcion por CC, muros, recasts):

### [W] -- [Nombre ES] / [Name EN]
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `00` | `0.0s` | `0.00s` | `0.0m` | `Free` | `None` | `false` |
- **Efecto**:
- **Escalado y Tipo de Dano**:
- **Edge Cases**:

### [E] -- [Nombre ES] / [Name EN]
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `00` | `0.0s` | `0.00s` | `0.0m` | `Free` | `None` | `false` |
- **Efecto**:
- **Escalado y Tipo de Dano**:
- **Edge Cases**:

### [R] Definitiva -- [Nombre ES] / [Name EN]
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `00` | `00.0s` | `0.00s` | `0.0m` | `Free` | `None` | `false` |
- **Efecto**:
- **Escalado y Tipo de Dano**:
- **Edge Cases**:

---

## 4. Combos y Expresion de Habilidad
- **Combo Basico (Pan y Manteca)**: `[Secuencia]` -- Cuando usarlo y que garantiza.
- **Combo de Tradeo / Corto**: `[Secuencia]` -- Como entrar y salir sin regalar vida.
- **Combo Avanzado / All-In**: `[Secuencia]` -- Posicionamiento, cancelacion de AA, muros o timing de recast.

---

## 5. Sinergias de Equipo (3v3 ARAM y 5v5)
- **Mejores aliados**:
  - **[Campeon A]**: Como encadenan sus habilidades.
  - **[Campeon B]**: ...
- **Composicion ideal**: `[Dive / Poke-Kite / Front-to-Back / Pick]`

---

## 6. Matchups y Contrajuego
- **Fuerte contra**: Que arquetipos sufren contra este kit.
- **Sufre contra**: Que herramientas lo frenan.
- **Como jugarle en contra**: Que debe esquivar o esperar el rival para ganarle el duelo.

---

## 7. Notas de Implementacion (`boba-sim` / `boba-client`)
- Buffs / estados nuevos (`BuffKind`, `ForcedMoveArrival`, `ZoneEffect`, `ProjectileEffect`).
- SFX / animacion (`AnimState`, `SfxId`, `VoiceProfile`).
- Tests unitarios deterministas obligatorios en `boba-sim`.
