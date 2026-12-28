# Catch-o (ex-Krag) -- El Enganchador / The Rust Catcher

- **ID / Estado**: `ChampionId::Krag` -> renombrar a `Catcho` (`2`) | `En Diseno (Rig 3D + Stats Base implementados)`
- **Rol Principal / Secundario**: `Catcher` / `Tank`
- **Recurso**: `Mana` (`320` max)
- **Estilo de Ataque**: `Melee` (`1.25m`) -- Arma: `CleaverHook` (brazo/garra mecanica con cadena)
- **Dificultad**: `Media`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Automaton rustico de taller con brazo de gancho que te arrastra de un tiron al medio de su equipo y te obliga a pelearle.
- **Guino / Tono Meta**: Juego de palabras con **"Cacho"** (nombre argentino) + *Catch*. Estetica **medio robotica / golem mecanico artesanal** (hierro remachado, engranajes, ojos luminosos tipo linterna), evitando que sea una copia obvia de Blitzcrank (menos robot brillante amarillo, mas constructo pesado de herreria/chatarra OSRS).
- **Silueta y Paleta**: `height_scale: 1.12`, `body_width: 1.14`, hierro verdoso/oxidado (`[88, 112, 74]`) con acento cobre/oxido (`[188, 92, 54]`), torso cuadrado de caldera y brazo-gancho asimetrico.
- **Voz Generativa (Murmullo)**: Registro muy grave, gutural y ligeramente metalico (`F0 = 82 Hz`).

---

## 2. Estadisticas Base Actuales (`champions/mod.rs`)

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `740` / `2.0/s` | Segunda vida base mas alta del roster |
| Mana / Regen | `320` / `3.2/s` | |
| AD / AP Base | `66` / `0` | |
| Armadura / MR | `42` / `34` | |
| Vel. Ataque / Windup | `0.70` / `0.26s` | |
| Rango AA / Proyectil | `1.25m` / `None` | Melee pesado |
| Vel. Movimiento / Radio | `5.90` / `0.76m` | Hitbox muy ancha (`ghosted_passive: false`) |

---

## 3. Kit de Habilidades (En Diseno)

### [P] Pasiva -- [Por definir]
- **Idea / Mecanica**: Escudo de chatarra o sobrecarga de engranajes al inmovilizar a un campeon enemigo.

### [Q] -- Gancho / Hook
- **Idea / Mecanica**: Proyectil lineal largo estilo Blitzcrank: al impactar al primer enemigo (minion o campeon), lo **arrastra completamente** hasta justo enfrente de Catch-o e inflige dano + micro-stun.

### [W] -- Cebo / Taunt Point-and-Click
- **Idea / Mecanica**: Habilidad *point-and-click* a corto/medio alcance que lanza un cebo/provocacion y **tauntea** (`Taunt`) al objetivo enemigo, obligandolo a caminar/atacar a Catch-o (ideal para asegurar el combo tras `Q` o cortar escapes).

### [E] -- [Por definir]
- **Idea / Mecanica**: *(Sugerencia: impulso de vapor / velocidad de movimiento corta para acomodar el angulo de `Q`, o golpe de piston que levanta `Airborne` al objetivo enganchado.)*

### [R] Definitiva -- [Por definir]
- **Idea / Mecanica**: *(Sugerencia: descarga electromagnetica / estallido de chatarra en area alrededor de Catch-o que silencia brevemente y rompe escudos.)*

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `Q (Hook) -> W (Taunt) -> AA -> E` para borrar un carry fuera de posicion.
- **Sinergias en 3v3**: Brutal con `Pyra`, `Rick` o `Berso` para ejecutar al objetivo enganchado antes de que termine el `Taunt`.
- **Debilidades / Contrajuego**: Ocultarse detras de los minions del puente; si falla `Q`, queda expuesto con enfriamiento largo.
