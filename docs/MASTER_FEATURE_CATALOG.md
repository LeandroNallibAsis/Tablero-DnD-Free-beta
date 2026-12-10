# Catálogo Maestro de Funcionalidades — Tablero D&D

> **Repositorio:** `LeandroNallibAsis/Tablero-DnD-Free-beta`<br>
> **Rama base:** `main` (`ac683ce7543d6674ab55906dd2d75420f9e91340`, con PR #7, PR #8 y PR #9 fusionados)<br>
> **Estado de la Etapa 0:** Aprobada y fusionada en `main` mediante PR #9 (hitos de seguridad S1, S2 y S3 continúan pendientes).<br>
> **Documento complementario:** [PHASE_ROADMAP.md](./PHASE_ROADMAP.md)

---

## 1. Propósito, Metodología y Criterios de Auditoría

Este catálogo es la referencia funcional y técnica central de **Tablero D&D**. Inventaria de extremo a extremo lo que existe hoy en el repositorio, lo que está en estado parcial o experimental y lo que se planifica construir tomando como inspiración funcional (sin copiar código, texto ni recursos gráficos protegidos) las siguientes plataformas:

- **Nivel20** (`https://nivel20.com/`)
- **Roll20** (`https://roll20.net/`)
- **QuarkMat** (`https://quarkmat.com/` y `https://www.youtube.com/@QuarkMat`)
- **Dungeondraft** (`https://dungeondraft.net/`) — programa de creación de mapas
- **Crosshead Studios** (`https://crossheadstudios.com/`, incluyendo sus paquetes de recursos compatibles con Dungeondraft en `https://crossheadstudios.com/dungeondraft/`) y **Nimblehold** (`https://crossheadstudios.com/nimblehold/`) — software propio de mapas desarrollado por Crosshead Studios

### Criterios estrictos de clasificación

1. **Estado en Tablero D&D:**
   - `implementado`: Funciona de extremo a extremo (UI + lógica + persistencia en SQLite cuando aplica + sincronización WebSocket cuando aplica) y fue verificado directamente en el código fuente. Un botón, interfaz o tipo de dato sin respaldo real **no** se marca como implementado.
   - `parcial`: Existe una parte real del flujo, pero presenta omisiones de persistencia/sincronización, validación insuficiente, huecos de autorización o paridad incompleta.
   - `experimental`: Funcionalidad en evolución temprana o sin paridad/arquitectura definitiva (por ejemplo, capacidades 3D iniciales o prototipos sin soporte completo de herramientas).
   - `pendiente`: No existe implementación funcional en el repositorio (o solo existe como requisito diseñado).
   - `descartado`: Capacidad explícitamente excluida o reemplazada por decisión de arquitectura.
2. **Estado en plataforma de referencia:**
   - `confirmado`: Verificado en documentación/sitios oficiales de la plataforma de referencia.
   - `beta`: Disponible en fase beta o acceso anticipado en la plataforma de referencia (p. ej. herramientas de Nimblehold en Patreon/demo).
   - `anunciado`: Comunicada oficialmente como próxima o en preparación, sin despliegue estable completo verificado.
   - `pendiente de verificar`: No se pudo confirmar de forma concluyente en la investigación actual; se prohíbe inventar comportamiento no verificado.
   - `propuesta propia`: Diseño original de Tablero D&D (o combinación original sin atribución directa a un tercero).

### Fuentes oficiales verificadas (fecha de verificación: 2026-12-10)

| Plataforma | URL oficial verificada | Capacidades confirmadas | Capacidades en beta / anunciadas | Pendiente de verificar |
|---|---|---|---|---|
| **Nivel20** | [nivel20.com](https://nivel20.com/) | Creador y hojas D&D 5e (2014/2024), tiradas desde ficha, tablero virtual 2D con niebla de guerra/capas/tokens/estados, tracker de iniciativa y descansos, tarjetas compartibles en chat, botones de acción y diario de campaña. | — | Automatización completa de áreas AoE sobre tablero con cálculo automático de salvaciones/daño multiobjetivo. |
| **Roll20** | [roll20.net](https://roll20.net/) | Tablero 2D (pan/zoom, cuadrícula cuadrada/hexagonal, reglas diagonales, waypoints), dibujo libre/formas/texto, pines, iluminación dinámica (bright/dim light, puertas/ventanas/barreras unidireccionales), Turn Tracker, fichas, macros, `/w` y `/gmroll`, Jukebox y Art Library. | — | Mapas animados nativos y soporte específico de formatos avanzados fuera de los documentados en ayuda pública. |
| **QuarkMat** | [quarkmat.com](https://quarkmat.com/) · [@QuarkMat](https://www.youtube.com/@QuarkMat) | Tablero 3D en navegador sin instalación, importación de mapas propios y generación 3D, niebla dinámica, llamada grupal a iniciativa, medición, plantillas AoE (círculo, cono, cuadrado, línea), pings y "Bring players here". | — | Formato interno exacto de modelos 3D importables por el usuario (`B3D-005`). |
| **Dungeondraft** | [dungeondraft.net](https://dungeondraft.net/) | Software independiente de creación de mapas 2D para RPG: herramientas de terreno/materiales, paredes, puertas, techos, iluminación dinámica, capas, prefabs y exportación PNG y `.dd2vtt` (Universal VTT). | — | Capacidades fuera de la documentación pública estándar de Dungeondraft. |
| **Crosshead Studios** | [crossheadstudios.com](https://crossheadstudios.com/) · [packs para Dungeondraft](https://crossheadstudios.com/dungeondraft/) | Paquetes de recursos artísticos pintados a mano compatibles con Dungeondraft (suelos, mobiliario, paredes, techos modulares, prefabs y variantes estacionales). No es el motor de Dungeondraft sino el catálogo artístico. | — | Licenciamiento o integración directa de paquetes externos en terceros (no aplicable: Tablero D&D usará recursos propios). |
| **Crosshead Nimblehold** | [crossheadstudios.com/nimblehold](https://crossheadstudios.com/nimblehold/) · [crossheadstudios.com](https://crossheadstudios.com/) | Software independiente de mapas estilizados desarrollado por Crosshead Studios. | **Beta:** herramienta procedural de montañas/laderas/elevaciones, agua/ríos/cascadas/costas, caminos integrados, construcción de edificios/paredes con altura e iluminación interior, copiar-pegar edificios y recoloreado modular. **Anunciado:** exportación de mapas animados para VTT y ficha en Steam. | Alcance definitivo de exportación de alturas hacia motores 3D de terceros y formatos finales de distribución. |

---

## 2. Resumen Ejecutivo de la Auditoría Real del Repositorio

### 2.1 Arquitectura actual observada
- **Cliente (`client/`):** Svelte 5 + TypeScript + Vite 8 + Pixi.js v8 (`client/src/board/VttBoard.svelte`, `client/src/lib/board2d.ts`) + Three.js (`client/src/board/VttBoard3D.svelte`, `client/src/lib/models3d/*`) + Web Audio procedural (`client/src/lib/audio.ts`).
- **Servidor (`server/`):** Rust (edición 2024) + Axum 0.8 (`ws`, REST) + Tokio + SQLite embebido via `rusqlite` (`server/src/db.rs`) + motor de dados (`server/src/dice.rs`) + bestiario SRD (`server/src/bestiary.rs`) + compendio SRD (`server/src/compendium.rs`).
- **Protocolo compartido:** `ClientMessage` define **61** variantes (cliente → servidor) y `ServerMessage` define **42** variantes (servidor → cliente). Ambos conjuntos son asimétricos por diseño y sus conteos no deben coincidir entre sí (por ejemplo, varios mensajes de cliente pueden emitir una misma actualización de estado del servidor, o el servidor puede enviar eventos propios como `welcome`). La paridad 1:1 verificada se refiere a la correspondencia exacta de variantes y campos entre TypeScript ([protocol.ts](../client/src/lib/protocol.ts)) y Rust ([protocol.rs](../server/src/protocol.rs)) dentro de cada tipo: 61/61 en `ClientMessage` y 42/42 en `ServerMessage`.

### 2.2 Verificaciones y pruebas ejecutadas en esta auditoría
| Comprobación | Comando ejecutado | Resultado real observado |
|---|---|---|
| Comprobación de tipos cliente | `npm run check` (`svelte-check` + `tsc`) | **Pasó** (0 errores, 0 advertencias) |
| Pruebas unitarias cliente | `node --test tests/board2d.test.ts tests/security.test.ts` | **16/16 pasaron** (7 en `board2d.test.ts`, 9 en `security.test.ts`; no existe script `npm test` en `client/package.json`) |
| Pruebas unitarias servidor | `cargo test` | **1/1 pasó** (`dice::tests::parses_standard_and_advantage_rolls`; sin pruebas para `db.rs`, `ws.rs`, `protocol.rs`, `state.rs`, `bestiary.rs`, `compendium.rs`) |

### 2.3 Duplicidades y módulos que requieren consolidación
1. **Lógica duplicada y brecha de paridad 2D vs 3D:** `VttBoard.svelte` y `VttBoard3D.svelte` duplican lógica geométrica (`segmentsIntersect`, `isMovementBlocked`), permisos (`canControlToken`) y visibilidad por capas, mientras 3D carece de máscara real de niebla, regla, plantillas AoE, dibujos, pines, multiselección y arrastre de props.
2. **Coexistencia de clima/luz legado y `ambience` nuevo:** `protocol.ts` y `App.svelte` mantienen `weather: WeatherType` + `ambient_light: AmbientLight` en paralelo con `ambience: AmbientSettings` (`AmbiencePanel.svelte`).
3. **Props 2D vs Escenografía 3D separados:** `AssetsPropsModal.svelte` (8 presets con emoji) y `SceneryGalleryModal.svelte` (78 modelos 3D procedurales) crean ambos `MapProp` vía `add_prop`, pero viven en modales separados.
4. **Bestiario desconectado de Miniaturas 3D:** `MonsterTemplate` (`protocol.ts`) carece de `model_id`, por lo que las criaturas generadas desde `BestiaryModal.svelte` no enlazan automáticamente con `miniaturesCatalog.ts`; además `MiniaturesGalleryModal.svelte` duplica valores por defecto de PG/CA/tamaño.
5. **Doble flujo de tiradas y RNG en cliente:** `handleQuickRoll()` (`App.svelte:906-916`) cambia de pestaña al chat y expande la barra lateral, mientras `handleRollFormula()` (`App.svelte:1534-1542`) no lo hace. Además, `rollTokenInitiative` (`App.svelte:1119`), `handleRollSheetInitiative` (`App.svelte:1546`) y recarga de habilidades (`App.svelte:1561`) usan `Math.random()` en el navegador en lugar del motor del servidor.
6. **Datos duplicados en bestiario y compendio:** `CR_XP_MAP` está duplicado en `client/src/lib/fiveEToolsImport.ts` y `client/src/components/BestiaryModal.svelte`; `server/src/bestiary.rs` define 34 monstruos pero repite los IDs `"srd-wolf"` y `"srd-bugbear"`, por lo que SQLite solo inserta 32 al usar `INSERT OR IGNORE`.

### 2.4 Riesgos técnicos y de seguridad críticos detectados
- **Sin autorización en servidor tras conectar:** Todas las rutas REST (`/api/*` en `server/src/main.rs` y `ws.rs`) carecen de autenticación y `allowed_gm` calculado en `ClientMessage::Join` **nunca se verifica** en los 60 mensajes WebSocket restantes. Cualquier cliente conectado puede alterar campañas, `gm_secret`, escenas, tokens, botín o bestiario.
- **IDOR entre salas:** `ClientMessage::SwitchScene` (`server/src/ws.rs:1645-1651`) carga `scene_id` sin comprobar `scenes.room_id == room_clone.id`.
- **Suplantación de remitente:** `Chat`, `RollDice` y `PingMap` aceptan `sender` libre desde el cliente en lugar de usar el `user_name` registrado en la sesión del socket.
- **Fugas de información privada del DM:** `CampaignInfo.private_notes` se envía en `GET /api/campaigns`, `Welcome` y `CampaignUpdated`; los tokens en capa `gm`, `hide_name` y pines ocultos se envían íntegros a todos los jugadores; `UpsertHandout`, `DeleteHandout` y `ShowHandoutToPlayers` retransmiten la lista completa de documentos sin filtrar `visible_to_players`.
- **Tiradas secretas incompletas:** `RollDice` con `secret: true` (o `/gmroll`) envía el resultado solo a `tx_direct` (el propio emisor) y no al DM de la sala.
- **Bug de deserialización `Option<Option<T>>`:** En `ClientMessage::UpdateToken` (`server/src/protocol.rs:863,864,869,876`), `initiative`, `avatar`, `owner` y `model_id` no tienen deserializador de doble opción; enviar `null` en JSON se interpreta como `None` y **nunca borra** el valor existente.
- **Validaciones económicas y geométricas faltantes:** `BuyShopItem` acepta `price_gp < 0` (acuña oro al jugador), `GrantLoot` solo entrega ítems al primer token (`idx == 0`), `MoveToken`/`MoveTokens`/`UpdateToken` no validan `NaN`/`Infinity` ni bloqueos de capa en servidor.
- **Bugs puntuales de runtime:** `lightning_triggered` (`App.svelte:543`) llama a `audioEngine.playSfx('spell')` (inexistente en `audio.ts`); `handleSpawnEncounter` (`App.svelte:1654-1655`) fija `origin_x: 150, origin_y: 150`; `VttBoard3D.svelte` fija `groundGeo` con el `grid.size` inicial de montaje; `server/src/ws.rs` concentra 2.451 líneas y ejecuta SQLite síncrono con `let _ = conn.execute(...)` y sin transacciones fuera de `clone_scene`.

---

## 3. Catálogo Maestro por Módulos (35 Módulos)

### Módulo 1 — Tablero 2D (`B2D`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| B2D-001 | Lienzo 2D Pixi v8 y redimensionamiento | Renderizado WebGL/Canvas con `ResizeObserver` y ajuste automático del renderer al contenedor. | Roll20 / Nivel20 | Confirmado (VTT web 2D); código verificado | confirmado | implementado | `client/src/board/VttBoard.svelte`, `client/src/lib/board2d.ts` | — | Alta | Al cambiar tamaño de ventana o colapsar sidebar, el lienzo conserva nitidez y proporción sin deformación. | `PR #8` |
| B2D-002 | Cámara 2D: paneo, zoom al cursor y HUD | Paneo con botón derecho/central, zoom por rueda centrado en puntero (`0.25x–3x`), ajuste a mapa y reset 100%. | Roll20 | Confirmado (zoom/pan 2D); código verificado | confirmado | implementado | `client/src/board/VttBoard.svelte`, `client/src/lib/board2d.ts`, `client/src/App.svelte` | `B2D-001` | Alta | `clampBoardZoom`, `computeFitCamera` y HUD de zoom muestran porcentaje real y respetan límites `0.25–3`. | `PR #8` |
| B2D-003 | Cuadrícula configurable e imantado | Tamaño en px, desplazamiento X/Y, opacidad, dimensiones de mapa y `snap_mode` (`center`, `corners`, `free`). | Roll20 / Nivel20 | Confirmado (cuadrícula VTT); código verificado | confirmado | implementado | `client/src/board/VttBoard.svelte`, `client/src/components/MapSizeModal.svelte`, `server/src/ws.rs` | `B2D-001`, `SYN-001` | Alta | Cambios de `set_grid` persisten en SQLite, sincronizan a todos los clientes y reconstruyen tokens afectados. | `PR #8` |
| B2D-004 | Cuadrícula hexagonal (flat/pointy) | Soporte de celdas hexagonales para mapas de exploración y combate táctico. | Roll20 | [Roll20](https://roll20.net/) (hexágonos verticales/horizontales; verif. 2026-12-10) | confirmado | pendiente | `client/src/lib/protocol.ts`, `client/src/board/VttBoard.svelte`, `client/src/board/VttBoard3D.svelte` | `B2D-003`, `MED-002` | Media | Permitir elegir cuadrícula cuadrada o hexagonal por escena con medición y snap coherentes. | — |
| B2D-005 | Atajos `Escape` y `Delete`/`Backspace` | Cancelación de interacciones activas (`cancelTemporaryInteraction`) y borrado de tokens seleccionados con control de permisos y foco. | Roll20 / Propuesta propia | Código y pruebas unitarias verificadas | confirmado | implementado | `client/src/board/VttBoard.svelte`, `client/src/lib/board2d.ts`, `client/tests/board2d.test.ts` | `B2D-001`, `TOK-004` | Alta | `Escape` revierte arrastre/paneo/regla sin emitir WS; `Delete` ignora inputs editables y respeta bloqueo/propiedad. | `PR #8` |
| B2D-006 | Mapa de fondo e importación UVTT | Carga por URL sanitizada o archivo local (WebP ≤2048px) e importación `.dd2vtt`/`.uvtt` (imagen, rejilla, paredes, portales). | Dungeondraft / Roll20 | [Dungeondraft](https://dungeondraft.net/) (formato `.dd2vtt`; verif. 2026-12-10) + código | confirmado | implementado | `client/src/App.svelte`, `client/src/lib/security.ts`, `server/src/ws.rs` (`import_uvtt`) | `B2D-003`, `PAR-001` | Alta | Importar un `.dd2vtt` crea imagen, configura rejilla e inserta paredes/puertas persistidas en la escena. | — |
| B2D-007 | Cámara enfocada y bloqueo por DM | El DM puede centrar la vista de todos (`focus_camera`) y bloquear movimiento de cámara (`set_camera_lock`). | Roll20 / QuarkMat | [@QuarkMat](https://www.youtube.com/@QuarkMat) ("Bring players here"; verif. 2026-12-10) | confirmado | parcial | `client/src/board/VttBoard.svelte`, `server/src/ws.rs`, `server/src/state.rs` | `B2D-002`, `ADM-002` | Media | El bloqueo `camera_locked` debe persistirse por escena/sala y validarse en servidor solo para DM. | — |

---

### Módulo 2 — Tablero 3D (`B3D`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| B3D-001 | Escena Three.js, cámara orbital y sombras | Renderizador `WebGLRenderer`, cámara perspectiva con inclinación, guiñada, zoom, paneo y sombras proyectadas. | QuarkMat | [QuarkMat](https://quarkmat.com/) (tablero 3D en navegador; verif. 2026-12-10) | confirmado | implementado | `client/src/board/VttBoard3D.svelte` | — | Alta | La vista 3D alterna sin errores WebGL ni fugas de memoria al desmontar (`disposeGroupResources`). | — |
| B3D-002 | Suelo con textura de mapa y rejilla 3D | Proyección del mapa 2D como textura sobre plano horizontal con líneas de cuadrícula alineadas. | QuarkMat | [QuarkMat](https://quarkmat.com/) / [@QuarkMat](https://www.youtube.com/@QuarkMat) (importación de mapas; verif. 2026-12-10) | confirmado | parcial | `client/src/board/VttBoard3D.svelte` | `B3D-001`, `B2D-003` | Alta | Al cambiar `grid.size` o `map_cols`/`map_rows`, `groundGeo` debe recalcular dimensiones y alinear coordenadas con 2D. | — |
| B3D-003 | Paridad de herramientas tácticas en 3D | Regla, plantillas AoE (círculo/cono/cubo/línea), pines, dibujos, multiselección y cancelación con `Escape` en vista 3D. | QuarkMat | [@QuarkMat](https://www.youtube.com/@QuarkMat) (medición, plantillas AoE y marcadores en 3D; verif. 2026-12-10) | confirmado | pendiente | `client/src/board/VttBoard3D.svelte`, `client/src/lib/board2d.ts` | `B3D-001`, `MED-001`, `MED-003` | Alta | Todas las herramientas tácticas disponibles en 2D operan de forma equivalente en coordenadas 3D. | — |
| B3D-004 | Niebla de guerra real y obstáculos en 3D | Ocultación de zonas no exploradas y recorte de visibilidad por paredes en lugar de simple distancia euclidiana. | QuarkMat | [QuarkMat](https://quarkmat.com/) (niebla dinámica en 3D; verif. 2026-12-10) | confirmado | experimental | `client/src/board/VttBoard3D.svelte` | `FOG-001`, `VIS-001` | Media | Los jugadores en 3D no ven terreno ni tokens detrás de muros o fuera de áreas reveladas. | — |
| B3D-005 | Importación y carga de modelos externos GLB/GLTF | Soporte para modelos 3D externos además de las primitivas procedurales actuales. | Propuesta propia / QuarkMat | Sin formato público confirmado en [QuarkMat](https://quarkmat.com/) (verif. 2026-12-10) | pendiente de verificar | pendiente | `client/src/lib/models3d/*`, `client/src/board/VttBoard3D.svelte` | `B3D-001`, `GAL-002` | Baja | Cargar archivos `.glb`/`.gltf` validados, con caché y liberación correcta de geometrías/texturas. | — |
| B3D-006 | Terrenos con elevación y edificios multinivel 3D | Relieves 3D, laderas, agua volumétrica y edificios con pisos y techos ocultables. | Crosshead Nimblehold / QuarkMat | [QuarkMat](https://quarkmat.com/) (terreno 3D); [Nimblehold](https://crossheadstudios.com/nimblehold/) (alturas en beta; verif. 2026-12-10) | beta | pendiente | `client/src/board/VttBoard3D.svelte`, futuro módulo editor | `B3D-002`, `TER-002`, `EDI-002` | Baja | Escenas con altura de terreno y múltiples plantas se representan en 3D respetando colisiones y techos. | — |

---

### Módulo 3 — Movimiento Táctico (`MOV`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| MOV-001 | Arrastre individual de tokens 2D y 3D | Arrastrar tokens propios o del DM con imantado a cuadrícula, persistencia en DB y sincronización `move_token`; autorización autoritativa en servidor pendiente. | Roll20 / Nivel20 | Confirmado; código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/ws.rs` | `B2D-003`, `ADM-002`, `SEG-002` | Alta | Arrastre, persistencia en SQLite y sincronización WS funcionan; **no debe considerarse completo hasta cerrar Hito S1** con validación autoritativa de permisos, propiedad y rango en servidor. | `PR #8` |
| MOV-002 | Movimiento grupal sincronizado | Selección múltiple por Shift+Click o caja (`isBoxSelecting`) y movimiento simultáneo vía `move_tokens`. | Roll20 | Confirmado; código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `server/src/ws.rs` | `MOV-001` | Alta | Validar en servidor cada token del lote (propiedad, capa bloqueada, colisión opcional) y soportarlo también en 3D. | `PR #8` |
| MOV-003 | Bloqueo por paredes y puertas cerradas | Impedir a jugadores atravesar segmentos de pared, ventana o puerta cerrada (`isMovementBlocked`). | Roll20 | Confirmado ("Walls block movement"); código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte` | `PAR-001`, `PAR-002` | Alta | La validación debe existir también en el servidor para evitar saltos por WebSocket manipulado y considerar tokens grandes (`size > 1`). | — |
| MOV-004 | Recorrido con puntos de paso (waypoints) y límite de velocidad | Trazar ruta segmentada al arrastrar mostrando coste acumulado en pies/celdas y alertando/restringiendo si supera `sheet.speed`. | Roll20 / Propuesta propia | Confirmado en Roll20 (waypoints durante arrastre) | confirmado | pendiente | `client/src/board/VttBoard.svelte`, `client/src/lib/board2d.ts` | `MOV-001`, `MED-001`, `MED-002` | Alta | Pulsar tecla/clic secundario añade waypoint visible; muestra pies restantes según `speed` y `diagonal_rule`; `Escape` cancela sin mover. | — |
| MOV-005 | Estela de movimiento (trail) e interpolación visual | Registro persistido de `last_trail` al mover y animación suave (tween/lerp) entre origen y destino. | Propuesta propia | `last_trail` existe en `protocol.ts`; sin interpolación | propuesta propia | parcial | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/ws.rs` | `MOV-001` | Media | Al recibir `token_moved`/`tokens_moved`, los tokens interpolan suavemente su posición y muestran estela opcional. | — |
| MOV-006 | Movimiento por teclado (flechas / WASD) | Desplazamiento celda a celda de tokens seleccionados mediante teclado respetando permisos y colisiones. | Roll20 | Confirmado (flechas de teclado) | confirmado | pendiente | `client/src/board/VttBoard.svelte`, `client/src/lib/board2d.ts` | `MOV-001`, `MOV-003`, `B2D-005` | Media | Flechas mueven una celda respetando `isEditableElement`, bloqueo de capa y paredes. | — |

---

### Módulo 4 — Medición de Distancias (`MED`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| MED-001 | Regla de medición en pies y celdas | Medir distancia entre dos puntos mostrando distancia en `ft` y número de casillas. | Roll20 / QuarkMat | Confirmado; código verificado (`measureCells`) | confirmado | parcial | `client/src/board/VttBoard.svelte` | `B2D-003` | Alta | Funciona en 2D y debe replicarse en 3D y permitir compartir medición visible con otros jugadores opcionalmente. | — |
| MED-002 | Reglas diagonales configurables | Soporte de `free`, `dnd5e` (5-10-5 alterno), `euclidean` y `manhattan` en `GridConfig.diagonal_rule`. | Roll20 | Confirmado (reglas diagonales D&D 5e/3.5e/euclidiana) | confirmado | implementado | `client/src/board/VttBoard.svelte`, `client/src/lib/protocol.ts`, `server/src/ws.rs` | `B2D-003`, `MED-001` | Alta | El cambio de `diagonal_rule` se guarda por escena y altera el cálculo en regla y futuro tracker de movimiento. | — |
| MED-003 | Plantillas AoE (círculo, cono, cubo, línea) | Dibujo temporal o fijado (`PinnedTemplate`) de áreas de conjuro/efecto en 2D. | Roll20 / QuarkMat | Confirmado en QuarkMat y Roll20; código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `server/src/ws.rs` | `MED-001`, `MED-002` | Alta | Fijar plantillas persiste en `templates_json`; falta renderizado 3D, edición/borrado individual y conexión con combate automático. | — |
| MED-004 | Detección geométrica de tokens en área | Calcular exactamente qué tokens quedan dentro o tocando una plantilla círculo, cono, cubo o línea (considerando tamaño `size`). | Propuesta propia / Nivel20 | Pendiente en repositorio | propuesta propia | pendiente | Nuevo helper compartido `client/src/lib/aoe.ts` + validación servidor | `MED-003`, `COM-002` | Alta | Un token de tamaño 1x1, 2x2 o 3x3 se marca si su caja/círculo intersecta el área según la regla configurada. | — |

---

### Módulo 5 — Herramientas de Dibujo (`DIB`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| DIB-001 | Trazo libre y texto en mapa | Dibujar líneas a mano alzada (`draw_free`) y etiquetas de texto (`draw_text`) asignadas a capa y color. | Roll20 | Confirmado (dibujo libre y texto); código verificado | confirmado | implementado | `client/src/board/VttBoard.svelte`, `client/src/App.svelte`, `server/src/ws.rs` | `B2D-001`, `CAP-001` | Media | Los trazos y textos persisten en `drawings_json`, respetan visibilidad/bloqueo de capa y se limpian con `clear_drawings`. | — |
| DIB-002 | Formas geométricas, selector y borrador parcial | Rectángulos, círculos, polígonos, selección/movimiento/borrado de un dibujo individual y deshacer. | Roll20 | Confirmado en Roll20 (formas y selección de dibujos) | confirmado | pendiente | `client/src/board/VttBoard.svelte`, `server/src/protocol.rs` | `DIB-001`, `MAP-006` | Baja | Poder seleccionar y borrar o mover un trazo individual sin limpiar todos los dibujos de la escena. | — |

---

### Módulo 6 — Editor de Mapas (`MAP`) — Módulo Central Separado

> El editor de mapas inspirado funcionalmente en **Dungeondraft**, **Crosshead Studios** y **Nimblehold** será un módulo o vista propia separada del tablero de juego en tiempo real, capaz de producir escenas editables y exportables consumidas por 2D y 3D.

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| MAP-001 | Espacio de trabajo dedicado del editor de mapas | Vista/modo separado del tablero de juego con lienzo de construcción, paleta de herramientas, inspector y selector de capas. | Dungeondraft / Crosshead Nimblehold | [Dungeondraft](https://dungeondraft.net/) (confirmado); [Nimblehold](https://crossheadstudios.com/nimblehold/) (en desarrollo) | confirmado | pendiente | Nueva vista `client/src/editor/MapEditor.svelte` | `B2D-001`, `CAP-001` | Alta | Entrar al editor permite crear/editar un mapa sin interferir con una sesión activa hasta publicar/asignar la escena. | — |
| MAP-002 | Gestión de escenas reutilizables y plantillas | Guardar mapas como escenas reutilizables entre campañas o plantillas base de encuentro. | Crosshead / Roll20 | [Crosshead](https://crossheadstudios.com/) (prefabs); [Roll20](https://roll20.net/) (escenas) | confirmado | parcial | `server/src/db.rs` (`clone_scene`), futuro catálogo de plantillas | `MAP-001`, `CAP-002` | Media | Un mapa creado en el editor puede clonarse e instanciarse en cualquier campaña del usuario. | — |
| MAP-003 | Exportación e importación de mapas (PNG/JSON/UVTT) | Exportar mapas a imagen (con/sin rejilla), JSON editable nativo y formato compatible `.dd2vtt` (paredes, puertas, luces). | Dungeondraft / Nimblehold | [Dungeondraft](https://dungeondraft.net/) (`.dd2vtt`, PNG; verif. 2026-12-10); importación ya existe | confirmado | parcial | `client/src/App.svelte` (importador UVTT), nuevo exportador | `MAP-001`, `PAR-001`, `ILU-001` | Media | Exportar e reimportar un mapa conserva dimensiones, rejilla, paredes, puertas y fuentes de luz sin pérdida. | — |
| MAP-004 | Copiar, pegar, duplicar y rotar elementos | Operaciones estándar de portapapeles y transformación sobre objetos, grupos, habitaciones y prefabs. | Dungeondraft / Crosshead Nimblehold | [Dungeondraft](https://dungeondraft.net/) (confirmado); [Nimblehold](https://crossheadstudios.com/nimblehold/) (copy-paste edificios en beta) | beta | pendiente | `client/src/editor/*` | `MAP-001`, `OBJ-002` | Alta | Ctrl+C/Ctrl+V/Ctrl+D y rotación precisa funcionan sobre elementos individuales y selecciones múltiples. | — |
| MAP-005 | Agrupación de objetos y prefabs | Agrupar múltiples props/paredes/suelos como un bloque móvil o prefab reutilizable (ej. mesa con sillas, puesto de mercado). | Crosshead / Dungeondraft | [Crosshead](https://crossheadstudios.com/) (Prefab packs) / [Dungeondraft](https://dungeondraft.net/) (herramienta de prefabs) | confirmado | pendiente | `client/src/editor/*`, `server/src/db.rs` | `MAP-004`, `OBJ-001` | Media | Guardar un grupo como prefab y colocarlo en una operación manteniendo posiciones relativas. | — |
| MAP-006 | Pila Deshacer / Rehacer (Undo / Redo) | Historial transaccional de comandos de edición (Ctrl+Z / Ctrl+Y) en el editor y acciones reversibles. | Dungeondraft / Crosshead Nimblehold | [Dungeondraft](https://dungeondraft.net/) / [Nimblehold](https://crossheadstudios.com/nimblehold/) | confirmado | pendiente | `client/src/lib/history.ts` (nuevo) | `MAP-001` | Alta | Al menos 50 pasos de deshacer/rehacer cubren pintura de terreno, paredes, objetos y propiedades. | — |
| MAP-007 | Guardado automático y recuperación | Persistencia periódica automática del proyecto de mapa en cliente/servidor para evitar pérdida de trabajo. | Propuesta propia / Dungeondraft | Pendiente en repositorio | propuesta propia | pendiente | `client/src/editor/*`, `server/src/db.rs` | `MAP-001`, `SYN-001` | Alta | Cambios en el editor se guardan automáticamente tras pausa breve sin bloquear el renderizado. | — |
| MAP-008 | Integración directa con tablero 2D y 3D | Publicar o enlazar el mapa construido como escena activa de campaña con soporte de capas, paredes, iluminación y alturas en 2D/3D. | Propuesta propia / QuarkMat | Pendiente en repositorio | propuesta propia | pendiente | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/ws.rs` | `MAP-001`, `B2D-001`, `B3D-002` | Alta | Al guardar/publicar un mapa del editor, se renderiza inmediatamente en el tablero 2D y 3D de la sala. | — |

---

### Módulo 7 — Creación de Terrenos (`TER`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| TER-001 | Pinceles y mezcla de texturas de terreno | Pintar biomas (hierba, tierra, piedra, arena, nieve) con brochas suaves y mezcla por capas/splatmap. | Dungeondraft / Crosshead (recursos) | [Dungeondraft](https://dungeondraft.net/) (Terrain & Material tools) + [Crosshead packs](https://crossheadstudios.com/dungeondraft/) (texturas; verif. 2026-12-10) | confirmado | pendiente | `client/src/editor/*` | `MAP-001` | Alta | Pintar varias texturas sobre el lienzo con transiciones suaves, radio ajustable y soporte undo/redo. | — |
| TER-002 | Montañas, laderas y elevaciones | Trazado de acantilados, pendientes, crestas y mapas de altura con sombreado automático y posible reflejo 3D. | Crosshead Nimblehold | [Nimblehold](https://crossheadstudios.com/nimblehold/) (Mountain tools en beta; verif. 2026-12-10) | beta | pendiente | `client/src/editor/*`, `client/src/board/VttBoard3D.svelte` | `TER-001`, `MAP-001` | Media | Definir niveles de elevación con sombreado visual en 2D y malla de relieve en 3D. | — |
| TER-003 | Ríos, lagos, cascadas y costas | Herramienta de agua con trazado de cauce, orillas integradas, cascadas en desniveles y reflejos/animación opcional. | Crosshead Nimblehold / Dungeondraft | [Nimblehold](https://crossheadstudios.com/nimblehold/) (Water/River/Waterfall en beta; verif. 2026-12-10) | beta | pendiente | `client/src/editor/*` | `TER-001`, `TER-002` | Media | Trazar cuerpos de agua con borde automático y transición limpia en acantilados. | — |
| TER-004 | Caminos y senderos integrados | Trazado spline/polilínea de caminos de tierra, adoquín o puente que se funden con el terreno circundante. | Crosshead Nimblehold / Dungeondraft | [Nimblehold](https://crossheadstudios.com/nimblehold/) (Path/Road tool en beta; verif. 2026-12-10) | beta | pendiente | `client/src/editor/*` | `TER-001` | Media | Dibujar caminos curvos editables por nodos con ancho variable y mezcla de bordes. | — |

---

### Módulo 8 — Construcción de Habitaciones y Edificios (`EDI`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| EDI-001 | Generación de habitaciones, suelos y texturas | Trazar rectángulos/polígonos de habitación que generan automáticamente suelo texturizado y paredes perimetrales. | Dungeondraft / Crosshead Nimblehold | [Dungeondraft](https://dungeondraft.net/) (Building tool confirmado); [Nimblehold](https://crossheadstudios.com/nimblehold/) (beta; verif. 2026-12-10) | beta | pendiente | `client/src/editor/*`, `PAR-001` | `MAP-001`, `TER-001` | Alta | Al trazar una habitación, se crean suelo y paredes bloqueadoras listas para iluminación y movimiento. | — |
| EDI-002 | Edificios, techos y múltiples niveles | Estructuras con pisos apilados (sótano, planta baja, superior), techos con alero y ocultación automática al entrar tokens. | Crosshead / Dungeondraft / Nimblehold | [Crosshead](https://crossheadstudios.com/) (assets modulares de techos); [Dungeondraft](https://dungeondraft.net/) (niveles/capas); [Nimblehold](https://crossheadstudios.com/nimblehold/) (beta) | beta | parcial (capa `roofs` existe sin ocultación automática ni pisos) | `client/src/editor/*`, `client/src/board/*` | `EDI-001`, `CAP-001` | Media | Cambiar de planta o pasar bajo un techo oculta la capa superior para los tokens interiores sin romper colisiones. | — |
| EDI-003 | Escaleras y transiciones entre niveles | Colocación de escaleras, trampillas o rampas que conectan niveles o escenas con teletransporte/cambio de piso asistido. | Crosshead / Propuesta propia | Confirmado como asset arquitectónico; transición automática propuesta propia | propuesta propia | pendiente | `client/src/editor/*`, `server/src/ws.rs` | `EDI-002`, `PAR-001` | Baja | Escaleras comunican visualmente niveles y opcionalmente trasladan el token entre pisos. | — |

---

### Módulo 9 — Paredes, Puertas y Ventanas (`PAR`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| PAR-001 | Paredes con bloqueo de visión y movimiento | Trazado de segmentos de pared (`Wall`) que bloquean rayos de visibilidad y arrastre de jugadores en 2D y 3D. | Roll20 / Dungeondraft | Confirmado; código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/ws.rs` | `B2D-001`, `VIS-001` | Alta | Añadir validación de pared en servidor, edición/borrado individual de segmentos (actualmente solo `clear_walls`) y alturas configurables. | — |
| PAR-002 | Puertas interactivas (abrir/cerrar/bloquear) | Portales clicables en 2D y 3D que alternan estado abierto/cerrado (`toggle_door`) abriendo paso a visión y movimiento. | Roll20 / Nimblehold | Confirmado; código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/ws.rs` | `PAR-001` | Alta | Añadir estado de cerradura (solo DM puede abrir puerta cerrada con llave) y autorización por sala. | — |
| PAR-003 | Ventanas y barreras unidireccionales | Ventanas que dejan pasar luz/visión pero bloquean movimiento, más paredes unidireccionales (acantilados/miradores). | Roll20 | Confirmado (`window` y `one-way barriers` en Roll20) | confirmado | parcial (`window` existe, falta `one-way`) | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/protocol.rs` | `PAR-001` | Media | Ventanas permiten visión y bloquean movimiento; barreras unidireccionales bloquean desde un único lado del segmento. | — |
| PAR-004 | Paredes estilizadas con pilares y altura (editor) | Paredes decoradas con textura, grosor, pilares en esquinas y altura en el editor de mapas. | Crosshead Nimblehold / Dungeondraft | Confirmado/Beta en Nimblehold (height, double-sided walls, pillars) | beta | pendiente | `client/src/editor/*`, `client/src/board/VttBoard3D.svelte` | `PAR-001`, `MAP-001` | Media | Las paredes del editor combinan geometría visual estilizada con los segmentos lógicos de colisión/visión. | — |

---

### Módulo 10 — Objetos y Decoración (`OBJ`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| OBJ-001 | Colocación y edición de props en mapa | Props (`MapProp`) con icono, imagen o modelo 3D, tamaño, rotación, capa, bloqueo y luz emitida. | Roll20 / Dungeondraft | Confirmado; código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `AssetsPropsModal.svelte`, `SceneryGalleryModal.svelte`, `server/src/ws.rs` | `B2D-001`, `GAL-001` | Alta | Unificar flujo de creación entre props 2D y escenografía 3D y habilitar arrastre/edición de props también en 3D. | — |
| OBJ-002 | Recoloreado modular y variantes de objetos | Cambiar colores por parte del objeto (ej. manta/madera de cama, follaje estacional) y alternar variantes sin duplicar assets. | Crosshead Nimblehold / Dungeondraft | Beta en Nimblehold (recolor modular); confirmado tags estacionales Crosshead | beta | pendiente | `client/src/editor/*`, `client/src/lib/models3d/sceneryCatalog.ts` | `OBJ-001`, `MAP-001` | Baja | El usuario puede elegir variante o paleta tintada al colocar un mueble/árbol y conservarla al guardar escena. | — |
| OBJ-003 | Pines interactivos vinculados a documentos | Marcadores (`MapPin`) en el mapa ligados a entradas del Diario/Handouts y visibilidad opcional para jugadores. | Roll20 | Confirmado (map pins); código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `client/src/App.svelte`, `server/src/ws.rs` | `B2D-001`, `CHT-004` | Media | Filtrar pines con `visible_to_players: false` en el servidor antes de enviarlos a jugadores y renderizarlos también en 3D. | — |

---

### Módulo 11 — Capas y Escenarios (`CAP`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| CAP-001 | Sistema de 7 capas con visibilidad y bloqueo | Capas ordenadas (`floor`, `furniture`, `rivals`, `tokens`, `environment`, `roofs`, `gm`) con estado `hidden` y `locked`. | Nivel20 / Roll20 | Confirmado; código verificado (`LAYER_RENDER_ORDER`) | confirmado | parcial | `client/src/lib/protocol.ts`, `VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/ws.rs` | `B2D-001`, `ADM-002` | Alta | La capa `gm` y elementos en capas ocultas no deben enviarse a jugadores desde el servidor. | — |
| CAP-002 | Gestión multiescena y cambio instantáneo | Crear, renombrar, clonar, borrar y cambiar escenas (`switch_scene`) dentro de una campaña, trayendo jugadores. | Roll20 / QuarkMat | Confirmado; código verificado | confirmado | parcial | `client/src/App.svelte`, `server/src/db.rs`, `server/src/ws.rs` | `CAM-001`, `ADM-002` | Alta | Corregir IDOR en `SwitchScene` validando `scene.room_id == current_room_id` y exigir rol DM. | — |
| CAP-003 | Zonas de aparición (Spawn Zone) | Marcador por escena donde aparecen automáticamente los tokens o encuentros invocados. | Propuesta propia | Código verificado (`SpawnZone` en `protocol.ts` y tableros) | propuesta propia | parcial | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `App.svelte` | `CAP-002`, `BES-003` | Media | `handleSpawnEncounter` y nuevos tokens deben usar `spawnZone` (o centro de vista) en lugar de `150, 150` fijo. | — |

---

### Módulo 12 — Iluminación Dinámica (`ILU`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ILU-001 | Fuentes de luz en tokens y props | Luz radial (`light_radius`, `light_color`) en tokens y props en 2D y hasta 12 `PointLight` en 3D. | Roll20 / Dungeondraft | Confirmado; código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `TokenEditorModal.svelte` | `VIS-001`, `PAR-001` | Alta | La luz en 2D debe respetar oclusión por paredes para todos los observadores y diferenciarse de visión en oscuridad (luz brillante vs tenue). | — |
| ILU-002 | Luz brillante, tenue, oscuridad mágica y parpadeo | Distinción entre radio brillante/tenue, antorchas animadas y zonas de oscuridad mágica. | Roll20 | Confirmado (bright/dim light en Roll20) | confirmado | pendiente | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/protocol.rs` | `ILU-001` | Media | Configurar radio brillante y tenue por fuente con atenuación visual diferenciada. | — |
| ILU-003 | Iluminación ambiental y presets solares/nocturnos | Presets (`dawn`..`night`), ángulo solar, color, intensidad y cielo en `AmbientSettings`; persiste duplicidad con `ambient_light` legado y falta autorización DM en servidor. | Crosshead Nimblehold / QuarkMat | Beta en Nimblehold (iluminación interior); código verificado | beta | parcial | `client/src/components/AmbiencePanel.svelte`, `VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/ws.rs` | `B2D-001`, `B3D-001`, `ADM-002` | Media | Eliminar la duplicidad con el campo legado `ambient_light`, validar permisos DM en servidor y mantener `AmbientSettings` como única fuente sincronizada. | — |

---

### Módulo 13 — Sombras y Visibilidad (`VIS`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| VIS-001 | Polígono de visibilidad raycast 2D | Cálculo de línea de visión (`computeVisibilityPolygon`) para tokens del jugador con recorte por paredes, puertas cerradas y cono de visión (`vision_angle`). | Roll20 | Confirmado (Dynamic Lighting); código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte` | `PAR-001`, `TOK-002` | Alta | Hoy se calcula solo en cliente (los datos ocultos siguen en memoria del navegador); debe combinarse con filtrado servidor y paridad 3D. | — |
| VIS-002 | Visión en oscuridad (Darkvision) y sentidos especiales | Diferenciar visión normal vs visión en oscuridad en escala de grises o alcance ampliado desde `sheet`/`MonsterTemplate`. | Roll20 / D&D 5e | Confirmado en Roll20 (Night Vision) | confirmado | pendiente | `client/src/board/VttBoard.svelte`, `client/src/lib/dnd5e.ts` | `VIS-001`, `ILU-002` | Media | Un personaje con `darkvisionFt: 60` ve en escala de grises hasta 60 ft en oscuridad total sin requerir fuente de luz. | — |
| VIS-003 | Sombras proyectadas dinámicas en editor y tablero | Sombras coherentes con dirección solar/luces y altura de muros/objetos. | Crosshead Nimblehold | Confirmado/Beta (height mapping para sombras) | beta | parcial (sombras 3D existen en Three.js; no en 2D/editor) | `client/src/board/VttBoard3D.svelte`, futuro `VttBoard.svelte` | `ILU-001`, `PAR-004` | Baja | Las luces locales y solares proyectan sombras consistentes en 3D y modo 2D avanzado. | — |

---

### Módulo 14 — Niebla de Guerra (`FOG`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| FOG-001 | Niebla manual y explorador de memoria 2D | Activar/desactivar niebla (`fogEnabled`), memoria de exploración (`fogExplorer`), pincel `fog_reveal` y `reset_fog`. | Nivel20 / Roll20 | Confirmado; código verificado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `server/src/ws.rs` | `VIS-001`, `ADM-002` | Alta | Persistir memoria explorada por jugador/escena sin depender solo del canvas cliente, replicarla en 3D y validar rol DM al revelar/resetear. | — |
| FOG-002 | Ocultación autoritativa de tokens tras niebla/muros | El servidor o motor de visibilidad evita revelar tokens enemigos fuera de línea de visión del jugador. | Roll20 / QuarkMat | Confirmado | confirmado | parcial | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/ws.rs` | `FOG-001`, `SEG-004` | Alta | Un jugador no recibe ni ve coordenadas en tiempo real de enemigos detrás de muros cerrados o en niebla no explorada. | — |

---

### Módulo 15 — Animaciones Ambientales (`AMB`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| AMB-001 | Clima dinámico 2D y 3D (lluvia, nieve, tormenta, niebla, polvo) | Partículas y densidad de niebla configurables vía `AmbiencePanel.svelte` sincronizados en `ambience_json`; persiste campo `weather` legado y falta autorización DM en servidor. | Crosshead / Propuesta propia | Código verificado (`updateWeather`, `AmbiencePanel.svelte`) | propuesta propia | parcial | `client/src/components/AmbiencePanel.svelte`, `VttBoard.svelte`, `VttBoard3D.svelte`, `server/src/ws.rs` | `ILU-003`, `ADM-002` | Baja | Eliminar el campo legado `weather` paralelo, exigir rol DM en servidor y mantener `AmbientSettings` como única fuente de verdad. | — |
| AMB-002 | Relámpagos sincronizados y audio ambiental | Destello `trigger_lightning` sincronizado entre clientes y fallo SFX actual. | Propuesta propia | Código verificado (`App.svelte:543`) | propuesta propia | parcial | `client/src/App.svelte`, `client/src/lib/audio.ts`, `VttBoard.svelte`, `VttBoard3D.svelte` | `AMB-001` | Baja | Corregir `audioEngine.playSfx('spell')` por `'thunder'` en `lightning_triggered` para que el rayo suene en todos los clientes. | — |
| AMB-003 | Mapas animados y exportación de video/bucle | Soporte para fondos animados (WebM/MP4 o capas de agua/fuego animadas en editor) y reproducción fluida en 2D/3D. | Crosshead Nimblehold / Roll20 | Anunciado en Nimblehold (exportación animada); confirmado mapas animados en Roll20 | anunciado | pendiente | `client/src/board/VttBoard.svelte`, `client/src/editor/*`, `client/src/lib/security.ts` | `MAP-001`, `SEG-005` | Baja | Reproducir fondos animados validados en 2D/3D con control de calidad gráfica y pausa. | — |

---

### Módulo 16 — Tokens y Miniaturas (`TOK`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| TOK-001 | CRUD, duplicación y avatar de tokens | Crear, editar (`TokenEditorModal`), duplicar (`duplicate_token`) y eliminar tokens con avatar URL o archivo WebP. | Roll20 / Nivel20 | Confirmado; código verificado | confirmado | parcial | `client/src/components/TokenEditorModal.svelte`, `App.svelte`, `server/src/ws.rs` | `SYN-001`, `ADM-002` | Alta | Corregir bug serde `Option<Option<T>>` en `UpdateToken` para poder limpiar `avatar`, `owner`, `initiative` y `model_id` a `null`. | `PR #6` |
| TOK-002 | Barra de acciones tácticas del token | Barra contextual (`TokenActionBar.svelte`) con PV, PG temporales, CA, ataques, conjuros, atributos, habilidades, rotación, aura y gestión. | Roll20 ("Token Actions") / Nivel20 | Confirmado; código verificado | confirmado | implementado | `client/src/components/TokenActionBar.svelte`, `client/src/App.svelte` | `TOK-001`, `PER-001` | Alta | La barra refleja al instante cambios del token y dispara acciones conectadas al socket. | `PR #6` |
| TOK-003 | Modos 2D (círculo/imagen) y 3D (standee/plano/modelo 3D) | Representación configurable en 2D y 3D con 48 miniaturas procedurales en `miniaturesCatalog.ts`. | QuarkMat / Propuesta propia | Código verificado (`MiniaturesGalleryModal.svelte`) | propuesta propia | implementado | `client/src/components/MiniaturesGalleryModal.svelte`, `client/src/lib/models3d/miniaturesCatalog.ts`, `VttBoard.svelte`, `VttBoard3D.svelte` | `TOK-001`, `B3D-001` | Media | Cambiar `display_2d`, `display_3d` o `model_id` actualiza inmediatamente el token en 2D y 3D. | `PR #6`, `PR #8` |
| TOK-004 | Propiedad, equipos y ocultación de nombre | Campos `owner`, `team` (`players`, `allies`, `rivals`, `neutral`) y `hide_name` para ocultar identidad de enemigos. | Nivel20 / Roll20 | Confirmado; código verificado | confirmado | parcial | `client/src/lib/board2d.ts`, `CharactersSidebarPanel.svelte`, `server/src/ws.rs` | `TOK-001`, `SEG-004` | Alta | Cuando `hide_name == true`, el servidor debe enmascarar `label` y ficha privada antes de enviar a jugadores no DM. | `PR #6` |

---

### Módulo 17 — Galerías de Recursos (`GAL`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| GAL-001 | Biblioteca de assets y carpetas (REST `/api/assets`) | Guardar URLs/imágenes en carpetas con visibilidad (`private`/`public`) y etiquetas, reutilizables como mapa o token. | Roll20 ("Art Library") | Confirmado; código verificado | confirmado | parcial | `client/src/components/AssetsPropsModal.svelte`, `TokenEditorModal.svelte`, `server/src/ws.rs`, `server/src/db.rs` | `SEG-005` | Media | No existe subida binaria multipart (solo `url`/base64 en JSON), falta autenticación y falta validar `url` al aplicar desde `AssetsPropsModal`. | — |
| GAL-002 | Galerías 3D de miniaturas y escenografía | Miniaturas con vista previa WebGL offscreen (`thumbnailRenderer.ts`) y escenografía procedural (48 miniaturas + 78 props). | Crosshead (bibliotecas) / Propuesta propia | Código verificado | propuesta propia | implementado | `client/src/components/MiniaturesGalleryModal.svelte`, `SceneryGalleryModal.svelte`, `client/src/lib/models3d/*` | `B3D-001`, `TOK-003` | Media | Las miniaturas renderizan miniaturas consistentes y permiten asignar al token o generar nuevo token/prop en el mapa. | `PR #6` |
| GAL-003 | Biblioteca de recursos de mapa (Crosshead-like) | Paquetes organizados de suelos, paredes, techos, mobiliario y vegetación etiquetados por bioma/tema para el editor. | Crosshead Studios | Confirmado (paquetes temáticos y etiquetas estacionales en Crosshead) | confirmado | pendiente | `client/src/editor/*`, `server/src/db.rs` | `MAP-001`, `GAL-001` | Media | Buscar recursos por categoría, bioma y etiquetas y arrastrarlos al editor de mapas. | — |

---

### Módulo 18 — Personajes y Fichas (`PER`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| PER-001 | Ficha completa D&D 5e (`CharacterSheet`) | Atributos, competencias en salvaciones/habilidades, CA, ataques, conjuros/espacios/puntos de hechizo, recursos, equipo, monedas, compañeros y notas. | Nivel20 / Roll20 | Confirmado; código verificado | confirmado | implementado | `client/src/components/CharacterSheetModal.svelte`, `client/src/lib/dnd5e.ts`, `protocol.ts` | `TOK-001`, `SYN-001` | Alta | Toda edición persiste vía `update_token` y se sincroniza entre DM y propietario. | — |
| PER-002 | Asistente de creación de personajes (6 pasos) | Creador D&D 5e (21 razas, 13 clases, 14 trasfondos, asignación/compra/4d6kh3, equipo, modo universal y multiclase). | Nivel20 / Roll20 | Confirmado ("creación asistida" en Nivel20); código verificado | confirmado | implementado | `client/src/components/CharacterCreatorModal.svelte`, `client/src/lib/dnd5e.ts` | `PER-001`, `CMP-001` | Alta | Genera token + `CharacterSheet` completo y funcional listo para usar en el tablero. | — |
| PER-003 | Panel lateral de personajes y filtros | Listado en barra lateral con roles (`PJ`, `Aliado`, `Neutral`, `Rival`, `DM`), búsqueda, turno activo y resumen de stats. | Nivel20 | Confirmado; código verificado | confirmado | implementado | `client/src/components/CharactersSidebarPanel.svelte` | `PER-001`, `TOK-004` | Media | Respeta clasificación unificada por rol y sincroniza selección/apertura de ficha. | `PR #5` |
| PER-004 | Importador de fichas PDF (Nivel20) y exportador PDF | Extracción de texto PDF en cliente (`DecompressionStream`) y generación de ficha imprimible HTML segura. | Nivel20 | Confirmado (exportación PDF en Nivel20); código verificado | confirmado | parcial | `client/src/lib/pdfSheetImporter.ts`, `client/src/components/CharacterSheetModal.svelte` | `PER-001`, `SEG-005` | Media | Eliminar preset hardcodeado específico y añadir pruebas unitarias para el parser de PDFs de Nivel20. | — |
| PER-005 | Salvaciones contra la muerte en barra rápida y progresión multiclase real | Exponer `death_saves_success/fail` en `TokenActionBar` y soportar tabla real de niveles multiclase (dados de golpe y espacios combinados). | Nivel20 / D&D 5e | Confirmado en Nivel20 | confirmado | parcial (salvaciones muerte solo en modal; multiclase básica) | `client/src/components/TokenActionBar.svelte`, `CharacterSheetModal.svelte`, `dnd5e.ts` | `PER-001` | Media | Tirar salvación contra muerte desde barra rápida actualiza los contadores y notifica al chat. | — |

---

### Módulo 19 — Criaturas y Bestiario (`BES`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| BES-001 | Bestiario SRD 5.1 y monstruos personalizados | Consulta de monstruos base + creación/edición/borrado (`save_monster`, `delete_monster`) persistido en SQLite. | Nivel20 / Roll20 | Confirmado; código verificado | confirmado | parcial | `client/src/components/BestiaryModal.svelte`, `server/src/bestiary.rs`, `server/src/db.rs` | `SYN-001`, `ADM-002` | Alta | Corregir IDs duplicados `"srd-wolf"` y `"srd-bugbear"` en `bestiary.rs` para insertar los 34 monstruos sin colisiones y exigir rol DM al editar/borrar. | — |
| BES-002 | Constructor de encuentros por XP/VD | Cálculo de dificultad de encuentro 5e según nivel y número de PJs y multiplicadores de grupo; `CR_XP_MAP` sigue duplicado respecto a `fiveEToolsImport.ts`. | Nivel20 / D&D 5e | Código verificado (`BestiaryModal.svelte`) | confirmado | parcial | `client/src/components/BestiaryModal.svelte`, `client/src/lib/fiveEToolsImport.ts` | `BES-001` | Media | Unificar `CR_XP_MAP` compartido con `fiveEToolsImport.ts` y cubrir cálculo de umbrales con pruebas unitarias. | — |
| BES-003 | Despliegue en lote con PG tirados e iniciativa de patrulla | Invocar múltiples criaturas (`spawn_encounter`) tirando PG por `hp_formula` en servidor y agrupando `patrol_id`. | Propuesta propia | Código verificado (`ws.rs:1772`) | propuesta propia | parcial | `client/src/App.svelte`, `server/src/ws.rs` | `BES-001`, `CAP-003`, `DAD-001` | Media | Usar `spawn_zone` o centro de vista en lugar de `(150, 150)` fijo y enlazar `model_id` de `miniaturesCatalog.ts` en `MonsterTemplate`. | — |

---

### Módulo 20 — Ataques y Acciones (`ATA`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ATA-001 | Acciones de ataque y multiataque en ficha/barra | Definición de `SheetAction` (`attack_bonus`, `damage_formula`, `multiattack_reps`, `recharge`, `folder`) con tirada rápida al chat. | Nivel20 / Roll20 | Confirmado; código verificado | confirmado | parcial | `client/src/components/TokenActionBar.svelte`, `CharacterSheetModal.svelte`, `App.svelte` | `PER-001`, `DAD-001` | Alta | Recarga (`recharge`) debe tirarse en servidor (no `Math.random()`) y añadir metadatos estructurados (`damage_type`, `range_ft`, `resolution_type`, `crit_range`) para combate automático. | — |
| ATA-002 | Tiradas de acción en botón rápido configurable | Botones rápidos personalizables por token o barra que combinan texto al chat, macro y tirada de ataque/habilidad. | Nivel20 / Roll20 ("Token Actions") | Confirmado en Nivel20 y Roll20 | confirmado | parcial | `client/src/components/TokenActionBar.svelte`, `App.svelte` | `ATA-001`, `DAD-002` | Media | Permitir anclar acciones/macros propias directamente en la barra rápida del jugador. | — |

---

### Módulo 21 — Conjuros (`CON`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| CON-001 | Lista de conjuros, espacios y puntos de hechizo | Registro de `SpellEntry`, espacios por nivel (`spell_slots`), Magia de Pacto y Puntos de Hechizo opcionales (`use_spell_points`). | Nivel20 / D&D 5e | Confirmado; código verificado | confirmado | implementado | `client/src/components/CharacterSheetModal.svelte`, `TokenActionBar.svelte`, `dnd5e.ts` | `PER-001` | Alta | Al lanzar un conjuro se descuenta el espacio/puntos y se persiste el estado del token. | — |
| CON-002 | Metadatos estructurados de conjuro para combate y escalado | Normalizar `save_ability` (`STR..CHA` vs `ATAQUE`), agregar `resolution_type`, `damage_type`, `half_on_save`, `is_healing`, `range_ft`, `aoe_shape`, `aoe_size_ft`, `upcast_formula` y `applied_condition`. | Nivel20 / Roll20 | Confirmado en Roll20/Nivel20 (datos de ataque/salvación/upcast en ficha) | confirmado | pendiente | `client/src/lib/protocol.ts`, `dnd5e.ts`, `fiveEToolsImport.ts`, `server/src/protocol.rs` | `CON-001`, `CMP-001` | Alta | Todo conjuro del compendio/creador distingue inequívocamente ataque de conjuro, salvación o efecto automático y escala al lanzarse en nivel superior. | — |
| CON-003 | Control de concentración y pruebas automáticas al recibir daño | Marcador de concentración y tirada automática de CON (CD = máx(10, daño/2)) al perder PG (`adjustTokenHp`). | Roll20 / D&D 5e | Código verificado (`App.svelte:1091-1106`) | propuesta propia | parcial | `client/src/App.svelte`, `client/src/components/TokenActionBar.svelte` | `CON-001`, `EFE-001` | Media | Vincular la concentración al conjuro concreto activo (no solo etiqueta genérica) y ejecutar la tirada desde la autoridad del servidor. | — |

---

### Módulo 22 — Tiradas de Ataque (`TAT`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| TAT-001 | Tirada de ataque vs CA de objetivo(s) | Resolver `1d20` (o `2d20kh1`/`2d20kl1` por ventaja/desventaja) + bonificador contra la CA del token objetivo, detectando crítico natural y pifia. | Roll20 / Propuesta propia | Ver Parte 3A; hoy solo tira al chat sin comparar CA | propuesta propia | pendiente | `server/src/dice.rs`, `server/src/ws.rs`, `client/src/App.svelte` | `ATA-001`, `COM-001`, `DAD-001` | Alta | El servidor evalúa impacto/fallo/crítico contra la CA autoritativa del objetivo y dobla dados de daño en crítico. | — |
| TAT-002 | Regla de no-confusión ataque vs salvación | Garantizar que un ataque con tirada de ataque nunca se resuelva como salvación y viceversa. | Requisito explícito del usuario | Ver Parte 3A | propuesta propia | pendiente | `client/src/lib/protocol.ts`, `server/src/ws.rs` | `CON-002`, `TAT-001`, `TSA-001` | Alta | El esquema exige `resolution_type: 'attack' | 'save' | 'auto'` explícito antes de despachar la resolución. | — |

---

### Módulo 23 — Tiradas de Salvación (`TSA`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| TSA-001 | Salvación contra CD por objetivo | Calcular CD (8 + competencia + mod lanzador o CD explícita) y lanzar salvación de cada objetivo alcanzado aplicando `save_proficiencies` y ventaja/desventaja. | Nivel20 / Propuesta propia | Ver Parte 3A; hoy no existe resolución contra CD | propuesta propia | pendiente | `server/src/ws.rs`, `server/src/dice.rs`, `client/src/lib/dnd5e.ts` | `CON-002`, `COM-002` | Alta | Cada objetivo obtiene éxito o fallo individual en servidor y aplica daño completo, mitad (`half_on_save`) o nulo según la regla del efecto. | — |

---

### Módulo 24 — Resolución Automática de Combate (`COM`)

> Ver especificación completa de los 18 requisitos en el **Anexo A**.

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| COM-001 | Selector de objetivos individuales sobre el tablero | Al elegir un ataque/conjuro dirigido, seleccionar 1 o varios tokens objetivo en 2D/3D (con multiobjetivo o repeticiones). | Propuesta propia / QuarkMat | Ver Parte 3A | propuesta propia | pendiente | `client/src/board/VttBoard.svelte`, `VttBoard3D.svelte`, `App.svelte` | `ATA-001`, `CON-002` | Alta | El usuario ve objetivos marcados con indicador visual y conteo antes de confirmar la ejecución. | — |
| COM-002 | Selección de área AoE y captura de objetivos | Colocar plantilla círculo, cono, cubo o línea, resaltar tokens dentro del área y enviar la intención al servidor. | QuarkMat / Propuesta propia | Confirmado AoE visual en QuarkMat; resolución automática propuesta propia | propuesta propia | pendiente | `client/src/board/VttBoard.svelte`, `MED-004`, `server/src/ws.rs` | `MED-003`, `MED-004` | Alta | Solo los tokens alcanzados entran en la resolución; permite incluir/excluir casos límite manualmente. | — |
| COM-003 | Pipeline servidor de resolución, resumen y reversión | Orquestación autoritativa en servidor: tiradas, comparación CA/CD, daño con resistencias/inmunidades, estados, tarjeta resumen en chat, confirmación DM en casos ambiguos y reversión/corrección. | Requisito explícito del usuario | Ver Parte 3A | propuesta propia | pendiente | `server/src/ws.rs`, `server/src/protocol.rs`, `client/src/App.svelte` | `TAT-001`, `TSA-001`, `EFE-002`, `SEG-002` | Alta | La tarjeta resumen muestra detalle por objetivo; el DM puede confirmar casos ambiguos o revertir un lote restaurando PV/estados previos. | — |

---

### Módulo 25 — Efectos, Condiciones y Daño (`EFE`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| EFE-001 | Condiciones y efectos temporales por rondas | 6 condiciones rápidas en barra + `TimedEffect` con descuento automático de rondas al avanzar turno en servidor. | Nivel20 / Roll20 | Confirmado; código verificado | confirmado | implementado | `client/src/components/TokenActionBar.svelte`, `server/src/ws.rs` | `INI-001`, `TOK-001` | Alta | Los efectos expirados se eliminan al avanzar rondas y se muestran en token y tracker. | — |
| EFE-002 | Resistencias, vulnerabilidades e inmunidades al daño/estado | Modelado estructurado de inmunidades, resistencias y vulnerabilidades por tipo de daño y condición en PJs y monstruos. | Nivel20 / D&D 5e | Confirmado en fichas/bestiarios 5e; ausente en `protocol.ts` | confirmado | pendiente | `client/src/lib/protocol.ts`, `server/src/protocol.rs`, `bestiary.rs`, `ws.rs` | `PER-001`, `BES-001` | Alta | El cálculo de daño reduce a la mitad por resistencia, duplica por vulnerabilidad y anula por inmunidad de forma automática y auditable. | — |
| EFE-003 | Aplicación y absorción de daño / curación / PG temporales | Ajuste de PV con absorción previa por `temp_hp`, botones manuales en tarjeta de dado y aplicación grupal. | Roll20 / Propuesta propia | Código verificado (`adjustTokenHp`, `handleGroupHpAdjust`) | propuesta propia | parcial | `client/src/App.svelte`, `server/src/ws.rs` | `TOK-001`, `EFE-002` | Alta | Mover el cálculo autoritativo de daño/absorción al servidor y evitar condiciones de carrera entre múltiples clientes. | — |

---

### Módulo 26 — Iniciativa y Encuentros (`INI`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| INI-001 | Tracker de iniciativa, turnos y rondas | Lista ordenada por iniciativa, turno activo resaltado en 2D/3D, `next_turn` y `reset_combat` persistidos en `rooms`. | Nivel20 / Roll20 / QuarkMat | Confirmado; código verificado | confirmado | parcial | `client/src/App.svelte`, `server/src/ws.rs`, `server/src/db.rs` | `TOK-001`, `EFE-001` | Alta | Tirar iniciativa desde servidor (no `Math.random()` en cliente), ocultar rivales en capa `gm` o `hide_name` del tracker de jugadores y sincronizar temporizador de turno si se activa. | — |
| INI-002 | Solicitud de iniciativa grupal y descansos | Llamar a iniciativa a jugadores (ventana emergente) y aplicar descansos cortos/largos en combate. | QuarkMat / Nivel20 | Confirmado ("Call for initiative" en QuarkMat; descansos en Nivel20) | confirmado | parcial (`apply_rest` existe; falta prompt de iniciativa grupal) | `client/src/App.svelte`, `server/src/ws.rs` | `INI-001`, `PER-001` | Media | El DM puede solicitar iniciativa abierta con un clic y los jugadores responden directamente en el aviso. | — |

---

### Módulo 27 — Dados y Macros (`DAD`)

> Ver especificación completa de presentación configurable en el **Anexo B**.

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| DAD-001 | Motor de dados en servidor (`dice.rs`) | Expresiones `NdS`, `+`/`-`, `kh`/`kl` (ventaja/desventaja) y `NdF` (Fate) con detalle por dado; iniciativa y recargas aún usan `Math.random()` en cliente y falta identidad verificada en servidor. | Roll20 / QuarkMat | Confirmado; código y test `cargo test` verificados | confirmado | parcial | `server/src/dice.rs`, `server/src/ws.rs`, `client/src/App.svelte` | `SEG-003` | Alta | Todas las tiradas de juego (incluidas iniciativa y recargas) pasan por `dice.rs` con remitente derivado en servidor tras Hito S1. | — |
| DAD-002 | Macros rápidas y comandos de chat | Creación/borrado de macros (`/r`, fórmulas o texto) y comandos `/roll`, `/r`, `/gmroll`, `/gr`. | Roll20 / Nivel20 | Confirmado; código verificado | confirmado | parcial | `client/src/App.svelte`, `server/src/ws.rs` | `DAD-001`, `CHT-001` | Media | Hoy las macros solo viven en `localStorage` sin validación ni sincronización; deben validarse y opcionalmente sincronizarse por usuario/campaña. | — |
| DAD-003 | Presentación configurable (chat vs ventana flotante) | Elegir entre ver tiradas en el chat o en una ventana flotante superior derecha (compacta/ampliada, minimizar, historial, sin forzar cambio de pestaña). | Requisito explícito del usuario | Ver Parte 3B y diagnóstico de `handleQuickRoll()` (`App.svelte:906-916`) | propuesta propia | pendiente | `client/src/App.svelte`, nuevo componente `DiceTrayModal.svelte` / `FloatingDicePanel.svelte` | `DAD-001`, `UX-001` | Alta | En modo flotante las tiradas (`handleQuickRoll` y `handleRollFormula`) nunca fuerzan `sidebarTab = 'chat'`; preferencias individuales persisten por usuario. | — |
| DAD-004 | Animaciones y sonidos configurables de tiradas | Activar/desactivar animaciones de resultado y SFX de dados/críticos por usuario, respetando tiradas secretas. | Roll20 / Propuesta propia | Confirmado ("3D dice"/efectos opcionales en Roll20) | confirmado | parcial (`audioEngine.playSfx('dice')` existe sin toggle individual ni animación dedicada) | `client/src/lib/audio.ts`, `client/src/App.svelte` | `DAD-003` | Media | Jugador y DM configuran animación y sonido de dados independientemente, y las tiradas secretas no reproducen pistas públicas a otros clientes. | — |

---

### Módulo 28 — Chat y Comunicación (`CHT`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| CHT-001 | Chat de sala en tiempo real | Mensajes de texto públicos en sala (`chat`) y tarjetas enriquecidas para tiradas y eventos. | Nivel20 / Roll20 | Confirmado; código verificado | confirmado | parcial | `client/src/App.svelte`, `server/src/ws.rs` | `SYN-001`, `SEG-003` | Alta | El servidor debe derivar `sender` de la sesión conectada (no confiar en el cliente) y opcionalmente persistir historial reciente de chat. | — |
| CHT-002 | Susurros y tiradas secretas DM ↔ jugador | Mensajes privados (`/w usuario`) y entrega de tiradas secretas del jugador al DM además de sí mismo. | Roll20 / Nivel20 | Confirmado (susurros `/w` y `/gmroll` visible para DM) | confirmado | parcial (sin `/w`; `/gmroll` no llega al DM) | `server/src/ws.rs`, `server/src/protocol.rs`, `client/src/App.svelte` | `CHT-001`, `SEG-004` | Alta | Un `/gmroll` de jugador llega al propio jugador y a los DMs autenticados de la sala; ningún otro jugador lo recibe. | — |
| CHT-003 | Compartir tarjetas de conjuro, objeto o monstruo en chat | Enviar tarjetas estructuradas al chat desde compendio o ficha con alcance, daño y descripción. | Nivel20 | Confirmado ("compartir tarjetas interactivas" en Nivel20) | confirmado | parcial (envía texto plano desde compendio) | `client/src/components/CompendiumModal.svelte`, `App.svelte` | `CHT-001`, `CMP-001` | Media | Las tarjetas compartidas muestran formato legible con botón de tirada directa cuando aplica. | — |
| CHT-004 | Diario, handouts y notas privadas | Documentos compartibles por carpetas con imagen, visibilidad y presentación forzada (`show_handout_to_players`). | Roll20 / Nivel20 | Confirmado; código verificado | confirmado | parcial | `client/src/components/JournalModal.svelte`, `server/src/ws.rs`, `server/src/db.rs` | `SYN-001`, `SEG-004` | Alta | Corregir el broadcast de `UpsertHandout`/`DeleteHandout`/`ShowHandoutToPlayers` para no filtrar handouts ocultos a jugadores. | — |

---

### Módulo 29 — Campañas y Salas (`CAM`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| CAM-001 | Hub y CRUD de campañas | Crear, listar, abrir y borrar campañas (`CampaignHub`, `CampaignsModal`, `/api/campaigns`), enlaces `?room=` y acceso invitado. | Nivel20 / Roll20 | Confirmado; código verificado | confirmado | parcial | `client/src/components/CampaignHub.svelte`, `CampaignsModal.svelte`, `server/src/ws.rs`, `server/src/db.rs` | `ADM-001`, `SEG-001` | Alta | Impedir que `POST /api/campaigns` sobrescriba campañas existentes (`INSERT OR REPLACE`), proteger `DELETE` y no exponer `private_notes` en listados públicos. | `PR #7` |
| CAM-002 | Aislamiento de sesión cliente al cambiar de campaña | Limpieza integral de tokens, escenas, credenciales DM y mensajes tardíos (`connectionSeq`) al cambiar de sala o desconectar. | Propuesta propia | Código y pruebas unitarias verificadas (`security.test.ts`) | propuesta propia | implementado | `client/src/lib/campaignSession.ts`, `client/src/lib/ws.ts`, `client/src/App.svelte`, `client/tests/security.test.ts` | `CAM-001` | Alta | Al cambiar de campaña o desconectar, ningún dato ni credencial previa persiste en memoria ni UI. | `PR #7` |

---

### Módulo 30 — Inventario y Objetos (`INV`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| INV-001 | Inventario, peso, sintonización y monedas en ficha | Gestión de `InventoryItem` (`quantity`, `weight`, `equipped`, `attuned`) y `Currency` (`cp..pp`). | Nivel20 / D&D 5e | Confirmado; código verificado | confirmado | implementado | `client/src/components/CharacterSheetModal.svelte`, `protocol.ts` | `PER-001` | Media | Cambios en equipo/monedas actualizan carga y persisten en ficha del token. | — |
| INV-002 | Reparto de botín y tienda de campaña | Entrega de monedas e ítems (`grant_loot`) y compra (`buy_shop_item`) con diálogo `LootModal.svelte`. | Propuesta propia | Código verificado (`ws.rs:2064-2197`) | propuesta propia | parcial | `client/src/components/LootModal.svelte`, `server/src/ws.rs` | `INV-001`, `ADM-002` | Media | Corregir `price_gp < 0`, monedas negativas en `GrantLoot`, permitir repartir ítems a más de un token (`idx == 0`) y exigir rol DM en `grant_loot`. | — |

---

### Módulo 31 — Compendios y Reglas (`CMP`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| CMP-001 | Manual SRD 5.1 (ES) y compendio extensible | 126 entradas integradas (52 conjuros, 18 ítems, 15 condiciones, 14 reglas, 13 subclases, 8 dotes, 6 trasfondos) + CRUD y activación por campaña. | Nivel20 / Roll20 | Confirmado; código verificado | confirmado | parcial | `server/src/compendium.rs`, `client/src/components/CompendiumModal.svelte`, `server/src/ws.rs` | `SYN-001`, `ADM-002` | Media | Completar categorías `class` y `race` en `compendium.rs`, implementar búsqueda/filtrado en servidor y proteger mutaciones REST. | — |
| CMP-002 | Importador 5e.tools JSON | Conversor cliente de JSON estilo 5e.tools a manuales/monstruos limpiando etiquetas `{@...}`. | Propuesta propia | Código verificado (`fiveEToolsImport.ts`) | propuesta propia | parcial | `client/src/lib/fiveEToolsImport.ts`, `CompendiumModal.svelte`, `server/src/ws.rs` | `CMP-001`, `CON-002` | Media | Preservar metadatos estructurados de combate (daño, tipo, área, salvación) al importar conjuros/monstruos y proteger `/api/manuals/import` para no sobrescribir `srd-5e-es`. | — |

---

### Módulo 32 — Administración y Permisos (`ADM`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ADM-001 | Autenticación DM y gestión de salas | Verificación de `gm_secret` en `Join` (`db.verify_gm_secret`) y vista previa "Ver como jugador". | Roll20 | Confirmado; código verificado | confirmado | parcial | `server/src/ws.rs`, `server/src/db.rs`, `client/src/App.svelte` | `SEG-001`, `SEG-002` | Alta | Si `gm_secret` está vacío o no configurado, exigir token/PIN de creador o política segura; usar comparación segura/hash y tokens de sesión para REST. | `PR #7` |
| ADM-002 | Autorización de acciones DM vs jugador | Restringir mensajes administrativos (mapa, niebla, escenas, paredes, bestiario, campaña, edición de tokens ajenos) al DM autenticado. | Roll20 / Nivel20 | Confirmado; **ausente en servidor** | confirmado | pendiente (solo existe UI gating en cliente) | `server/src/ws.rs`, `server/src/state.rs` | `ADM-001`, `SEG-002` | Crítica | Cada handler WS/REST verifica `session.is_gm` o propiedad explícita del token antes de mutar estado o persistir. | — |

---

### Módulo 33 — Seguridad del Cliente y Servidor (`SEG`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| SEG-001 | Autenticación y autorización REST (`/api/*`) | Proteger endpoints de campañas, manuales, compendio y assets con credenciales/sesión verificada y límites CORS/cuerpo. | Estándar de seguridad web | Auditoría `main.rs`/`ws.rs` | confirmado | pendiente | `server/src/main.rs`, `server/src/ws.rs` | `ADM-001` | Crítica | Ningún endpoint destructivo ni privado responde `200` a peticiones anónimas sin autorización válida. | — |
| SEG-002 | Autorización por mensaje WebSocket y validación de entrada | Verificar rol en cada `ClientMessage`, validar números (`NaN`/`Infinity`), rangos positivos y enums en servidor. | Estándar de seguridad web | Auditoría `server/src/ws.rs` | confirmado | pendiente | `server/src/ws.rs`, `server/src/protocol.rs` | `ADM-002` | Crítica | Mensajes no autorizados o con payload inválido devuelven error controlado sin alterar `Room` ni `Db`. | — |
| SEG-003 | Aislamiento de salas y anti-suplantación | Verificar pertenencia de `scene_id` a `room_id` y derivar identidad `sender` desde la conexión autenticada en servidor. | Estándar de seguridad web | Auditoría `ws.rs:484,495,1645,1888` | confirmado | pendiente | `server/src/ws.rs`, `server/src/db.rs` | `SEG-002`, `CAM-001` | Crítica | Imposible cargar escenas de otra sala o enviar chat/dados/pings falsificando el nombre de otro jugador o del sistema. | — |
| SEG-004 | Filtrado de secretos del DM en servidor | Dividido en dos alcances complementarios:<br>• **Alcance S1 (privacidad de sesión, campañas y tiradas):** omitir `private_notes` en `GET /api/campaigns`, `Welcome` y `CampaignUpdated`, y enrutar tiradas secretas (`/gmroll`/`secret: true`) solo al emisor y DM autenticado.<br>• **Alcance S2 (visibilidad autoritativa de escena):** omitir en payloads a jugadores tokens en capa `gm`, nombre/ficha real de `hide_name`, pines ocultos, broadcasts privados de handouts y tokens tras muros/niebla (`FOG-002`). | Roll20 / Nivel20 | [Roll20](https://roll20.net/) / [Nivel20](https://nivel20.com/) (capas GM y tiradas secretas; verif. 2026-12-10) + auditoría `ws.rs`, `db.rs` | confirmado | pendiente | `server/src/ws.rs`, `server/src/db.rs` | `SEG-002`, `CAP-001`, `CHT-004` | Crítica | **S1:** ningún jugador recibe `private_notes` ni tiradas secretas ajenas; **S2:** ningún jugador inspeccionando REST/WS recibe elementos en capa `gm`, `hide_name` reales, pines/handouts ocultos ni enemigos tras muros/niebla. | — |
| SEG-005 | Higiene XSS y sanitización de medios en cliente | `escapeHtml`, `sanitizeMediaUrl`, `sanitizeAudioUrl`, bloqueo de `@html`/`innerHTML` y `referrerpolicy="no-referrer"`; faltan validación espejo en servidor y saneamiento puntual en `AssetsPropsModal`. | Estándar OWASP | Código y 9 pruebas unitarias verificadas (`security.test.ts`) | confirmado | parcial | `client/src/lib/security.ts`, `client/tests/security.test.ts`, `App.svelte`, `CharacterSheetModal.svelte`, `AssetsPropsModal.svelte` | — | Alta | Replicar validación de URLs en servidor (`POST /api/assets`, `SetMap`, `UpdateToken`) y sanitizar cualquier entrada antes de usarla desde `AssetsPropsModal`. | `PR #7` |

---

### Módulo 34 — Sincronización y Persistencia (`SYN`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| SYN-001 | Persistencia SQLite write-through e integridad | Esquema de 10 tablas en modo WAL (`db.rs`) con migraciones idempotentes. | Propuesta propia | Código verificado (`server/src/db.rs`) | propuesta propia | parcial | `server/src/db.rs` | — | Alta | Añadir tabla de versión de esquema, transacciones explícitas en operaciones multi-tabla, índices en FK y manejo/propagación de errores en vez de `let _ = ...`. | — |
| SYN-002 | Reconexión WebSocket, re-sync y desalojo de salas | Reestablecer conexión WS sin pérdida silenciosa por `RecvError::Lagged` y liberar memoria de salas inactivas en `AppState`. | Propuesta propia | Auditoría `ws.rs`, `state.rs`, `client/src/lib/ws.ts` | propuesta propia | parcial | `client/src/lib/ws.ts`, `server/src/ws.rs`, `server/src/state.rs` | `SYN-001`, `CAM-002` | Alta | Si un cliente se rezaga o reconecta, solicita resincronización limpia (`Welcome`); las salas vacías se descargan tras periodo de inactividad. | — |
| SYN-003 | Audio Jukebox y SFX sincronizados | Reproducción ambiental procedural (5 pistas), URL custom y 7 SFX sincronizados vía `set_audio`/`play_sfx`. | Roll20 ("Jukebox") | Confirmado; código verificado (`audio.ts`, `JukeboxModal.svelte`) | confirmado | parcial | `client/src/lib/audio.ts`, `JukeboxModal.svelte`, `App.svelte`, `server/src/ws.rs` | `SYN-002`, `SEG-005` | Baja | Corregir evento `'spell'` en `lightning_triggered` y opcionalmente persistir pista activa por escena. | — |

---

### Módulo 35 — Interfaz, Accesibilidad y Rendimiento (`UX`)

| ID | Nombre | Descripción funcional | Plataforma de referencia | Evidencia / Fuente | Estado en referencia | Estado en Tablero D&D | Archivos / Componentes | Dependencias | Prioridad | Criterios de aceptación | Rama / PR |
|---|---|---|---|---|---|---|---|---|---|---|---|
| UX-001 | Barra superior compacta, sidebar y diseño responsive | Navegación adaptable en resoluciones de escritorio y portátiles (`1728×864`, `1280×800`, `1024×768`, `850×700`) y temas claro/oscuro. | Propuesta propia | Código verificado (`App.svelte`, `app.css`) | propuesta propia | implementado | `client/src/App.svelte`, `client/src/app.css` | — | Alta | Sin solapamientos ni controles recortados en ninguna de las 4 resoluciones ni en tema claro/oscuro. | `PR #5`..`PR #8` |
| UX-002 | Modularización de `App.svelte` y `server/src/ws.rs` | Extraer subcomponentes/controladores de los archivos monolíticos (`App.svelte` y `ws.rs` de 2.451 líneas). | Propuesta propia | Auditoría de tamaño y responsabilidades | propuesta propia | pendiente | `client/src/App.svelte`, `server/src/ws.rs` | — | Media | Separar chat, combate, barra lateral y handlers WS/REST por dominio manteniendo cero regresiones. | — |
| UX-003 | Accesibilidad (teclado, ARIA, contraste) y rendimiento WebGL/SQLite | Navegación completa por teclado, foco visible en modales, bloqueo de worker SQLite fuera del runtime Tokio y caché de texturas. | Estándar WCAG / web | Auditoría `db.rs` (síncrono en async) y modales | confirmado | parcial | `client/src/components/*`, `server/src/db.rs`, `VttBoard.svelte` | `UX-001`, `SYN-001` | Media | SQLite opera vía `spawn_blocking` o canal dedicado; modales tienen `aria-label`, trap de foco y contraste legible en ambos temas. | — |

---

## 4. Anexo A — Especificación Detallada: Resolución Automática de Ataques y Conjuros

*(Requisito obligatorio de la Parte 3A — diseño documentado, sin implementar en esta rama.)*

### 4.1 Flujo y requisitos funcionales obligatorios

1. **Selección de acción desde ficha o barra de acciones:** El jugador o DM selecciona un ataque (`SheetAction`), habilidad o conjuro (`SpellEntry`) desde `TokenActionBar.svelte` o `CharacterSheetModal.svelte`.
2. **Detección estricta del tipo de resolución:**
   - Todo ataque/conjuro debe declarar explícitamente `resolution_type`: `'attack'` (tirada de ataque contra CA), `'save'` (tirada de salvación contra CD) o `'auto'` (efecto automático, ej. *Proyectil Mágico*, curación o bufo).
   - **Regla inviolable:** El sistema debe impedir resolver como salvación una acción marcada como ataque, y jamás resolver como ataque contra CA un conjuro de salvación. Si falta metadato en datos importados antiguos, debe exigir confirmación/clasificación explícita antes de automatizar.
3. **Selección de objetivos individuales sobre el tablero:** Modo de puntería en 2D y 3D para marcar uno o varios tokens objetivo (permitiendo incluso seleccionar el mismo objetivo varias veces en multiataque o rayos múltiples como *Rayo Abrasador*).
4. **Selección de áreas de efecto (AoE):** Soporte interactivo para **círculo (esfera/cilindro)**, **cono**, **cubo** y **línea**, reutilizando/ampliando las plantillas de `VttBoard.svelte` y `protocol.ts` (`TemplateKind`).
5. **Identificación de tokens alcanzados por el área:** Detección geométrica exacta de los tokens cuya caja/huella (`size` × `grid.size`) intersecta el área en la escena activa, permitiendo al DM o lanzador ajustar casos límite antes de ejecutar.
6. **Tiradas de ataque contra Clase de Armadura (CA):** Tirada en servidor (`1d20 + attack_bonus`, o `2d20kh1`/`2d20kl1` según ventaja/desventaja) comparada contra `target.ac` autoritativa.
7. **Tiradas de salvación contra CD:** Cálculo de CD (8 + `sheet.proficiency` + modificador de `sheet.spellcasting_ability`, o CD fija en monstruos/ítems) y tirada en servidor de `1d20` (o ventaja/desventaja) + modificador de característica + competencia si está en `target.sheet.save_proficiencies`.
8. **Bonificadores, ventaja y desventaja:** Soporte por ataque/salvación para bonificadores situacionales (ej. `+1d4` por *Bendición*, cobertura `+2`/`+5`), ventaja o desventaja global o por objetivo.
9. **Tiradas de daño y críticos:** Evaluación en `server/src/dice.rs` (`damage_formula`); en impacto crítico (`nat 20` o `crit_range` ampliado) se duplican los dados de daño manteniendo el modificador fijo una sola vez.
10. **Éxito o fallo individual por objetivo:** Cada objetivo obtiene su propio resultado (impacto/fallo/crítico o salvación superada/fallida) registrado de forma independiente.
11. **Daño completo, reducido, nulo o efectos especiales:** Regla configurable por acción (`half_on_save: true/false`, curación, efecto especial sin daño o daño reducido).
12. **Resistencias, vulnerabilidades e inmunidades:** Evaluación automática en servidor según `damage_type` del ataque/conjuro frente a las defensas del token objetivo (inmunidad ×0, resistencia ÷2 redondeado abajo, vulnerabilidad ×2, más inmunidad a condiciones).
13. **Efectos de estado y duración:** Aplicación opcional automática (si falla salvación o impacta) de condiciones o `TimedEffect` con `rounds_left` y etiqueta de concentración.
14. **Conjuros con múltiples objetivos:** Soporte para un único lanzamiento que consume 1 espacio/punto de hechizo, aplica el mismo cálculo de daño o tiradas individuales por rayo/objetivo y agrupa todo en una sola operación.
15. **Resumen de resultados en el chat:** Tarjeta estructurada en el chat mostrando lanzador, acción/conjuro, nivel lanzado, desglose de tiradas, éxito/fallo por objetivo, daño neto aplicado tras resistencias y estados añadidos.
16. **Confirmación manual del DM en situaciones ambiguas:** Flujo de confirmación previa para el DM cuando haya cobertura dudosa, tokens en borde de AoE, objetivos ocultos o daño masivo/muerte.
17. **Corrección o reversión de resultados:** Capacidad del DM (y del historial reciente) para revertir una resolución automática (restaurando PV, PG temporales y condiciones previas registradas en un snapshot de la acción) o editar el daño aplicado a un objetivo concreto.
18. **Validación de permisos y autoridad del servidor:** El servidor valida que el remitente autenticado controla el token lanzador (o es DM), posee los recursos/espacios de conjuro si aplica, calcula las tiradas en `dice.rs` (sin RNG en cliente) y oculta datos de enemigos ocultos si corresponde.

### 4.2 Análisis de reutilización del código existente (`dnd5e.ts`, `protocol.ts`, `dice.rs`)

- **`CharacterSheet` (`client/src/lib/protocol.ts:314-353`) y `Token` (`375-407`):** Ya proveen `str..cha`, `proficiency`, `save_proficiencies`, `spellcasting_ability`, `spell_slots`, `use_spell_points`, `spell_points_current`, `ac`, `hp`, `max_hp`, `temp_hp`, `conditions` y `timed_effects`.
- **`dnd5e.ts`:** Reutilizable directamente para `abilityMod()`, `proficiencyForLevel()`, `computeArmorClass()` y consumo de espacios/puntos.
- **`server/src/dice.rs`:** `roll_expression()` soporta `NdS`, modificadores y `2d20kh1` / `2d20kl1`. Inspeccionando `DiceRollResult.groups[0].rolls` (filtrando `d.kept && d.sides == 20`) se detectan críticos (`20`) y pifias (`1`) sin reescribir el parser.
- **Brechas concretas detectadas en la auditoría que deben resolverse al implementar:**
  1. `STARTER_SPELLS_5E` en `dnd5e.ts` usa claves en español (`'DES'`, `'SAB'`, `'ATAQUE'`) en `save_ability`, mientras `CharacterSheet.save_proficiencies` y `fiveEToolsImport.ts` usan claves en inglés (`'STR'`, `'DEX'`, `'CON'`, `'INT'`, `'WIS'`, `'CHA'`). Debe normalizarse a un enum unificado.
  2. `SpellEntry` (`protocol.ts:286-295`) y `SheetAction` (`protocol.ts:218-227`) carecen de `resolution_type`, `damage_type`, `half_on_save`, `is_healing`, `range_ft`, `aoe_shape`, `aoe_size_ft`, `upcast_formula` y `applied_condition`.
  3. `Token`, `CharacterSheet` y `MonsterTemplate` carecen de `damage_resistances`, `damage_vulnerabilities`, `damage_immunities` y `condition_immunities`.

---

## 5. Anexo B — Especificación Detallada: Presentación Configurable de Tiradas de Dados

*(Requisito obligatorio de la Parte 3B — diseño documentado, sin implementar en esta rama.)*

### 5.1 Diagnóstico del comportamiento actual
- En `client/src/App.svelte:906-916`, `handleQuickRoll(formula)` ejecuta incondicionalmente:
  ```ts
  sidebarTab = 'chat';
  sidebarCollapsed = false;
  ```
  Esto **fuerza** el cambio de pestaña al chat y expande el panel lateral aunque el jugador esté consultando el tracker de combate, la lista de personajes o usando pantalla reducida.
- En contraste, `handleRollFormula()` (`App.svelte:1534-1542`, usada por `TokenActionBar` y `CharacterSheetModal`) envía `roll_dice` sin cambiar de pestaña, dejando al usuario sin feedback visual si la barra lateral está colapsada o en otra pestaña.

### 5.2 Requisitos del nuevo sistema de presentación
1. **Modo dentro del chat:** Conserva el comportamiento tradicional de registrar y mostrar tarjetas `.dice-card` en el hilo de chat.
2. **Modo ventana flotante en esquina superior derecha:** Overlay no bloqueante sobre el tablero en la esquina superior derecha para ver tiradas inmediatas sin abrir ni cambiar la pestaña del chat.
3. **Preferencia individual por jugador y DM:** Cada usuario elige su modo preferido (`chat`, `floating` o `both`/resumen flotante + registro en chat), persistido en preferencias locales de usuario.
4. **Tamaño compacto y ampliado:** La ventana flotante puede alternar entre vista compacta (última tirada + total) y vista ampliada (desglose de dados, modificador, críticos/pifias y acciones rápidas).
5. **Minimizar y expandir:** Botón de colapsado rápido a píldora discreta en esquina superior derecha que conserva un indicador si llegan nuevas tiradas.
6. **Historial de tiradas:** Lista desplegable/desplazable dentro del modo ampliado con las últimas N tiradas recibidas en la sesión actual.
7. **Animaciones configurables:** Preferencia individual para activar/desactivar animación de entrada o giro de dados en la tarjeta flotante/chat.
8. **Sonidos configurables:** Preferencia individual independiente del volumen maestro para reproducir o silenciar SFX de tiradas (`dice`), aciertos críticos o pifias.
9. **Resultados en tiempo real:** Toda tirada recibida por WebSocket (`dice_rolled`) actualiza la ventana flotante al instante aunque el usuario esté en otra pestaña lateral.
10. **Tiradas secretas respetando permisos:** Las tiradas `secret: true` (`/gmroll`) muestran insignia clara de "Secreta" y, tras corregir la entrega en servidor (`CHT-002`), solo aparecen en el visor del emisor y del DM autenticado.
11. **Diseño responsive:** Adaptación limpia en `1728×864`, `1280×800`, `1024×768` y `850×700`, sin tapar controles críticos de la barra superior o el zoom HUD, tanto en tema claro como oscuro.
12. **No forzar cambio de pestaña en modo flotante:** Cuando el usuario tiene activo el modo flotante, `handleQuickRoll()`, macros y tiradas desde ficha/barra **nunca** alteran `sidebarTab` ni `sidebarCollapsed`.

---

## 6. Anexo C — Especificación: Editor de Mapas Inspirado en Crosshead (Módulo Central)

*(Requisito obligatorio de la Parte 4 — diseño documentado, sin implementar en esta rama.)*

El editor de mapas se diseñará como un **módulo separado del tablero de juego**, orientado a la autoría de escenarios 2D (y exportables a 3D), tomando como referencia funcional las herramientas de [Dungeondraft](https://dungeondraft.net/), los recursos y conceptos modulares de [Crosshead Studios](https://crossheadstudios.com/) (packs compatibles en [crossheadstudios.com/dungeondraft](https://crossheadstudios.com/dungeondraft/)) y el editor [Nimblehold](https://crossheadstudios.com/nimblehold/) (verificación: 2026-12-10), evitando copiar código ni recursos artísticos propietarios.

### 6.1 Matriz de capacidades y atribución de referencia

| Capacidad del editor | Descripción en Tablero D&D | Referencia | Fuente / Evidencia (verif. 2026-12-10) | Estado en referencia | Estado en Tablero D&D |
|---|---|---|---|---|---|
| Pintura y modificación de terrenos | Pinceles de biomas, mezcla de texturas, suavizado y borrado de capas de suelo | Dungeondraft / Crosshead (recursos) | [Dungeondraft](https://dungeondraft.net/) (herramienta) · [Crosshead packs](https://crossheadstudios.com/dungeondraft/) (texturas) | confirmado | pendiente |
| Montañas, laderas y elevaciones | Trazado de acantilados, pendientes y mapa de alturas con sombreado 2D y relieve 3D | Crosshead Nimblehold | [Nimblehold](https://crossheadstudios.com/nimblehold/) | beta | pendiente |
| Ríos, lagos, cascadas y costas | Trazado de cauces de agua, bordes de costa, puentes y cascadas en desniveles | Crosshead Nimblehold | [Nimblehold](https://crossheadstudios.com/nimblehold/) | beta | pendiente |
| Caminos y senderos | Caminos por nodos/curvas que se integran visualmente con el terreno | Crosshead Nimblehold | [Nimblehold](https://crossheadstudios.com/nimblehold/) | beta | pendiente |
| Habitaciones | Herramienta de área poligonal/rectangular que genera suelo y perímetro de muros | Dungeondraft / Crosshead Nimblehold | [Dungeondraft](https://dungeondraft.net/) (Building tool confirmado) · [Nimblehold](https://crossheadstudios.com/nimblehold/) (beta) | beta | pendiente |
| Edificios | Estructuras compuestas con interiores, fachadas y replicación de formas | Crosshead Nimblehold | [Nimblehold](https://crossheadstudios.com/nimblehold/) | beta | pendiente |
| Paredes y alturas | Muros con estilo visual, pilares, grosor y altura que además generan `Wall` lógicos | Dungeondraft / Crosshead Nimblehold | [Dungeondraft](https://dungeondraft.net/) (paredes) · [Nimblehold](https://crossheadstudios.com/nimblehold/) (alturas y doble cara en beta) | beta | pendiente |
| Puertas y ventanas | Portales encajados automáticamente en muros (con estado abierto/cerrado/bloqueado) | Dungeondraft / Crosshead Nimblehold / Roll20 | [Roll20](https://roll20.net/) / [Dungeondraft](https://dungeondraft.net/) (confirmado) · [Nimblehold](https://crossheadstudios.com/nimblehold/) (beta) | confirmado | parcial (lógicos en tablero; falta colocación en editor) |
| Escaleras | Elementos arquitectónicos que conectan plantas o pisos | Crosshead / Propuesta propia | [Crosshead](https://crossheadstudios.com/) (assets arquitectónicos) | confirmado (asset) / propuesta propia (vínculo multinivel) | pendiente |
| Techos y estructuras de varios niveles | Pisos apilados y techos removibles/transparentables al entrar tokens | Crosshead / Dungeondraft | [Crosshead](https://crossheadstudios.com/) (assets modulares) · [Dungeondraft](https://dungeondraft.net/) (capas/niveles) | confirmado | parcial (solo capa `roofs` plana) |
| Suelos y texturas | Patrones interiores (madera, losas, adoquín, alfombra) con recorte por habitación | Dungeondraft / Crosshead (recursos) | [Dungeondraft](https://dungeondraft.net/) (herramienta) · [Crosshead packs](https://crossheadstudios.com/dungeondraft/) (texturas) | confirmado | pendiente |
| Muebles y decoración | Colocación de mobiliario y props con rotación, escala y orden Z | Dungeondraft / Crosshead (recursos) | [Dungeondraft](https://dungeondraft.net/) (herramienta) · [Crosshead packs](https://crossheadstudios.com/dungeondraft/) (objetos) | confirmado | parcial (`MapProp` en tablero) |
| Objetos agrupados y prefabs | Agrupar elementos en bloques reutilizables o escenas parciales | Crosshead / Dungeondraft | [Crosshead](https://crossheadstudios.com/) (Prefab packs) · [Dungeondraft](https://dungeondraft.net/) (prefabs) | confirmado | pendiente |
| Copiar, pegar, duplicar y rotar | Portapapeles, duplicación rápida y rotación libre/por ángulos | Dungeondraft / Crosshead Nimblehold | [Dungeondraft](https://dungeondraft.net/) (confirmado) · [Nimblehold](https://crossheadstudios.com/nimblehold/) (copy-paste edificios en beta) | beta | pendiente |
| Recolorear y variantes | Tintado por partes/material y cambio de variantes estacionales | Crosshead Nimblehold / Crosshead | [Nimblehold](https://crossheadstudios.com/nimblehold/) (recolor modular en beta) / [Crosshead](https://crossheadstudios.com/) (variantes estacionales) | beta (recolor) / confirmado (variantes) | pendiente |
| Bibliotecas de recursos | Catálogo propio buscable por categoría, etiqueta y estilo (original o importado por el usuario) | Crosshead / Dungeondraft | [Crosshead](https://crossheadstudios.com/) (catálogo temático) · [Dungeondraft](https://dungeondraft.net/) (gestor de asset packs) | confirmado | parcial (`/api/assets` + `sceneryCatalog`) |
| Capas | Capas de construcción y juego con visibilidad, opacidad y bloqueo | Dungeondraft / Nivel20 | [Nivel20](https://nivel20.com/) / [Dungeondraft](https://dungeondraft.net/) | confirmado | parcial (7 capas en tablero) |
| Deshacer y rehacer | Pila de comandos reversible en todas las herramientas del editor | Dungeondraft / Crosshead Nimblehold | [Dungeondraft](https://dungeondraft.net/) / [Nimblehold](https://crossheadstudios.com/nimblehold/) | confirmado | pendiente |
| Guardado automático | Autoguardado incremental de borradores de mapa | Propuesta propia | Diseño propio | propuesta propia | pendiente |
| Plantillas | Mapas base y prefabs de estancias para arrancar rápido | Crosshead / Propuesta propia | [Crosshead](https://crossheadstudios.com/) (prefabs) | confirmado (prefabs) | pendiente |
| Exportación e importación | Exportar PNG (con/sin rejilla), proyecto JSON nativo y `.dd2vtt` (importación `.dd2vtt` ya implementada) | Dungeondraft / Crosshead Nimblehold | [Dungeondraft](https://dungeondraft.net/) (`.dd2vtt` / PNG confirmado) | confirmado | parcial (importación `.dd2vtt` implementada; falta exportación) |
| Escenas reutilizables | Publicar mapa como escena clonable entre campañas | Propuesta propia / Roll20 | [Roll20](https://roll20.net/) / código `db.rs` | propuesta propia | parcial (`clone_scene` en DB) |
| Mapas animados | Capas o fondos con animación (agua, viento, brasas) exportables y reproducibles | Crosshead Nimblehold | [Nimblehold](https://crossheadstudios.com/nimblehold/) | anunciado | pendiente |
| Integración con tablero 2D y 3D | Consumo directo de la escena editada en `VttBoard.svelte` (2D) y `VttBoard3D.svelte` (3D) | Propuesta propia | Diseño propio | propuesta propia | pendiente |

---

## 7. Prioridades Globales Recomendadas

1. **Prioridad Crítica (Línea paralela — Hitos S1, S2 y S3 pendientes):** Seguridad de servidor y protocolo (`SEG-001` a `SEG-004`, `ADM-001`, `ADM-002`, corrección `Option<Option<T>>`, filtrado de secretos del DM y anti-suplantación). **Hito S1 continúa pendiente** y bloquea toda mutación autoritativa en servidor.
2. **Prioridad Alta — Corto plazo (Etapas 1 a 3, respetando bloqueos de seguridad):**
   - **Etapa 1A (en paralelo, sin bloqueo S1):** Geometría pura, waypoints, coste frente a `speed`, interpolación visual, detección AoE (`MED-004`) y pruebas de cancelación.
   - **Etapa 1B (bloqueada hasta Hito S1):** Movimiento autoritativo, validación de permisos/capas/colisiones en servidor y pruebas de rechazo de movimientos ilegales (`MOV-001`–`MOV-003`, `MOV-006`).
   - **Etapa 2A (independiente, sin bloqueo S1):** Ventana flotante de dados configurables, preferencias, historial, animaciones, sonidos y unificación de `handleQuickRoll` (`DAD-003`, `DAD-004`).
   - **Etapa 2B (bloqueada hasta Hito S1):** Tiradas secretas entregadas al DM autenticado y migración de iniciativa/recargas desde `Math.random()` al motor de servidor (`CHT-002`, `DAD-001`).
   - **Etapa 3 (bloqueada hasta 1B, 2B y Hito S1):** Resolución automática de ataques, salvaciones y conjuros con resistencias/inmunidades y reversión (`CON-002`, `TAT-001`, `TAT-002`, `TSA-001`, `COM-001`–`COM-003`, `EFE-002`).
3. **Prioridad Media — Medio plazo (Etapas 4 y 5):** Editor de mapas 2D separado (`MAP-001`–`MAP-008`, `TER-*`, `EDI-*`, con persistencia/publicación segura dependiente de S1/S3) y escenarios avanzados (bloqueados por Hito S2 para visibilidad y niebla autoritativa en `ILU-*`, `VIS-*`, `FOG-*`).
4. **Prioridad Baja / Evolutiva (Etapas 6 y 7):** Paridad 3D avanzada, terrenos con elevación, GLB/GLTF (`B3D-003`–`B3D-006`) y refactorización/integración final (`UX-002`, `UX-003`, `SYN-001`, `SYN-002`, tras Hito S3).
