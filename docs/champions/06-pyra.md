# Pyra -- Ember Sorceress / Hechicera de la Brasa

- **ID / Estado**: `ChampionId::Pyra` (`5`) | `En Diseno (Rig 3D + Stats Base implementados)`
- **Rol Principal / Secundario**: `BurstMage` / `Combo Mage`
- **Recurso**: `Mana` (`440` max)
- **Estilo de Ataque**: `Ranged` (`8.20m`, proyectil `FireBolt` vel `22.0`) -- Arma: `FlameOrb`
- **Dificultad**: `Media - Alta`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Hechicera femenina sensual de la fantasia que encadena combos de fuego cuyo **orden** altera la reaccion elemental (stun, propagacion o detonacion).
- **Direccion Visual**: Mujer sexy clasica de fantasia (silueta femenina estilizada, vestimenta ignea con aberturas/detalles dorados y cabello flameante) manteniendo el estilo low-poly OSRS-HD limpio.
- **Silueta y Paleta**: `height_scale: 0.96`, `body_width: 0.86`, naranja brasa (`[224, 88, 36]`) con acento amarillo llama (`[255, 214, 76]`), orbe de fuego flotante.
- **Voz Generativa (Murmullo)**: Registro agudo y energico (`F0 = 262 Hz`).

---

## 2. Estadisticas Base Actuales (`champions/mod.rs`)

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `545` / `1.2/s` | Vida base mas baja (glass cannon) |
| Mana / Regen | `440` / `4.8/s` | Amplio pool de mana |
| AD / AP Base | `52` / `40` | Alto AP base |
| Armadura / MR | `22` / `30` | Muy vulnerable a dives fisicos |
| Vel. Ataque / Windup | `0.72` / `0.24s` | |
| Rango AA / Proyectil | `8.20m` / `(22.0, FireBolt)` | |
| Vel. Movimiento / Radio | `6.10` / `0.56m` | `ghosted_passive: false` |

---

## 3. Kit de Habilidades (En Diseno -- Vuelta Original sobre Brand)

### Vuelta Original: "Alquimia de Combustión" (Brasas en el Suelo + Orden de Combo)
Para que no sea solo "Brand mujer", ademas de la marca de fuego sobre enemigos, las habilidades de Pyra **interactuan con charcos de brasa/ceniza** que deja en el puente:
- **En vez de depender solo de 2 enemigos pegados**, Pyra puede usar sus propias brasas del suelo como **conductores** para propagar fuego, asegurar el `Stun` o hacer rebotar su `R` incluso en `1v1`!

### [P] Pasiva -- Brasa Viva / Living Ember
- **Idea / Mecanica**: Cada habilidad aplica `Encendido` (`4.0s`, pequeno DoT) **y** si el objetivo ya tenia `Encendido`, el **orden** desbloquea un efecto bonus distinto por habilidad. Ademas, al detonar `2` reacciones sobre un mismo enemigo, deja un **Foco de Brasa** en el suelo por `5.0s`.

### [Q] -- Lanza Ignea / Ignition Bolt
- **Idea / Mecanica**: Skillshot lineal rapido de fuego.
  - **Bonus si el objetivo ya esta `Encendido`**: lo **Stunea (`1.35s`)** y aviva las brasas cercanas.

### [W] -- Pilar de Ceniza / Cinder Pillar
- **Idea / Mecanica**: Zona circular con leve retardo que explota en columna de fuego y deja un **charco de ceniza caliente (`4.0s`)**.
  - **Bonus si el objetivo ya esta `Encendido`**: `+25%` dano y el charco ralentiza (`25% Slow`).

### [E] -- Avivar / Fan the Flames (Vuelta original!)
- **Idea / Mecanica**: Onda de calor dirigida que puede castearse sobre **un enemigo O sobre un charco de ceniza (`W`)**:
  - Sobre enemigo `Encendido`: propaga `Encendido` en area alrededor.
  - Sobre un charco de ceniza (`W`): lo **consume en una rafaga de viento ardiente** que empuja levemente hacia afuera y extiende el alcance de propagacion de fuego a todo el pasillo.

### [R] Definitiva -- Esfera Incandescente / Pyroclasm Bounce
- **Idea / Mecanica**: Bola de fuego que rebota hasta `5` veces entre campeones enemigos **y tambien puede rebotar contra los Focos de Brasa / charcos de `W` de Pyra** (habilitando combos de `W -> R` en duelos `1v1` donde Brand normalmente perderia rebotes).

---

## 4. Combos, Sinergias y Contrajuego
- **Combo Pick / Stun rapido**: `E -> Q (Stun 1.35s) -> W (garantizado + charco)`.
- **Combo Area Teamfight**: `W -> E (propaga + rafaga) -> R (rebota entre enemigos y charcos)`.
- **Combo Duelo 1v1 (vuelta original)**: `W (charco) -> Q (Stun) -> R (rebota entre el rival y el charco de W)`.
- **Debilidades / Contrajuego**: Sin movilidad propia y muy fragil (`545 HP`); si falla `Q` pierde su unica herramienta de peel.
