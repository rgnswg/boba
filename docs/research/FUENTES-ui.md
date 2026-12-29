# Fuentes consultadas: UI, GUI, menus y accesibilidad

Bibliografia y enlaces de la Parte II (docs 08-12). Fecha de consulta: **2026-12-29**.
Las URLs se verificaron con pedidos HTTP directos; las excepciones (403/404/406) y sus
alternativas se listan al final.

---

## Como se obtuvieron

- **NN/g**: fetch directo de cada articulo y extraccion del texto para sintetizar; autor y
  fecha tomados de la pagina.
- **Laws of UX**: indice y paginas de cada ley en <https://lawsofux.com/>.
- **Game Accessibility Guidelines**: lista completa en una sola pagina
  (`/full-list/`), con niveles Basic/Intermediate/Advanced.
- **Xbox Accessibility Guidelines (XAG)**: overview en Microsoft Learn y deep dives en
  `docs.xbox.com` (101, 102, 103, 104, 107, 109, 112, 113, 114, 115, 116, 117, 118, 121,
  123). Se usaron las URLs corregidas que se indican abajo.
- **WCAG 2.2**: quick reference oficial del W3C; criterios citados textualmente en su
  version abreviada.
- **Charlas y videos**: metadatos verificados via oEmbed de YouTube
  (`https://www.youtube.com/oembed?url=...`), que devuelve 200 y confirma titulo/autor
  cuando el video existe; descripciones y notas de GDC cuando estaban disponibles.
- **Libros**: paginas de editorial (Basic Books, Routledge, Wiley, Peachpit, O'Reilly,
  sensible.com, Sitepoint/Refactoring UI) y fichas de Open Library como respaldo.
- **Articulos de juegos**: blog/dev de Riot y notas de parche de Dota 2 ya recopilados en
  [`FUENTES.md`](FUENTES.md); la Parte II solo los reutiliza como evidencia de UI/HUD.

---

## Libros

| Autor (ano) | Titulo / edicion | Editorial | URL usada | Uso en estos docs |
|---|---|---|---|---|
| Don Norman (2013) | *The Design of Everyday Things*, Revised and Expanded Edition | Basic Books | <https://www.basicbooks.com/titles/don-norman/the-design-of-everyday-things/9780465050659/> | Affordances, signifiers, falsas affordances, feedback, modelos conceptuales (08, 10, 11) |
| Steve Krug (2014) | *Don't Make Me Think, Revisited*, 3a ed. | New Riders | <https://sensible.com/dont-make-me-think/> | Autoexplicacion, escaneo visual, convenciones, tests baratos (08, 10, 12) |
| Celia Hodent (2017) | *The Gamer's Brain: How Neuroscience and UX Can Impact Video Game Design* | Routledge / CRC Press | <https://www.routledge.com/The-Gamers-Brain-How-Neuroscience-and-UX-Can-Impact-Video-Game-Design/Hodent/p/book/9781138792951> | Atencion, memoria, onboarding, motivacion (08, 11) |
| Celia Hodent (2020) | *The Psychology of Video Games* | Routledge | <https://www.routledge.com/The-Psychology-of-Video-Games/Hodent/p/book/9780367366490> | Percepcion, engagement, UX de juego (08, 11) |
| Celia Hodent (2022) | *What UX Is Really About: Introducing a Mindset for Great Experiences* | Routledge | <https://www.routledge.com/What-UX-Is-Really-About-A-Guide-to-Cognitive-Psychology-in-User-Experience/Hodent/p/book/9781032049113> | Marco de UX y mentalidad de producto (08, 12) |
| Katherine Isbister y Celia Hodent (eds.) (2022) | *Game Usability: Advice from the Experts for Advancing UX Strategy and Practice in Videogames*, 2a ed. | Routledge | <https://www.routledge.com/Game-Usability-Advice-from-the-Experts-for-Advancing-UX-Strategy-and-Practice-in-Videogames/Isbister-Hodent/p/book/9780367685638> | Practicas de playtest y metodos de la industria (11, 12) |
| Jesse Schell (2019) | *The Art of Game Design: A Book of Lenses*, 3a ed. | CRC Press / Routledge | <https://www.routledge.com/The-Art-of-Game-Design-A-Book-of-Lenses/Schell/p/book/9781138632059> y <https://openlibrary.org/works/OL13618121W> | Lentes de experiencia, interfaz y significado (08, 11) |
| Scott Rogers (2024) | *Level Up! The Guide to Great Video Game Design*, 3a ed. | Wiley | <https://www.wiley.com/en-us/Level+Up%21+The+Guide+to+Great+Video+Game+Design%2C+3rd+Edition-p-9781119933571> y <https://openlibrary.org/works/OL39174303W> | Menus, HUD y flujo de pantallas (08, 09, 10) |
| Jon Yablonski (2024) | *Laws of UX*, 2a ed. | O'Reilly | <https://lawsofux.com/> y <https://openlibrary.org/works/OL21665266W> | Fitts, Hick, Doherty, Miller, Tesler, Von Restorff, etc. (08) |
| Alan Cooper, Robert Reimann, David Cronin, Christopher Noessel (2014) | *About Face 4: The Essentials of Interaction Design* | Wiley | <https://www.wiley.com/en-us/About+Face+4%3A+The+Essentials+of+Interaction+Design-p-9781118766576> | Diseño orientado a objetivos y comportamiento (08, 10) |
| Tynan Sylvester (2013) | *Designing Games: A Guide to Engineering Experiences* | O'Reilly | <https://tynansylvester.com/book/> | La experiencia como producto; comunicar reglas (08) |
| Steve Swink (2008; 2a ed. 2022) | *Game Feel: A Game Designer's Guide to Virtual Sensation* | Routledge | <https://www.routledge.com/Game-Feel-2nd-Edition/Swink/p/book/9781032374246> y <https://openlibrary.org/works/OL12037852W> | Respuesta input->output, "juice", feel de controles (08, 10) |
| Susan Weinschenk (2020) | *100 Things Every Designer Needs to Know About People*, 2a ed. | Peachpit | <https://www.peachpit.com/store/100-things-every-designer-needs-to-know-about-people-9780136889025> y <https://openlibrary.org/works/OL19906923W> | Psicologia aplicada: atencion, memoria, motivacion (08, 11) |
| Tracy Fullerton (2019) | *Game Design Workshop: A Complete Guide to the Game Development Process*, 4a ed. | Routledge | <https://openlibrary.org/works/OL5800762W> | Proceso de diseño y playtesting (11, 12) |
| Raph Koster (2013) | *A Theory of Fun for Game Design*, 2a ed. | O'Reilly | <https://raphkoster.com/games/a-theory-of-fun/> | Aprender patrones como fuente de diversion (08, 11) |
| Adam Wathan y Steve Schoger (2018) | *Refactoring UI* | Autoedicion | <https://www.refactoringui.com/> | Jerarquia, escala, espaciado, color, contraste (08, 09, 11) |
| Matthew Butterick | *Practical Typography* (libro online) | Autoedicion | <https://practicaltypography.com/> | Tamano de cuerpo, interlineado, longitud de linea, mayusculas (08, 09, 11) |

Notas:

- Las ediciones y anos son los de la pagina/editorial consultada; para libros con varias
  ediciones se indica la que se uso como referencia.
- *Game Feel* se cita por la 2a ed. de Routledge (URL verificada 200); la 1a ed. (Morgan
  Kaufmann, 2008) es la que se usa conceptualmente. La ficha de Open Library
  `OL12037852W` respalda la obra.
- *The Art of Game Design* 3a ed. (2019) es la referencia; Open Library respalda la obra.
- *Level Up!*: la URL de Wiley corresponde a la 3a ed. (p-9781119933571).

---

## Articulos y guias

### NN/g (Nielsen Norman Group)

| Fecha | Articulo | URL | Uso |
|---|---|---|---|
| 2019-05-19 | Alita Kendrick, *10 Usability Heuristics Applied to Video Games* | <https://www.nngroup.com/articles/usability-heuristics-applied-video-games/> | Tabla de heuristicas con ejemplos de juegos (08) |
| 1993-01-01 | Jakob Nielsen, *Response Times: The 3 Important Limits* | <https://www.nngroup.com/articles/response-times-3-important-limits/> | 0.1 s / 1 s / 10 s (08, 10) |
| 2006-12-03 | Jakob Nielsen, *Progressive Disclosure* | <https://www.nngroup.com/articles/progressive-disclosure/> | Dos niveles, mostrar lo esencial primero (08, 09, 10) |
| 2013-12-22 | Kathryn Whitenton, *Minimize Cognitive Load to Maximize Usability* | <https://www.nngroup.com/articles/minimize-cognitive-load/> | Carga intrinseca vs extrana (08) |
| 2024-01-15 | Raluca Budiu, *Memory Recognition and Recall in User Interfaces* | <https://www.nngroup.com/articles/recognition-and-recall/> | Reconocer antes que recordar (08, 09) |
| 2024-02-03 | Kate Moran, *The Aesthetic-Usability Effect* | <https://www.nngroup.com/articles/aesthetic-usability-effect/> | Sesgo estetico y tests (08) |
| 2018-02-18 | Jakob Nielsen, *Confirmation Dialogs Can Prevent User Errors - If Not Overused* | <https://www.nngroup.com/articles/confirmation-dialog/> | Confirmaciones especificas, no abusar (08, 10) |
| 2023-05-14 | Tim Neusesser y Evan Sunwall, *Error-Message Guidelines* | <https://www.nngroup.com/articles/error-message-guidelines/> | Errores claros, ubicados y accionables (08, 10, 12) |
| 2018-10-21 | Alita Kendrick, *Microinteractions in User Experience* | <https://www.nngroup.com/articles/microinteractions/> | Trigger, reglas, feedback, loops (08, 10) |
| 2005-09-25 | Jakob Nielsen, *The Power of Defaults* | <https://www.nngroup.com/articles/the-power-of-defaults/> | Defaults sensatos y restaurables (08, 10) |
| 2022-07-31 | Raluca Budiu, *Fitts's Law and Its Applications in UX* | <https://www.nngroup.com/articles/fitts-law/> | Tamano y distancia de blancos (08, 11) |
| 2020-03-01 | Kelley Gordon, *5 Principles of Visual Design in UX* | <https://www.nngroup.com/articles/principles-visual-design/> | Jerarquia, escala, balance, contraste, Gestalt (08) |
| - | *10 Usability Heuristics for User Interface Design* | <https://www.nngroup.com/articles/ten-usability-heuristics/> | Referencia general (08) |

### Laws of UX

| Ley | URL | Uso |
|---|---|---|
| Indice | <https://lawsofux.com/> | Mapa de leyes (08) |
| Fitts | <https://lawsofux.com/fitts-law/> | Tamano/distancia de blancos (08, 10) |
| Hick | <https://lawsofux.com/hicks-law/> | Tiempo de decision (08, 10) |
| Doherty | <https://lawsofux.com/doherty-threshold/> | Feedback < 400 ms (08, 10) |
| Miller | <https://lawsofux.com/millers-law/> | Memoria de trabajo (08) |
| Serial Position | <https://lawsofux.com/serial-position-effect/> | Principio/final de listas (08) |
| Peak-End | <https://lawsofux.com/peak-end-rule/> | Muerte y final de partida (08, 09) |
| Tesler | <https://lawsofux.com/teslers-law/> | Mover complejidad al sistema (08) |
| Von Restorff | <https://lawsofux.com/von-restorff-effect/> | Aislar lo importante (08) |
| Jakob | <https://lawsofux.com/jakobs-law/> | Convenciones esperadas (08, 10) |
| Aesthetic-Usability | <https://lawsofux.com/aesthetic-usability-effect/> | Belleza vs usabilidad real (08) |
| Choice Overload | <https://lawsofux.com/choice-overload/> | Exceso de opciones (08) |
| Goal-Gradient | <https://lawsofux.com/goal-gradient-effect/> | Progreso visible (08) |
| Zeigarnik | <https://lawsofux.com/zeigarnik-effect/> | Tareas incompletas (08) |
| Working Memory | <https://lawsofux.com/working-memory/> | Limites de memoria (08, 09) |
| Chunking | <https://lawsofux.com/chunking/> | Agrupar informacion (08) |
| Cognitive Load | <https://lawsofux.com/cognitive-load/> | Carga mental (08) |

Nota: la Ley de Postel y la de Occam se citan como principios generales de ingenieria/UX;
no se dependio de una URL especifica de lawsofux.com para ellas.

### Accesibilidad

| Fuente | URL | Uso |
|---|---|---|
| Game Accessibility Guidelines, lista completa | <https://gameaccessibilityguidelines.com/full-list/> | Basic/Intermediate/Advanced; Motor, Cognitive, Vision, Hearing, General (09, 11, 12) |
| Xbox Accessibility Guidelines (overview) | <https://learn.microsoft.com/en-us/gaming/accessibility/guidelines> | Marco general XAG (11, 12) |
| XAG 101 Text display | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-101-text-display> | Tamanos minimos, 200%, interlineado, glifos, sentence case (09, 11) |
| XAG 102 Contrast | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-102-contrast> | 4.5:1 / 3:1, no solo color, alto contraste (09, 11) |
| XAG 103 Additional cues | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-103-additional-cues> | Pistas redundantes para eventos (09, 11) |
| XAG 104 Subtitles & captions | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-104-subtitles-captions> | Subtitulos de sonidos importantes (11) |
| XAG 107 Input | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-107-input> | Multiples entradas, remapeo (10, 11) |
| XAG 109 Objective clarity | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-109-objective-clarity> | Claridad de objetivo (11) |
| XAG 112 UI navigation | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-112-ui-navigation> | Orden logico, teclado/control, looping, reflow, camino de vuelta (10, 11) |
| XAG 113 UI focus handling | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-113-ui-focus-handling> | Foco visible, foco inicial en dialogos, trap modal (09, 10, 11) |
| XAG 114 UI context | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-114-ui-context> | Contexto y consistencia de UI (11) |
| XAG 115 Error messages | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-115-error-messages> | Errores claros, ubicacion, revisar/deshacer, evitar hold-to-confirm (10, 11, 12) |
| XAG 116 Time limits | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-116-time-limits> | Timeouts y control del jugador (10, 11) |
| XAG 117 Visual distractions & motion | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-117-visual-distractions-motion> | Movimiento/distracciones no esenciales (09, 11) |
| XAG 118 Photosensitivity | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-118-photosensitivity> | Flashes, opciones para desactivar efectos (09, 11) |
| XAG 121 Accessible feature documentation | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-121-accessible-feature-documentation> | Documentar caracteristicas de accesibilidad en el juego (11) |
| XAG 123 Mental health best practices | <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-123-mental-health-best-practices> | Evitar dark patterns y presion (11) |
| W3C, WCAG 2.2 Quick Reference | <https://www.w3.org/WAI/WCAG22/quickref/> | Criterios 1.4.1, 1.4.3, 1.4.4, 1.4.10, 1.4.11, 2.1.1, 2.2.2, 2.3.1, 2.4.7, 2.4.11, 2.5.8, 3.3.1, 3.3.3, 3.3.4 (09, 10, 11) |

### Articulos, libros online y galerias de UI

| Fuente | URL | Uso |
|---|---|---|
| Zach Gage, *Designing for Subway Legibility* (Three Reads) | <https://web.archive.org/web/2023/http://stfj.net/DesigningForSubwayLegibility/> (original: <http://stfj.net/DesigningForSubwayLegibility/>) | Capas de lectura, Slay the Spire / Into the Breach (08, 09) |
| Refactoring UI | <https://www.refactoringui.com/> | Tacticas visuales (08, 09, 11) |
| Practical Typography | <https://practicaltypography.com/> | Tipografia (08, 09, 11) |
| Interface In Game | <https://interfaceingame.com/> | Galeria de referencia de HUD/menus de juegos (contexto, 08) |
| Game Developer, *Video game UI* (hub de articulos) | <https://www.gamedeveloper.com/design/video-game-ui> | Contexto de industria (08) |
| Celia Hodent, *The Gamer's Brain, Part 2: UX of Onboarding and Player Engagement* (GDC 2016) | <https://celiahodent.com/gamers-brain-ux-onboarding/> | Notas y video de onboarding (11) |
| Celia Hodent, *The Gamer's Brain, Part 3: UX, Engagement, Immersion, Retention* (GDC 2017) | <https://celiahodent.com/gamers-brain-part-3-ux-engagement-immersion-retention-gdc17-talk/> | Engagement/motivacion (11) |
| Riot Games, *2024 Split 3 Gameplay Changes* | <https://www.leagueoflegends.com/en-us/news/dev/dev-2024-split-3-gameplay-changes/> | Anuncios de objetivos para reducir carga de timers (09) |
| Riot Games, *Season 2 Gameplay Changes Preview* | <https://www.leagueoflegends.com/en-us/news/dev/dev-season-2-gameplay-changes-preview/> | Death screen y pacing (09) |
| Valve, Dota 2 patches 7.38, 7.39, 7.40 | <https://www.dota2.com/patches/7.38>, <https://www.dota2.com/patches/7.39>, <https://www.dota2.com/patches/7.40> | Timers/iconos en minimapa (09) |

---

## Charlas y videos (GDC, GDC Vault, YouTube)

Los IDs de YouTube se verificaron con oEmbed; titulo y autor se contrastaron con la pagina
del video o la descripcion de GDC.

| Ano | Charla / video | Orador / canal | URL | Uso |
|---|---|---|---|---|
| 2015 | *Hearthstone: How to Create an Immersive User Interface* (GDC 2015) | Derek Sakamoto (Blizzard) | <https://youtu.be/axkPXCNjOh8> y <https://www.gdcvault.com/play/1022036/Hearthstone-How-to-Create-an> | UI inmersiva, claridad y estilo (08, 09, 10) |
| 2017 | *Lessons Learned Creating UI for The Division* (GDC 2017) | Christian Savoie (Ubisoft Massive) | <https://youtu.be/H1MLtML0np0> | Menus ricos sin abrumar; opciones (08, 10) |
| 2017 | *League of Legends Client Update* (GDC 2017) | Laura DeYoung (Riot Games) | <https://youtu.be/GB5GO9C5z4U> | Identidad de cliente y espacio flexible (08, 10) |
| 2017 | *Minimal UI* (GDC 2017) | Margaret Robertson | <https://youtu.be/VY8TsXKRySU> | Menos es mas en interfaz (08, 09) |
| 2017 | *Dark Patterns: How Good UX Can Be Bad UX* (GDC 2017) | Anisa Sanusi | <https://youtu.be/BYzwoqezAjU> | Falsas affordances y dark patterns (10) |
| 2018 | *Immersing a Creative World into a Usable UI* (GDC 2018) | Steph Chow | <https://youtu.be/ONYmBBZiBj8> | Tema visual y usabilidad (08) |
| 2018 | *Art Direction for AAA UI* (GDC 2018) | Omer Younas (DICE LA) | <https://youtu.be/kjbxxbmJCh0> | Direccion visual de UI (08) |
| 2018 | *UX + Game Design* (GDC 2018) | Jim Brown (Epic Games) | <https://youtu.be/73Pqsk74Jc0> | UX integrado al diseño de juego (08) |
| 2018 | *Designing Text UX for Effortless Reading* (GDC 2018) | Joseph Humfrey (inkle) | <https://youtu.be/x4G8UNiE560> | Texto legible en juegos (11) |
| 2018 | *To Err is to Play: Human Error and Game Design* (GDC 2018) | Ben Lewis-Evans | <https://youtu.be/JyuR2fKvQ20> | Error humano y prevencion (10) |
| 2014 | *Designing the Tutorial for The Last of Us* (GDC 2014) | Elisabetta Silli (Naughty Dog) | <https://youtu.be/7L71MA4Bq2s> | Onboarding sin castigo (11) |
| 2013 | *Crafting Destruction: The Evolution of the Dead Space User Interface* (GDC 2013) | Dino Ignacio | <https://youtu.be/pXGWJRV1Zoc> | HUD diegetico (08, 09) |
| 2016 | *The Gamer's Brain, Part 2: UX of Onboarding and Player Engagement* (GDC 2016) | Celia Hodent | <https://youtu.be/Paf6B1jleCo> | Onboarding, affordances, memoria (11) |
| 2019 | *Building a Unified Cross-Project UI Framework* (GDC 2019) | Natalia Rebrova | <https://youtu.be/VSYExV7Uz-k> | Sistema de componentes y consistencia (10) |
| 2025 | *What Was That Noise: Mastering Creative UI Sound Design with Intention* (GDC 2025) | Jonathan Bell | <https://youtu.be/13jP9am-MK8> | Sonido de UI con intencion (08, 10) |
| 2012 | *Tutorials 101 - How to Design a Good Game Tutorial* | Extra Credits | <https://youtu.be/BCPcn-Q5nKE> | Tutoriales (11) |
| 2019 | *Diegetic UI - Realistic, or Distracting?* | Extra Credits | <https://youtu.be/-auyB19Mc6U> | HUD diegetico vs confusion (08, 09) |
| 2021 | *The Power of Video Game HUDs* | Game Maker's Toolkit | <https://youtu.be/4Bv45aPMGyI> | HUD como parte del diseño (08, 09) |
| 2022 | *Clarity vs. Style* (Development video) | Masahiro Sakurai | <https://youtu.be/UjW_TTNtXEM> | Claridad y estilo (08, 09) |
| 2023 | *Menus Define Your World* (Development video) | Masahiro Sakurai | <https://youtu.be/pivfg2DrFfY> | Menus como identidad (08, 10) |

Videos adicionales consultados como contexto (metadatos verificados, no citados
directamente): *Slay the Spire UI* (Ars Technica, <https://youtu.be/r_BPJzNPF6M>), *Riot UI
episode* (<https://youtu.be/sc3h5JXtIzw>), *Zelda/RE/Doom inventory UX*
(<https://youtu.be/5_3BUU9ZmNo>).

---

## Notas sobre verificacion

- **URLs corregidas de XAG**: las fichas existentes de 117 y 123 no siguen el patron
  historico `xag-117-motion` / `xag-123-mental-health`; las URLs vigentes son
  `.../xag-117-visual-distractions-motion` y `.../xag-123-mental-health-best-practices`
  (ambas 200). Las demas deep dives citadas (101, 102, 103, 104, 107, 109, 112, 113, 114,
  115, 116, 118, 121) responden 200.
- **Laws of UX**: el indice y las paginas por ley listadas responden 200. Algunas variantes
  con guion bajo u otro slug devuelven 404; usar los slugs de la tabla.
- **Zach Gage**: `stfj.net` bloquea bots y devuelve 406/000; se uso el espejo de
  Wayback Machine (200). La URL original se cita igual.
- **O'Reilly**: las paginas de libros (`oreilly.com/library/view/...`) devuelven 403 a
  clientes automatizados; se verifico el libro por Open Library y se usa la URL de O'Reilly
  solo como referencia canonica cuando aplica. Para *Laws of UX* se prefiere
  <https://lawsofux.com/> + Open Library `OL21665266W`.
- **Routledge**: la 1a ed. de *Game Feel* (`.../Game-Feel-Revised-and-Updated/...9781138898240`)
  y la ficha de *Game Design Workshop* 4a ed. (`.../9781032609003`) devolvieron 404 al
  consultar; se usan las URLs vigentes de *Game Feel* 2a ed.
  (`.../Game-Feel-2nd-Edition/Swink/p/book/9781032374246`) y de Open Library para Fullerton
  (`OL5800762W`). Las fichas de Hodent, Isbister/Hodent y Schell responden 200.
- **Open Library**: responde de forma intermitente (algunas consultas devuelven 000 por rate
  limiting); las fichas listadas se verificaron en ventanas separadas y se usan como respaldo
  de las paginas de editorial, no como fuente unica.
- **Game Developer / Kotaku / RPS / Game UI Database**: `gameuidatabase.com`, Kotaku y RPS
  devolvieron 403 a clientes automatizados; no se usaron como fuente directa. El hub de
  Game Developer se uso solo como contexto (200).
- **Fechas**: las fechas de articulos NN/g son las de la pagina; las de videos son el ano de
  publicacion/GDC indicado en la descripcion o en el titulo. Pueden variar un dia por zona
  horaria pero no afectan las citas.
- **Contraste y tamanos de BOBA**: se calcularon con la formula de luminancia relativa WCAG
  2.2 a partir de los `Color::rgb(...)` del codigo al 2026-12-29; no se midieron con
  fotometro ni con capturas calibradas.
- **Citas**: todas las citas son sintesis propia; las frases cortas entre comillas son
  traducciones o fragmentos minimos con atribucion al autor. No se copia texto extenso.
- **Sin emojis**: no se usan emojis en ninguno de los documentos de la Parte II, conforme a
  `AGENTS.md`.
