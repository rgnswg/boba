# Jester (ex-Nyx) -- The Bridge Harlequin / El Arlequin del Puente

- **ID / Estado**: `ChampionId::Jester` (`7`) | `Implementado (Kit Completo + Rig 3D Arlequin + Juguete a Cuerda + Clon R)`
- **Rol Principal / Secundario**: `Assassin` / `Trickster`
- **Recurso**: `Energia` (`200` max, `10.0/s`)
- **Estilo de Ataque**: `Melee` (`1.00m`) -- Arma: `TwinDaggers`
- **Dificultad**: `Alta`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Arlequin asesino tipo Shaco que juega con la mente del rival mediante engaños, invisibilidad corta y puñaladas por la espalda.
- **Direccion Visual**: Traje de arlequin/bufon low-poly OSRS con gorro de dos puntas con cascabeles, patron de rombos contrastados (purpura/carmesi o blanco/negro), sonrisa seca y dagas gemelas.
- **Silueta y Paleta**: `height_scale: 0.97`, `body_width: 0.88`, purpura sombra (`[112, 34, 72]`) con acento carmesi (`[232, 64, 118]`) y detalles crema/oro, dagas gemelas.
- **Voz Generativa (Murmullo)**: Registro medio-agudo seco, risita contenida (`F0 = 215 Hz`).

---

## 2. Estadisticas Base Actuales (`champions/mod.rs`)

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `590` / `1.5/s` | |
| Energia / Regen | `200` / `10.0/s` | |
| AD / AP Base | `66` / `0` | `10%` critico base |
| Armadura / MR | `28` / `32` | |
| Vel. Ataque / Windup | `0.90` / `0.18s` | Windup mas rapido del juego |
| Rango AA / Proyectil | `1.00m` / `None` | Melee ultra cerrado |
| Vel. Movimiento / Radio | `6.60` / `0.56m` | Campeon mas veloz del roster (candidato a `ghosted_passive: true`) |

---

## 3. Kit de Habilidades (Implementado -- Reliquia Truchada)

### [P] Pasiva -- Puñalada Trapera / Backstab
- **Idea / Mecanica**: Los ataques basicos y habilidades por la espalda del objetivo infligen dano critico reducido bonus (`+20% - 30%` dano).

### [Q] -- Engaño / Deceive
- **Idea / Mecanica**: Blink corto que cruza muros + invisibilidad breve (`~2.0s`) y potencia el siguiente ataque basico al salir del sigilo.

### [W] -- Habilidad de Bait (Reemplazo original de las cajas de Shaco -- 3 Sugerencias)
Elegir una de estas 3 opciones (todas son muy baratas de implementar en `boba-sim` y muy divertidas en ARAM):
1. **Opcion A -- "Reliquia Truchada / Fake Relic" (La mas meta para ARAM)**:
   - Jester coloca en el suelo una **Reliquia de Vida falsa** (visualmente identica a la real para el enemigo, con llama verde esmeralda; para aliados se ve violeta/marcada).
   - Cuando un enemigo la pisa intentando curarse, explota en humo/risas, inflige dano magico, aplica **`Fear` (`1.2s`)** y revela/marca al objetivo para el burst de Jester.
2. **Opcion B -- "Fingir Muerte / Play Dead"**:
   - Al activarla (o al recibir el proximo golpe dentro de `1.5s`), Jester deja caer un **cuerpo falso con animacion y sonido de muerte** mientras el verdadero Jester queda invisible `1.5s` con velocidad de movimiento para apuñalar por la espalda o escapar.
3. **Opcion C -- "Señuelo Herido / Low-HP Bait Clone"**:
   - Lanza un clon con **15% de vida falsa** que corre desesperado hacia el arbusto mas cercano. Si un enemigo gasta un skillshot o ataque basico en intentar rematarlo, el clon explota en **`Fear` (`1.0s`)** y reduce el cooldown de `Q` de Jester a la mitad.

### [E] -- Daga Venenosa / Two-Shiv
- **Idea / Mecanica**: Lanza una daga *point-and-click* a rango medio que ralentiza (`Slow`) y hace dano extra de ejecucion a objetivos con poca vida.

### [R] Definitiva -- Doble Acto / Hallucinate
- **Idea / Mecanica**: Desaparece brevemente (`0.35s` untargetable) y crea un **clon controlable** de Jester que copia sus basicos a dano reducido y explota al morir aplicando dano en area y `Fear`.

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `W (Bait)` en pasillo/arbusto -> `Q (Blink detras del rival)` -> `AA (Backstab)` -> `E (remate)`.
- **Sinergias en 3v3**: Excelente limpiando objetivos dejados bajos de vida por `Pyra` o `Rick`.
- **Debilidades / Contrajuego**: Muy fragil si es revelado por torretas (*True Sight*) o atrapado por CC de `Catch-o` / `Sorora`.
