# Rick (ex-Zephyr) -- The Infinite Hat Mage / El Mago del Sombrero Infinito

- **ID / Estado**: `ChampionId::Rick` (`6`) | `Implementado (Kit Completo + Rig 3D Sombrero Creciente + Confetis)`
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
| HP / Regen | `470` / `1.1/s` | Glass cannon extremo: muere rapido si lo enganchan |
| Mana / Regen | `460` / `5.0/s` | Mayor mana y regeneracion del roster |
| AD / AP Base | `50` / `42` | Escalado infinito moderado (+0.5 AP minion Q / +1 AP campeon) |
| Armadura / MR | `18` / `26` | Muy fragil ante cualquier engage |
| Vel. Ataque / Windup | `0.72` / `0.24s` | |
| Rango AA / Proyectil | `8.20m` / `(22.0, StormOrb)` | |
| Vel. Movimiento / Radio | `6.00` / `0.58m` | `ghosted_passive: false` |

---

## 3. Kit de Habilidades (Implementado)

### [P] Pasiva -- Sabiduria Sin Limites
- **Efecto**: Ejecutar minions con `Q` otorga `+0.5 AP` permanente; golpear campeones con habilidades otorga `+1.0 AP` permanente.
- **Easter Egg (no mencionado en tooltips)**: Cada ejecucion con `R` hace crecer sutilmente la altura del sombrero (`+12%` por kill con `R`), dispara una lluvia de confetis multicolores y hace aparecer un espantasuegras en la boca de Rick que sopla entre 1 y 3 veces.

### [Q] -- Rayo Arcano / Arcane Bolt
- **Efecto**: Proyectil lineal con estela arcana que atraviesa hasta `2` objetivos (`80 + 65% AP` magico); otorga `+0.5 AP` al ejecutar minions y `+1.0 AP` al golpear campeones.

### [W] -- Meteorito Arcano / Arcane Drop
- **Efecto**: Zona circular (`2.4m`) con retardo de `0.95s` que inflige `115 + 100% AP` magico.

### [E] -- Portal Hipnotico / Hypnotic Portal
- **Efecto**: Abre un portal violeta giratorio con anillos hipnoticos (`3.6m`, `3.5s`) que aplica un **55% Slow** continuo a los enemigos dentro (sin stun).

### [R] Definitiva -- El Gran Final
- **Efecto**: Proyectil dirigido (*point-and-click*) con estela arcana (`175 + 75% AP` magico, hasta **2x** segun vida faltante). Al ejecutar, dispara confetis multicolores + espantasuegras (1-3 soplidos) + crecimiento secreto del sombrero.

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `E (Jaula) -> W (en el centro/borde) -> Q -> R (Ejecucion + Confeti)`.
- **Sinergias en 3v3**: `Walldo` o `Catch-o` empujan/arrastran enemigos contra las paredes de la jaula `E`.
- **Debilidades / Contrajuego**: Sin movilidad, muy fragil y depende de acertar `E` o tener frontline; asesinos como `Jester` o divers como `Mongo` lo castigan si gasta la jaula.
