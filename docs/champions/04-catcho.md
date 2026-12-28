# Catch-o (ex-Krag) -- El Enganchador / The Rust Catcher

- **ID / Estado**: `ChampionId::Catcho` (`2`) | `Implementado (Kit Completo + Rig 3D Automaton)`
- **Rol Principal / Secundario**: `Catcher` / `Tank`
- **Recurso**: `Mana` (`320` max)
- **Estilo de Ataque**: `Melee` (`1.25m`) -- Arma: `CleaverHook` (brazo/garra mecanica con cadena)
- **Dificultad**: `Media`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Robot beisbolista petiso, regordete y cuadradoso (catcher de acero cepillado con gorra hacia atras y guante gigante de beisbol) que te engancha y te obliga a pelearle.
- **Guino / Tono Meta**: Juego de palabras triple: **"Cacho"** (nombre argentino) + *Catch* (gancho) + *Catcher* (receptor de beisbol). Acero limpio/cromado con pechera azul marino y roja, gorra puesta al reves y guante de cuero gigante — cero oxido amarillo, cero clon de Blitzcrank.
- **Silueta y Paleta**: `height_scale: 0.90`, `body_width: 1.24`, acero cepillado (`[174, 184, 196]`) con azul marino (`[52, 74, 114]`) y rojo beisbol (`[198, 56, 52]`), cabeza cuadrada con visor celeste y gorra hacia atras, guante gigante de beisbol en la izquierda y garra mecanica en la derecha.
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

## 3. Kit de Habilidades (Implementado)

### [P] Pasiva -- Chatarra Remachada / Scrap Plating
- **Efecto**: Al inmovilizar a un campeon enemigo (`Q`, `W` o `E`), Catch-o obtiene un escudo de chatarra (`85 + 8% Vida Max` por `3.2s`, enfriamiento interno de `6.0s`).

### [Q] -- Gancho de Taller / Rust Hook
- **Stats**: `65 Mana` | `11.0s CD` | `0.16s` cast | `13.5m` alcance | `Line`
- **Efecto**: Lanza un gancho mecanico (`vel 25.0`) que inflige `85 + 75% AD` (`Magic`), aplica `0.55s Stun` y **arrastra completamente** al primer enemigo golpeado justo enfrente de Catch-o.

### [W] -- Cebo de Chatarra / Scrap Bait
- **Stats**: `50 Mana` | `9.5s CD` | `0.08s` cast | `5.5m` alcance | `EnemyUnit` (point-and-click)
- **Efecto**: Inflige `50 + 40% AD` (`Magic`) y **Provoca (`Taunt`)** al objetivo enemigo durante `1.35s`, obligandolo a caminar y atacar basicamente a Catch-o sin poder lanzar habilidades.

### [E] -- Golpe de Piston / Piston Slam
- **Stats**: `40 Mana` | `7.0s CD` | `0.0s` cast | `Self` (reseteo de ataque basico)
- **Efecto**: Reinicia el ataque basico y potencia el siguiente golpe (`4.5s`) para infligir `+55 + 50% AD` (`Physical`) extra y levantar **Por los Aires (`Airborne`)** durante `0.85s`.

### [R] Definitiva -- Cortocircuito / Static Overdrive
- **Stats**: `90 Mana` | `34.0s CD` | `0.15s` cast | `5.2m` radio | `SelfCircle`
- **Efecto**: Estallido electromagnetico alrededor de Catch-o que **rompe escudos enemigos**, inflige `160 + 70% AP + 60% AD` (`Magic`) y **Silencia (`Silence`)** durante `1.25s`.

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `Q (Hook) -> W (Taunt) -> AA -> E` para borrar un carry fuera de posicion.
- **Sinergias en 3v3**: Brutal con `Pyra`, `Rick` o `Berso` para ejecutar al objetivo enganchado antes de que termine el `Taunt`.
- **Debilidades / Contrajuego**: Ocultarse detras de los minions del puente; si falla `Q`, queda expuesto con enfriamiento largo.
