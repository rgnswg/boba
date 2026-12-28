# Rick (ex-Zephyr) -- The Infinite Hat Mage / El Mago del Sombrero Infinito

- **ID / Estado**: `ChampionId::Zephyr` -> renombrar a `Rick` (`6`) | `En Diseno (Rig 3D + Stats Base implementados)`
- **Rol Principal / Secundario**: `ControlMage` / `Scaling Burst Mage`
- **Recurso**: `Mana` (`460` max)
- **Estilo de Ataque**: `Ranged` (`8.20m`, proyectil `StormOrb` vel `22.0`) -- Arma: **Cetro Azul** (`StormStaff`)
- **Dificultad**: `Media`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: El mago clasico de libro (Merlín / Gandalf) con escalado infinito de poder... donde **su sombrero se vuelve absurdamente mas alto** a medida que acumula stacks, y su definitiva explota en **confetis multicolores** al ejecutar.
- **Direccion Visual (Rework)**:
  - **Barba blanca larga**, **pelo blanco**, tunica larga de mago, **sombrero puntiagudo clasico** y **cetro azul** brillante.
  - **Mecanica visual de escalado (Hat Scaling)**: cada cierto umbral coherente de stacks de su pasiva infinita (ej. cada `+15` stacks o cada `+20%` de AP escalado), el cono del sombrero en el rig 3D crece verticalmente (con un cap visual razonable o deliciosamente ridiculo en late game).
  - **VFX de Ejecucion en R**: cuando la definitiva mata a un campeon enemigo, estalla una lluvia de **confetis de muchos colores** (y opcionalmente un sonidito festivo breve), por mas fuera de tono/ridiculo que quede en medio de una pelea seria.
- **Silueta y Paleta**: `height_scale: 1.02`, `body_width: 0.94`, azul/indigo clasico de mago (`[62, 82, 188]`), barba y cabello blanco (`[238, 240, 244]`), cetro azul celeste (`[112, 218, 255]`).
- **Voz Generativa (Murmullo)**: Tenor resonante y sabio (`F0 = 158 Hz`).

---

## 2. Estadisticas Base Actuales (`champions/mod.rs`)

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `550` / `1.2/s` | |
| Mana / Regen | `460` / `5.0/s` | Mayor mana y regeneracion del roster |
| AD / AP Base | `50` / `42` | Mayor AP base del roster + escalado infinito |
| Armadura / MR | `22` / `30` | |
| Vel. Ataque / Windup | `0.72` / `0.24s` | |
| Rango AA / Proyectil | `8.20m` / `(22.0, StormOrb)` | |
| Vel. Movimiento / Radio | `6.00` / `0.58m` | `ghosted_passive: false` |

---

## 3. Kit de Habilidades (En Diseno -- Arquetipo Veigar + Humor Meta)

### [P] Pasiva -- Sabiduria Sin Limites / Infinite Hat Scaling
- **Idea / Mecanica**: Golpear campeones enemigos con habilidades o rematar unidades con `Q` otorga acumulaciones permanentes de AP (`+1` por golpe / `+5` por kill o asistencia), sin techo maximo.
- **Regla Visual del Sombrero**: El largo del sombrero en el rig escala proporcionalmente con los stacks (`hat_scale = 1.0 + floor(stacks / 15) * 0.18`), permitiendo que aliados y enemigos **vean a simple vista** que tan feedeado esta Rick.

### [Q] -- Rayo Arcano / Arcane Bolt
- **Idea / Mecanica**: Proyectil lineal que atraviesa hasta `2` objetivos; si mata a un minion o campeon, otorga cargas extra de la pasiva.

### [W] -- Meteorito de Sombrero / Arcane Drop
- **Idea / Mecanica**: Zona circular con retardo marcado (`~1.0s`) que cae del cielo con enorme escalado de AP (facil de esquivar solo, letal dentro de `E`).

### [E] -- Jaula de Runas / Event Horizon
- **Idea / Mecanica**: Tras un breve aviso (`0.5s`), levanta un **anillo magico** en el suelo durante `3.0s`; cualquier enemigo que intente cruzar el borde queda **Stuneado (`1.5s`)** y su dash se corta (control de zona puro estilo Veigar en el puente ARAM).

### [R] Definitiva -- El Gran Final / Confetti Execution
- **Idea / Mecanica**: Proyectil dirigido (*point-and-click*) de burst magico masivo cuyo dano escala con la **vida faltante** del objetivo enemigo (ejecucion pura estilo Veigar).
- **Efecto Especial de Kill**: Si `R` mata al objetivo, dispara una **explosion de confetis multicolores** sobre el cadaver.

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `E (Jaula) -> W (en el centro/borde) -> Q -> R (Ejecucion + Confeti)`.
- **Sinergias en 3v3**: `Walldo` o `Catch-o` empujan/arrastran enemigos contra las paredes de la jaula `E`.
- **Debilidades / Contrajuego**: Sin movilidad, muy fragil y depende de acertar `E` o tener frontline; asesinos como `Jester` o divers como `Mongo` lo castigan si gasta la jaula.
