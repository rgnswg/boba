# Mongo -- Monk of the Bridge / Monje del Puente

- **ID / Estado**: `ChampionId::Mongo` (`0`) | `Implementado (Kit Completo)`
- **Rol Principal / Secundario**: `Fighter` / `Assassin-Diver`
- **Recurso**: `Energia Marcial` (`200` max, regeneracion rapida + devolucion por pasiva)
- **Estilo de Ataque**: `Melee` (`1.15m`) -- Arma: `MonkStaff`
- **Dificultad**: `Alta`

---

## 1. Fantasia, Tono OSRS y Silueta Visual
- **Fantasia en 1 frase**: Artista marcial hiper-movil que entra con precision quirurgica, reposiciona aliados y enemigos y convierte las paredes del puente en sentencias de muerte.
- **Guino / Parodia OSRS**: Monje guerrero de Lumbridge que cobraba peaje espiritual en el puente hasta que armaron un 3v3 encima.
- **Silueta y Paleta**: `height_scale: 1.00`, `body_width: 1.00`, tunica carmesi (`[195, 58, 48]`) con rebordes dorados (`[238, 185, 62]`), cinta en la frente y baston largo en diagonal.
- **Voz Generativa (Murmullo)**: Baritono calmo y seco (`F0 = 136 Hz`), resonancia de pecho/madera (`"hmmm"`, `"huah!"`).

---

## 2. Perfil de Poder y Estadisticas Base
- **Fortalezas clave**:
  - Movilidad de doble salto (`Q1->Q2` sobre enemigos + `W` sobre aliados) capaz de cruzar muros.
  - Ejecucion porcentual por vida faltante en `Q2` y desplazamiento de alto impacto en `R` (bowling + stun contra muro).
  - Energia practicamente infinita si intercala ataques basicos entre habilidades.
- **Debilidades / Ventanas de castigo**:
  - Si falla `Q1` (bloqueable por minions y tanques), pierde casi toda su presion de entrada.
  - `W` requiere un aliado vivo o lanzarse sobre si mismo (no permite saltar al suelo vacio).
  - Si gasta `Q2` y `W` ofensivamente sin cerrar la kill, queda vendido en melee con `650 HP`.

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `650` / `1.8/s` | Luchador agil, menos resistente que Valkor |
| Energia / Regen | `200` / `12.0/s` | Regeneracion rapida; obliga a intercalar basicos |
| AD / AP Base | `68` / `0` | Alto AD base para presionar temprano |
| Armadura / MR | `36` / `32` | Estandar de bruiser melee |
| Vel. Ataque / Windup | `0.85` / `0.22s` | Escala fuerte con el `+40% AS` de la pasiva |
| Rango AA / Proyectil | `1.15m` / `None` | Melee corto e isotropico |
| Vel. Movimiento / Radio | `6.40` / `0.65m` | `ghosted_passive: false` |

---

## 3. Kit de Habilidades

### [P] Pasiva -- Flujo Marcial / Martial Flow
- **Resumen**: Tras lanzar cualquier habilidad, los proximos `2` ataques basicos en `4.0s` ganan velocidad de ataque y restauran energia.
- **Reglas exactas y numeros**: Aplica `MongoFlurry` (`2` cargas, `+40% Attack Speed`, `4.0s`). Cada basico consume 1 carga y restaura `+18` energia. Lanzar otra habilidad refresca a `2` cargas.
- **Feedback visual / HUD / Audio**: Contador `0..2` en el icono `P` del HUD; golpe seco de baston de madera (`HitMeleeWood`).

### [Q] -- Onda Resonante / Sonic Wave & Resonating Strike
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `40` (Q1) / `0` (Q2) | `6.0s` | `0.14s` | `11.5m` (Q1) / `14.0m` (Q2) | `Free` | `Line (12m, 1.10m)` + anillo Q2 (`14m`) | `Q2: true` |
- **Efecto**:
  - **Q1**: Proyectil lineal (`vel 23.0`, radio `0.55m`) al primer enemigo. Inflige `75 + 65% AD` (`Physical`) y aplica `MongoQMark` por `3.5s`, revelando al objetivo y habilitando `Q2`.
  - **Q2 (Recast)**: Si el objetivo marcado sigue vivo dentro de `14.0m`, Mongo vuela hacia el (`vel 28.0`, cruza muros) e inflige `70 + 65% AD + 10% Vida Faltante` (`Physical`).
- **Edge Cases**: Si el objetivo marcado muere antes del recast, `prune_invalid_recasts` limpia la ventana inmediatamente y nunca dispara un `Q1` gratuito accidental.

### [W] -- Salvaguarda / Safeguard
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `35` | `8.5s` | `0.00s` | `8.5m` | `AllyUnitOrSelf` | `Targeted (9m)` | `true` |
- **Efecto**:
  - **Sobre si mismo (`Alt+W` o cursor encima)**: Escudo de `105 + 50% AP + 6% Max HP` por `2.5s` sin desplazarse.
  - **Sobre campeon o minion aliado**: Salta al aliado (`vel 24.0`, cruza muros) y ambos reciben el escudo por `2.5s`.
- **Edge Cases**: Al escapar hacia un aliado limpia `attack_target` para evitar que Mongo camine de vuelta hacia el enemigo.

### [E] -- Tempestad / Tempest
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `35` | `7.0s` | `0.08s` | `3.8m` | `Free` | `SelfCircle (3.80m)` | `false` |
- **Efecto**: Golpe radial que inflige `80 + 60% AD` (`Magic`) a todos los enemigos en `3.8m` y aplica `35% Slow` durante `2.5s`.
- **Edge Cases**: Dano magico mixto para castigar enemigos que acumulan solo Armadura.

### [R] Definitiva -- Patada del Dragon / Dragon's Rage
| Costo | CD Base | Cast Windup | Rango | Regla de Target | Indicador | Movimiento |
|---|---|---|---|---|---|---|
| `0` | `32.0s` | `0.16s` | `3.4m` | `EnemyChampion` | `Targeted (4m)` | `false` |
- **Efecto**: Patea a un campeon enemigo `8.5m` hacia atras (`vel 22.0`, `Airborne`), infligiendo `165 + 110% AD` (`Physical`).
  - **Bowling**: Otros enemigos golpeados por el cuerpo lanzado reciben `120 + 80% AD` (`Physical`) y `0.80s Airborne`.
  - **Wall-Slam**: Si la victima choca contra un muro durante el vuelo, sufre `+75` dano fisico extra y `1.10s Stun` (`WALL SLAM!`).
- **Edge Cases**: Solo seleccionable sobre campeones enemigos (o Dummy en Sandbox), nunca minions ni estructuras. Si el objetivo sale de rango durante el windup de `0.16s`, el enfriamiento se reembolsa.

---

## 4. Combos y Expresion de Habilidad
- **Combo Basico (Skirmish)**: `Q1 -> Q2 -> AA -> E -> AA -> AA` -- Usa el slow de `E` para conectar los basicos acelerados de Flujo Marcial y recuperar `36+` energia.
- **Combo Dive & Escape**: `Q1 -> Q2 -> E -> AA -> W (a minion/aliado atras)` -- Tradeo corto seguro con doble escudo.
- **Combo Avanzado (Wall-Slam / Bowling)**: `Q1 -> Q2 -> posicionarse en angulo -> R (contra baranda del puente o hacia el backline enemigo) -> E`.
- **Combo Ejecucion Max-Burst**: `Q1 -> acercarse caminando/W -> R -> E -> Q2` -- Deja `Q2` al final para maximizar el `+10%` de vida faltante.

---

## 5. Sinergias de Equipo (3v3 ARAM y 5v5)
- **Valkor**: Valkor inicia con `R` y le da a Mongo un ancla segura para entrar con `W` (doble escudo) guardando `Q1` a quemarropa.
- **Sylva**: `Sylva R` o `E` regalan `Q1` directo; en defensa, Mongo usa `W` sobre Sylva y patea con `R` a cualquier diver.
- **Composicion ideal**: `Dive / Pick / Skirmish`.

---

## 6. Matchups y Contrajuego
- **Fuerte contra**: Carries y magos inmoviles cerca de las paredes del puente (`Sylva` sin `E`, `Pyra`, `Zephyr`).
- **Sufre contra**: CC instantaneo apenas aterriza con `Q2` (`Valkor Q`) y oleadas grandes de minions que bloquean `Q1`.
- **Como jugarle en contra**: Pararse detras de minions contra `Q1`, evitar los bordes del puente cuando tiene `R`, y castigarlo con CC en su trayectoria recta de `Q2`.

---

## 7. Notas de Implementacion (`boba-sim` / `boba-client`)
- Archivo sim: `crates/boba-sim/src/champions/mongo.rs`.
- Tests cubiertos en `world.rs`: `mongo_full_combo_q1_q2_w_e_r`, `mongo_w_and_r_strict_targeting_rules`, `mongo_q2_recast_respects_max_range`, `mongo_q_kill_clears_recast_and_prevents_cd_reset_spam`, `dash_away_clears_basic_attack_lock`.
