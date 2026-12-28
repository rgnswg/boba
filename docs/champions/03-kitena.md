# Kitena (ex-Sylva) -- Frostwood Ranger / Reina del Kiteo

- **ID / Estado**: `ChampionId::Kitena` (`3`) | `Implementado (Kit Completo + Rework visual femenino)`
- **Rol Principal / Secundario**: `Marksman` / `Kiting Carry`
- **Recurso**: `Mana` (`320` max)
- **Estilo de Ataque**: `Ranged` (`8.60m`, proyectil `FrostArrow` vel `26.0`) -- Arma: `FrostBow`
- **Dificultad**: `Media - Alta`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Clasica arquera femenina sensual de la fantasia cuya razon de existir es kitearte eternamente hacia atras mientras nunca logras tocarla.
- **Guino / Tono Meta**: Nombre en honor al verbo *kitear* — arquetipo clasico de heroina estilizada de RPG/MOBA con arco, llevada al estilo low-poly OSRS-HD con silueta femenina marcada.
- **Silueta y Paleta**: `height_scale: 0.98`, `body_width: 0.84` (silueta femenina estilizada con corse azul glacial, hombros descubiertos, minifalda de batalla, botas altas y cabello largo plateado), azul glacial (`[52, 138, 198]`) con acentos claros (`[214, 238, 255]`) y arco curvo elegante.
- **Voz Generativa (Murmullo)**: Registro alto, corto y aireado (`F0 = 238 Hz`, `"hm"`, `"hya!"`).

---

## 2. Perfil de Poder y Estadisticas Base
- **Fortalezas clave**:
  - Mayor rango sostenido de ataque basico (`8.60m`) + `15%` critico base.
  - Kiting supremo: `W` escarcha en cono, su pasiva suma `+15%` de dano contra objetivos escarchados, y `E` enraiza mientras salta hacia atras.
  - Iniciacion semi-global (`55m`) con `R` cuyo `Stun` escala hasta `2.4s` con la distancia.
- **Debilidades / Ventanas de castigo**:
  - Muy fragil (`560 HP`, `26 Armor`): cualquier error sin `E` disponible es fatal.
  - El salto trasero de `E` **no cruza muros**: arrinconada contra la baranda pierde la distancia de escape.
  - `Q` exige acumular `4` cargas previas con basicos para alcanzar el tope de `+49% AS`.

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `560` / `1.3/s` | Fragil; recompensa posicionamiento limpio |
| Mana / Regen | `320` / `3.8/s` | Permite poke constante con `W` si cuida `E`/`R` |
| AD / AP Base | `62` / `0` | Escala multiplicativamente con AS, Crit (`15%`) y Pasiva |
| Armadura / MR | `26` / `30` | Baja armadura contra divers fisicos |
| Vel. Ataque / Windup | `0.92` / `0.20s` | Windup rapido ideal para orb-walking |
| Rango AA / Proyectil | `8.60m` / `(26.0, FrostArrow)` | Mayor rango del roster |
| Vel. Movimiento / Radio | `6.10` / `0.58m` | Hitbox compacta para esquivar skillshots |

---

## 3. Kit de Habilidades

### [P] Pasiva -- Tiro Escarchado / Frost Shot
- **Resumen**: Los ataques basicos infligen `+15%` de dano total contra objetivos afectados por `KitenaFrost` (aplicado por `W` o el splash de `R`). Ademas, cada basico fuera de `Q` acumula `Concentracion` (`1..4` cargas por `5.0s`).
- **Feedback visual / HUD / Audio**: Cargas `0..4` en el icono `P` del HUD; cuerda pulsada Karplus-Strong en cada flecha.

### [Q] -- Concentracion / Ranger's Focus
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `30` | `6.0s` | `0.00s` | `Self` | `Free` | `None` | `false` |
- **Efecto**: Consume las cargas de Concentracion (`1..4`) para ganar durante `4.0s` `+25% + 6% por carga` de Velocidad de Ataque (`+31%` a `+49% AS`) y `+18% AD` de dano fisico bonus por flecha.

### [W] -- Descarga en Abanico / Volley
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `45` | `6.5s` | `0.14s` | `12.0m` | `Free` | `Cone (12m, +/-24 deg)` | `false` |
- **Efecto**: Dispara `7` flechas de escarcha (`vel 26.0`) compartiendo `group_id` (maximo `1` impacto por objetivo). Inflige `65 + 75% AD` (`Physical`) y aplica `KitenaFrost` (`30% Slow`).

### [E] -- Red Evasiva / Evasive Net
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `50` | `10.5s` | `0.08s` | `9.0m` | `Free` | `Line (9m, 1.20m)` | `true` |
- **Efecto**: Dispara una red (`vel 22.0`) que inflige `60 + 50% AP` (`Magic`) y aplica `1.10s Root` al primer enemigo, mientras Kitena salta `4.2m` hacia atras (`vel 18.0`, no cruza muros).
- **Edge Cases**: Al retroceder limpia el bloqueo de ataque basico para no volver caminando hacia el enemigo.

### [R] Definitiva -- Flecha de Cristal / Enchanted Crystal Arrow
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `90` | `36.0s` | `0.22s` | `55.0m` | `Free` | `Line (24m vis, 1.90m)` | `false` |
- **Efecto**: Dispara una flecha gigante (`vel 24.0`, atraviesa minions y estructuras, solo golpea **campeones enemigos**).
  - **Impacto directo**: `185 + 80% AD` (`Magic`) y `Stun` de `0.80s` a `2.40s` escalando con distancia (`max a 35m+`).
  - **Splash (`3.3m`)**: `50%` dano magico y `KitenaFrost` (`35% Slow` por `2.5s`).

---

## 4. Combos y Expresion de Habilidad
- **Combo Poke + Pasiva**: `W -> AA -> AA` -- Aplica Escarcha desde `12m` para activar `+15%` dano y juntar cargas de `Q`.
- **Combo DPS Maximo**: `(4x AA) -> W -> Q -> Orb-walk AA` -- Superpone `+49% AS`, `+18% AD` y `+15%` contra Escarcha.
- **Combo Self-Peel**: `E (al diver) -> W -> Q -> AA` -- Gana `4.2m` de espacio, clava `1.1s Root` y encadena `30% Slow`.
- **Combo Pick Lejano**: `R (>25m desde fog) -> avanzar -> W -> AA -> E -> AA`.

---

## 5. Sinergias de Equipo (3v3 ARAM y 5v5)
- **Walldo**: Protege a Kitena con su `W` (Postura de Muralla) y encadena `Walldo R` con `Kitena R` para ~`3.4s` de CC total.
- **Mongo**: `Kitena R/E` aseguran `Mongo Q1`; Mongo puede saltar con `W` a Kitena y patear divers con `R`.
- **Composicion ideal**: `Front-to-Back` o `Pick / Kite`.

---

## 6. Matchups y Contrajuego
- **Fuerte contra**: Juggernauts y tanques lentos sin salto a muros (`Pat'hovic`, `Catch-o`, `Walldo` sin `R`).
- **Sufre contra**: Divers con doble gap-closer (`Mongo`, `Jester`) que siguen despues de su `E`.
- **Como jugarle en contra**: Forzar su `E` antes de gastar tu segundo dash, y retroceder a un arbusto durante los `4.0s` de su `Q`.

---

## 7. Notas de Implementacion (`boba-sim` / `boba-client`)
- Archivo sim: `crates/boba-sim/src/champions/kitena.rs`.
- Tests cubiertos en `world/tests.rs`: `kitena_w_volley_hits_once_per_target_and_e_roots_and_r_stuns`.
