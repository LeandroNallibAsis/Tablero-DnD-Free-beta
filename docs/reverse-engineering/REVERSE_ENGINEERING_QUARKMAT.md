# Ingeniería inversa — QuarkMat

> Fecha de exploración en vivo: 2026-12-13. Navegador base: viewport 1280×800 (`1728×864`, `1024×768` y `850×700` en responsive).
> Evidencia curada en Git: `evidence/quarkmat/` (32 capturas clave, prefijo `quarkmat_step_N_shot_*.png`). Las capturas redundantes excluidas permanecen descritas de forma genérica en [EVIDENCE_INDEX.md](./EVIDENCE_INDEX.md). Sin videos (se usaron secuencias de capturas y verificación de títulos en `@QuarkMat`).

## 0. Reconocimiento inicial y flujo de acceso

| Aspecto | Observación directa |
|---|---|
| Landing comercial | `https://quarkmat.com/` → `https://www.quarkmat.com/` (`200 OK`, ES/EN conmutables). Enlaces: `Cómo funciona`, `Mapas`, `Minis`, `Funciones`, CTA `Jugar ahora` (`https://app.quarkmat.com/play`) |
| Flujo de entrada (nick público) | `app.quarkmat.com` muestra tarjeta centrada sin registro ni CAPTCHA ni paywall: insignia `GM`, título `"Bienvenido, Game Master"`, campo `Tu nombre` (se usó un nick de prueba propio), `Omitir` y `Unirse` |
| Creación de sala | `POST https://ws.quarkmat.com/matchmake/create/table` (`200 OK`) → sala efímera propia `https://app.quarkmat.com/?room=<id-sala>` |
| Asistente inicial GM | Modal `"Configura tu tablero"` con 3 opciones: `Terreno 3D`, `Tapete de combate`, `Lo configuraré más tarde` |
| Entrada como jugador | Abrir `?room=<id-sala>` en otra pestaña muestra la misma tarjeta con rol `Jugador` (sin insignia GM) y entra tras confirmar nick |
| Restricciones / paywall | Ningún paywall ni cuenta requerida para crear sala, usar 25 presets 3D, tapetes, objetos, tokens, dados 3D, chat, niebla, dibujo, audio, exportación JSON o multijugador |
| Limitación no ejecutada | `Generar con IA` es visible sin muro previo en UI, pero **no se ejecutó generación** para evitar consumo externo (estado: `OBSERVADA_PARCIALMENTE`) |

## 1. Inventario visual (1280×800, rol GM, canvas WebGL/Three.js a pantalla completa)

### A. Barra superior (`y = 10..56`, alto ~`46 px`)
| Elemento | Ubicación / tamaño aprox. | Estado inicial | Acción / interacción observada | Persistente | Cambia por rol |
|---|---|---|---|---|---|
| `Quark Mat` (marca) | Izq. (`103×22`, `x=16, y=22`) | Visible | Botón de marca | Sí | No (texto oculto ≤850 px) |
| `Copiar enlace de sala` | Izq. (`140×46`, `x=152`) | Con tooltip descartable | Copia URL de sala al portapapeles | Sí | Sí (visible en ambos o según sala) |
| `Editor de mapas` | Izq. (`116×46`, `x=300`) | Cerrado | Abre drawer derecho del editor 3D/2D | Sí | **Solo GM** |
| `Personajes y fichas` | Izq. (`127×46`, `x=424`) | Cerrado | Abre drawer derecho (`Mis fichas`, `Biblioteca`, `Importar`) | Sí | Sí |
| Selector `Scenario` + `+ Nuevo escenario` | Centro (`x=585..721`) | `Scenario 1` + `EN VIVO` | Con ≥2 escenarios permite cambiar, `Eliminar este escenario`, `Traer jugadores aquí` y `Volver a en vivo` | Sí | **Solo GM** |
| `Grilla` + flecha `Ajustes de grilla` | Der. (`69×29` + `26×29`) | Grilla visible | Toggle grilla + popover (`Cuadrada`/`Hex`, `Lado plano`/`Vértice`, `Seguir terreno`, color `#00ffff`, grosor `1.0`, altura `0.0m`) | Sí | **Solo GM** |
| `Deshacer` / `Rehacer` | Der. (`28×28` c/u, `x=828/864`) | Deshabilitados | `Deshacer` se habilita al colocar/editar fichas | Sí | Según permisos |
| `Restablecer vista` | Der. (`28×28`, `x=900`) | Habilitado | Restaura cámara al encuadre inicial | Sí | No |
| `Conexiones (N)` | Der. (`103×46`, `x=936`) | Muestra `1` | Abre drawer derecho `Jugadores` con lista de usuarios, fichas clicables para centrar cámara y `Límite de fichas por jugador` (30) | Sí | Límite **solo GM** |
| Candado `Desbloquear edición de fichas ajenas` | Der. (`28×28`, `x=1047`) | Bloqueado | Permite/bloquea que jugadores editen fichas ajenas | Sí | **Solo GM** |
| `Enviar comentarios` | Der. (`28×28`, `x=1083`) | Habilitado | Modal conectado a Discord con categorías y nota de telemetría | Sí | No |
| `Menú de usuario` (`Nick (GM)`) | Der. (`145×46`, `x=1119`) | Punto color + nick | `Color`, `Renombrar`, `Reglas de mesa`, `Guardar mesa` (`.qmtable.json`), `Cargar mesa…`, `Grabar clip`, `Configuración`, `Tutoriales`, `Enviar comentarios`, `Discord` | Sí | Reglas/Guardar/Cargar **solo GM** |

### B. Docks inferiores y esquina inferior derecha
| Zona | Elementos y función | Detalles observados |
|---|---|---|
| Dock izq. (`46×46`, `x=16`) | `Listas de tiradas` (`Iniciativa` con `Pedir tirada`, `Borrar tiradas`, `Tirar de nuevo`), `Chat` (`Saluda, o /roll 2d6+3`), `Tiradas rápidas` + `⚙` (deshabilitado sin fichas propias; con fichas muestra botones 1-clic y toggle `Secreta`), `Dados` (`d4..d100`, `Secreta`, cola, `+ Lista`, `Tirar`) | `quarkmat_step_22_shot_1`, `step_22_shot_2`, `step_22_shot_4` |
| Dock central (`46×46`, `y=738`) | `Niebla de guerra` (**solo GM**; **no abre barra sobre tablero vacío** hasta cargar mapa/terreno), `Dibujar` (`Navegar`, `Línea` + `Inclinada`, `Círculo`, `Cono`, `Cuadrado`, `Lápiz`, `Borrar`, `Mantener`, `Borrar lo mío`/`Borrar todo`), `Música y ambiente` (18 pistas en 5 categorías + fuente externa Beta + 3 bucles ambiente), `Voz` (chat de voz opcional + selector `Voz de personaje: Natural`) | `quarkmat_step_63_shot_1..4`, `step_65_shot_3` |
| Dial de cámara (`x~1234, y~725`) | Dial circular (órbita/pan/inclinación), `+ Acercar`, `- Alejar`, `? Cómo mover la cámara` (`WASD`/flechas, rueda, `Home`/doble clic, `Espacio+arrastrar`, color del dial `Medianoche`/`Acero`/`Latón`), `Ocultar el dial`. **Se colapsa automáticamente** al abrir drawers derechos o en `850×700`. | `quarkmat_step_90_shot_4` |

### C. Drawers de edición y configuración (interfaz observada)
- **Editor de mapas:** alterna `Terreno 3D` ↔ `Tapete de combate` (imagen 2D plana + soporte `.glb`). En `Terreno 3D`: **25 presets** en 7 categorías (`S 20×20`, `M 32×32`, `L 48×48`), `Generar con IA` (prompt + 5 chips + tamaño `Automático/S/M/L/XL`), `Esculpir terreno` (Suelo: subir/bajar/aplanar/suavizar/pintar; Agua: inundar/tallar/nivel/borrar), `Objetos y construcción` (barra flotante + biblioteca con **17 kits**, **11 categorías** y muros automáticos con esquinas/cruces), `Luz y niebla` (**17 presets** + `Avanzado`), `Base del mapa` (`Ninguna`, `Roca`, `Roca + bandeja`, `Isla flotante`), `Importar…`. (`step_32_shot_1`, `step_34_shot_1`, `step_88_shot_2`)
- **Personajes y fichas:** `Mis fichas`, `Biblioteca` (`Modelos 3D` y `Recortables`), `Importar`; modal `Nombra esta ficha` al añadir (`step_36_shot_1`).
- **Reglas de mesa:** pestañas `Resumen`, `Dados`, `Tiradas`, `Fichas`, `Jugadores`; presets `Estándar`, `Reserva de dados`, `Mínima`; toggles de `Conteo de éxitos`, `Tiradas rápidas`, `Listas de tiradas`, `Puntos de golpe`, `Condiciones`, `Contadores`.
- **Configuración:** 5 acordeones (`Idioma`, `Gráficos` [calidad, densidad bosque, techos, `Ctrl+Shift+P`], `Atajos de teclado`, `Sonido y voz`, `Acerca de`).

## 2. Auditoría de interacciones reproducibles (tablero 3D)

1. **Terreno, grilla hex y presets de luz:** Cargar `S · 20 × 20 Bandit Camp` → cambiar grilla a `Hex` con `Seguir terreno` → los hexágonos se adaptan al relieve 3D; cambiar `Luz y niebla` a `Noche` → cambia iluminación/atmósfera al instante (`step_41_shot_2`, `step_80_shot_1`, `step_88_shot_2`).
2. **Cámara y métricas WebGL:** Órbita (arrastre izq.), pan (arrastre der.), zoom (rueda/`+`/`-`), `Restablecer vista`, `Ctrl+Shift+P` → muestra overlay en tiempo real (`65 FPS`, draw calls, triángulos, ping, DPR, GPU) (`step_82_shot_2`).
3. **Tokens, menú contextual, PG, condiciones, escala y ocultación:**
   - Añadir `TestWizard` (`Elf Wizard (M)`) y `TestBandit` (`Bandit`) → habilita `Deshacer` y `Tiradas rápidas` (`step_41_shot_2`).
   - Clic en ficha → abre tarjeta inspector superior derecha (`Nombre`, dueño, `+ Puntos de vida`, `+ Condición`, `Avanzado`, `Tamaño`, `Oculta a los jugadores`, `Voz`, `Duplicar`, `Eliminar`).
   - Clic derecho en celda (`Cell 8, 17 · h 0.0`) → `Move selected token here`; tecla `E` → `Orientación 45°` (`step_45_shot_4`).
   - Fijar `PG máx.=20`, `Modificar PG=-5`, condición `Envenenado`, tamaño `Grande`, `Escala=1.5` y `Oculta a los jugadores` → muestra `-5` + icono de poción + apariencia fantasma al GM (`step_49_shot_1`, `step_49_shot_2`).
   - Clic derecho en ficha → `Ping here (Alt+Click)`, `Rename…`, `Duplicate (Ctrl+D)`, `Center camera on token (Double-click)`, `Hide from players`, `Delete (Del)` (`step_43_shot_3`).
   - **Multiselección:** `Shift + clic` entre dos fichas deseleccionó la actual en lugar de seleccionar ambas.
4. **Ping (`Alt + Click`):** genera flecha 3D roja animada (`step_45_shot_5`).
5. **Medición y plantillas AoE (`Dibujar` + `Mantener`):**
   - `Línea`: `26 pies / 7,8 m / 5,2 cas` (`step_63_shot_1`).
   - `Círculo`: `r 10 pies / 3 m / 2 cas` (`step_63_shot_2`).
   - `Cono`: `17,5 pies / 5,25 m / 3,5 cas` (`step_63_shot_3`).
   - `Cuadrado`: `22,5 pies / 6,75 m / 4,5 cas` (`step_63_shot_4`).
   - Cada forma fijada tiene icono `Unpin this drawing`; `Borrar dibujos` distingue `Borrar lo mío` / `Borrar todo` (con modal de confirmación).
6. **Niebla de guerra:** activada sobre `Bandit Camp`, pincel `1/3/5 casillas`, `Revelar`/`Ocultar`, `Aspecto de la niebla`, `Ver como jugador` (`step_65_shot_3`, `step_73_shot_2`).
7. **Dados 3D, Chat, Tiradas rápidas e Iniciativa:** tirar `d20` lanzó dado físico 3D y publicó `13` en chat (`step_53_shot_2`); tiradas rápidas de `Iniciativa` (`TestBandit 14`, `TestWizard 16`) poblaron y ordenaron `Listas de tiradas → Iniciativa` (`step_57_shot_1`).
8. **Multiescena y exportación:** crear `Scenario 2` mostró banner amarillo `Viendo "Scenario 2" — los jugadores están en "Scenario 1"` con `Traer jugadores aquí` y `Volver a en vivo` (`step_86_shot_2`). `Guardar mesa` descargó un archivo `<sala-prueba>-2026-12-13.qmtable.json` (15.538 bytes).
9. **Recarga (`page.reload`):** persistieron terreno `Bandit Camp`, historial de chat e iniciativa; en la lectura DOM inmediata inicial antes de reconectar el estado de tokens marcó `false`, pero al conectar una 2.ª pestaña ambos tokens seguían presentes en la sala.

## 3. Comparativa DM vs Jugador (probado con 2 pestañas en vivo)

| Elemento / capacidad | GM (`nick de prueba GM`) | Jugador (`nick de prueba Jugador`) |
|---|---|---|
| `Editor de mapas`, selector `Scenario` / `Traer jugadores aquí` | Visible | **Oculto** |
| `Grilla`, candado edición de fichas ajenas, `Niebla de guerra` | Visible | **Oculto** |
| `Reglas de mesa`, `Guardar mesa`, `Cargar mesa…`, `Límite de fichas` | Visible | **Oculto** (`step_94_shot_1`) |
| `Dibujar`, `Dados`, `Chat`, `Tiradas rápidas`, `Música`, `Voz` | Visible | Visible (`step_92_shot_2`) |
| Ficha marcada `Oculta a los jugadores` (`TestBandit`) | Semitransparente (fantasma) | **Completamente invisible en tablero y DOM** |
| Failover automático al desconectarse el GM | — | Muestra aviso de ausencia y promoción del jugador más antiguo (`step_96_shot_1`) |

## 4. Pruebas Responsive (4 viewports)

- **Entrada (`app.quarkmat.com/`):** tarjeta centrada estable (`278 px` de input) sin desbordes en los 4 tamaños.
- **Tablero 3D (`?room=<id-sala>`):**
  - `1728×864`: barra superior en 1 fila (`30–32 px`), dial desplegado (`step_90_shot_1`).
  - `1280×800`: botones principales en 2 líneas (`46 px`), dial desplegado (`step_90_shot_2`).
  - `1024×768`: compresión horizontal (`Copiar enlace de sala` `78 px` alto), docks inferiores estables (`step_90_shot_3`).
  - `850×700`: botones superiores colapsan a **solo-icono** (`36×28–32 px`), texto de marca oculto y dial de cámara colapsado a botón `40×40` (`step_90_shot_4`).

## 5. YouTube oficial (`@QuarkMat`) y clasificación estricta (ejecutadas vs solo UI observada)

En `https://www.youtube.com/@QuarkMat` (`step_98_shot_2`) se verificaron 8 videos y 2 Shorts (#1–#4 en EN/ES sobre creación de mesa 3D en 60s, monstruos/sorpresas ocultas, iniciativa/dados/pings/hechizos y terreno con IA).

### A. Funciones ejecutadas y verificadas en vivo (`CONFIRMADA_DIRECTAMENTE`)
| Función | Evidencia | Estado en Tablero D&D |
|---|---|---|
| Entrada por nick sin cuenta + rol jugador por URL | `?room=<id-sala>`, `step_92_shot_2` | Parcial (`?room=` + invitado en CAM-001; falta flujo nick rápido sin modal pesado) |
| Tablero 3D WebGL, cámara orbital, `Restablecer vista` y overlay FPS (`Ctrl+Shift+P`) | `step_82_shot_2` | Implementado básico (B3D-001); sin dial táctil ni overlay FPS |
| Carga de terrenos 3D preajustados (`Bandit Camp`) y presets de luz (`Día`/`Noche`) | `step_41_shot_2`, `step_88_shot_2` | No existe en 3D (Etapas 4/6) |
| Cuadrícula cuadrada y hexagonal siguiendo relieve 3D | `step_80_shot_1` | Cuadrada parcial en 3D (B3D-002); hex no existe (B2D-004) |
| Medición simultánea (`pies`/`m`/`cas`) y AoE 3D (`Línea`, `Círculo`, `Cono`, `Cuadrado`) con pin | `step_63_shot_1..4` | Parcial en 2D; **no existe en 3D** (B3D-003) |
| Tokens 3D, PG, condiciones, tamaño/escala, rotación `Q/E`, ping `Alt+Click` y ocultación a jugadores | `step_41_shot_2`, `step_45_shot_4..5`, `step_49_shot_1..2`, `step_92_shot_2` | Existe/parcial (TOK-001..004; filtrado servidor pendiente en **Hito S2**) |
| Multiselección de tokens (`Shift+Click` no soportada) | Probado en vivo (deseleccionó la ficha activa) | Existe en 2D (MOV-002); falta en 3D |
| Niebla de guerra 3D en tiempo real, pincel 1/3/5 y `Ver como jugador` | `step_65_shot_3`, `step_73_shot_2` | Experimental en 3D (B3D-004); filtrado servidor en **Hito S2** |
| Dados físicos 3D, chat en tiempo real, `Tiradas rápidas` 1-clic, lista `Iniciativa` | `step_53_shot_2`, `step_57_shot_1` | Dados/chat existen (DAD-001); sin física 3D |
| Multiescena (`Scenario 2`) + `Traer jugadores aquí` + failover automático de GM | `step_86_shot_2`, `step_96_shot_1` | Parcial (`focus_camera` B2D-007; sin failover de GM) |
| Exportación de mesa a JSON (`.qmtable.json`) | Archivo exportado en sesión (15.538 bytes) | Parcial (escenas en SQLite; sin exportador completo de mesa) |

### B. Elementos cuya interfaz fue observada pero **NO** ejecutada (`OBSERVADA_PARCIALMENTE`)
| Elemento | Qué se observó / qué faltó ejecutar | Estado en Tablero D&D |
|---|---|---|
| `Generar con IA` (terreno por prompt) | Formulario y 5 chips visibles sin paywall previo (`step_32_shot_1`); **no ejecutado** para evitar consumo externo (también `ANUNCIADA` en YouTube #4) | No existe — **no conviene implementarla** ahora (coste/dependencia externa) |
| `Esculpir terreno` (suelo/agua) y colocación de `Objetos y construcción` (17 kits) | Menús, botones y modal de biblioteca abiertos (`step_34_shot_1`); **no se esculpió ni construyó un mapa manualmente** | No existe (Etapas 4/6) |
| `Importar` modelos/tapetes propios y `Cargar mesa…` | Pestaña/botón visibles (mención `.glb` en tapete); **no se subió archivo ni se importó `.qmtable.json`** | No existe cargador GLB/GLTF (B3D-005) |
| `Pedir tirada` (botón) y `Secreta` en dados/tiradas rápidas | Controles observados en `Listas de tiradas` y `Dados` (`step_22_shot_1`, `step_22_shot_4`); la iniciativa se probó desde `Tiradas rápidas` del GM, no respondiendo como jugador a `Pedir tirada` | `Pedir tirada` parcial (INI-002); `/gmroll` implementado en `main` (`S1-D`) |
| `Música y ambiente` (18 pistas, fuente externa Beta) y `Voz` (micrófono/voz de personaje) | Paneles y listas desplegados; **no se reprodujo audio ni se abrió sesión de voz** | Jukebox/SFX parcial (SYN-003); sin chat de voz |
| `Reglas de mesa` (presets/toggles) y `Grabar clip` | Modal/opción visibles; **no se alteraron presets en partida ni se grabó clip** | No existe preset de reglas de mesa |
