# Hoja de Ruta de Desarrollo por Fases — Tablero D&D

> **Repositorio:** `LeandroNallibAsis/Tablero-DnD-Free-beta`  
> **Rama base de partida:** `main` (`167de49a310e77be70b6a0844053b1fe3bf41e0c`, con PR #7 y PR #8 fusionados)  
> **Documento hermano:** [MASTER_FEATURE_CATALOG.md](./MASTER_FEATURE_CATALOG.md)  
> **Estado de ejecución:** Etapa 0 completada (documentación y auditoría). **No iniciar Etapa 1 ni implementación funcional hasta que el usuario y ChatGPT revisen y aprueben esta documentación.**

---

## 1. Mapa de Dependencias entre Etapas y Línea Paralela de Seguridad

```mermaid
flowchart TD
    E0["Etapa 0: Documentación y auditoría"] --> E1["Etapa 1: Movimiento táctico y medición 2D"]
    E1 --> E2["Etapa 2: Experiencia de dados"]
    E2 --> E3["Etapa 3: Resolución automática de combate"]
    E1 --> E4["Etapa 4: Editor de mapas 2D (módulo separado)"]
    E4 --> E5["Etapa 5: Escenarios avanzados (luz, sombras, niebla)"]
    E3 --> E7["Etapa 7: Integración general y auditoría final"]
    E5 --> E6["Etapa 6: Construcción y experiencia 3D"]
    E6 --> E7
    SP["Seguridad paralela (REST, WS, aislamiento, secretos DM)"] -.->|"Hito S1 antes de combate"| E3
    SP -.->|"Hito S2 antes de visibilidad autoritativa"| E5
    SP -.->|"Hito S3 antes de cierre"| E7
```

---

## 2. Etapas de Desarrollo Ordenadas

### Etapa 0 — Documentación y Auditoría *(Actual)*
- **Objetivo:** Establecer la línea base verificada del código real, el inventario completo de 35 módulos, la deuda técnica, las dependencias y los criterios de aceptación.
- **Entregables:**
  - [MASTER_FEATURE_CATALOG.md](./MASTER_FEATURE_CATALOG.md) (35 módulos + Anexos 3A, 3B y 4).
  - [PHASE_ROADMAP.md](./PHASE_ROADMAP.md) (Etapas 0–7 + Seguridad paralela + Reglas de trabajo).
- **Auditoría ejecutada y deuda técnica registrada:**
  - Validado `npm run check` (0 errores/advertencias), `node --test tests/board2d.test.ts tests/security.test.ts` (16/16 pasan) y `cargo test` (1/1 pasa).
  - Documentadas las 6 duplicidades/inconsistencias (`VttBoard` vs `VttBoard3D`, `weather` legado vs `ambience`, `AssetsPropsModal` vs `SceneryGalleryModal`, `MonsterTemplate` sin `model_id`, `handleQuickRoll` vs `handleRollFormula`, `CR_XP_MAP` duplicado y `"srd-wolf"`/`"srd-bugbear"` repetidos en `bestiary.rs`).
  - Documentadas las vulnerabilidades críticas en `server/src/ws.rs`, `main.rs`, `db.rs` y `protocol.rs` (`Option<Option<T>>`).
- **Criterios de aceptación:** Ambos documentos revisados por usuario y ChatGPT; `main` intacto; PR documental abierto sin fusionar.

---

### Etapa 1 — Movimiento Táctico y Medición 2D
- **Objetivo:** Consolidar el movimiento táctico preciso en 2D, la medición multi-segmento y el respeto estricto de obstáculos y reglas de cuadrícula antes de construir combate automático encima.
- **IDs del catálogo cubiertos:** `MOV-001` a `MOV-006`, `MED-001` a `MED-004`, `B2D-003`, `B2D-004`, `PAR-001` a `PAR-003`.
- **Alcance técnico:**
  - Movimiento de tokens individuales y grupales (`move_token` / `move_tokens`) con estela e interpolación visual suave (`MOV-005`) y desplazamiento por teclado (`MOV-006`).
  - Medición de distancias y recorridos por puntos de paso (*waypoints*) mostrando consumo frente a `sheet.speed` (`MOV-004`).
  - Reglas de cuadrícula configurables (`dnd5e`, `euclidean`, `manhattan`, `free`) compartidas en un módulo puro de geometría (`client/src/lib/geometry.ts` + espejo en Rust) y preparación para cuadrícula hexagonal (`B2D-004`).
  - Restricciones de movimiento e integración con paredes, ventanas y puertas cerradas, considerando tamaño del token (`size > 1`) y validación de colisión/permisos también en el servidor.
  - Módulo geométrico de áreas de efecto (círculo, cono, cubo, línea) y detección de tokens alcanzados (`MED-004`) para reutilizar en Etapa 3.
  - Pruebas unitarias exhaustivas de cancelación (`Escape`), límites de velocidad, colisiones y sincronización multi-cliente.
- **Ramas pequeñas sugeridas:**
  1. `feat/tactical-geometry-and-waypoints`
  2. `feat/movement-restrictions-and-server-validation`
  3. `feat/aoe-token-intersection`
- **Dependencias:** Etapa 0 aprobada.
- **Riesgos:** Desincronización entre posición optimista del cliente y rechazo del servidor por pared/capa bloqueada; se mitiga revirtiendo la vista local ante rechazo `move_rejected` y cubriendo con pruebas unitarias.
- **Criterios de aceptación:** Cero regresiones en `VttBoard.svelte`, `Escape` cancela sin emitir WS, medición coincide con `diagonal_rule`, el servidor rechaza movimientos ilegales de jugadores.

---

### Etapa 2 — Experiencia de Dados
- **Objetivo:** Hacer configurable la visualización de tiradas sin interrumpir el flujo táctico del tablero ni forzar cambios de pestaña.
- **IDs del catálogo cubiertos:** `DAD-001` a `DAD-004`, `CHT-002`, `UX-001`.
- **Alcance técnico:**
  - Unificar `handleQuickRoll()` (`App.svelte:906-916`) y `handleRollFormula()` (`App.svelte:1534-1542`) respetando la preferencia de presentación del usuario.
  - Implementar selector individual (jugador y DM): **modo en chat**, **ventana flotante superior derecha** o ambos.
  - Ventana flotante con tamaños **compacto** y **ampliado**, botones de **minimizar/expandir** e **historial de tiradas** de la sesión.
  - Preferencias individuales de **animaciones configurables** y **sonidos configurables** (reparando de paso `playSfx('spell')` -> `'thunder'` en `lightning_triggered`).
  - Actualización en tiempo real vía `dice_rolled`, diseño responsive en `1728×864`, `1280×800`, `1024×768`, `850×700` y temas claro/oscuro.
  - Tiradas secretas (`/gmroll` y botón secreto) entregadas al emisor **y** al DM autenticado sin filtrar a otros jugadores.
  - Migrar iniciativa (`rollTokenInitiative`, `handleRollSheetInitiative`) y recargas de `Math.random()` al motor de servidor (`dice.rs`).
- **Ramas pequeñas sugeridas:**
  1. `feat/floating-dice-tray-and-preferences`
  2. `fix/secret-rolls-dm-routing-and-server-rng`
- **Dependencias:** Etapa 0 (y coordinación con `SEG-004` para entrega segura de tiradas secretas).
- **Riesgos:** Solapamiento de la ventana flotante con la barra superior o el zoom HUD en `850×700`; mitigar validando las 4 resoluciones en ambos temas.
- **Criterios de aceptación:** En modo flotante ninguna tirada cambia `sidebarTab` ni abre `sidebarCollapsed`; las preferencias persisten por usuario; las tiradas secretas solo las ven el autor y el DM.

---

### Etapa 3 — Resolución Automática de Combate
- **Objetivo:** Permitir seleccionar un ataque, habilidad o conjuro, designar uno o varios objetivos o un área AoE, y resolver automáticamente tiradas, salvaciones, daño, resistencias y estados con autoridad del servidor.
- **IDs del catálogo cubiertos:** `ATA-001`, `ATA-002`, `CON-001` a `CON-003`, `TAT-001`, `TAT-002`, `TSA-001`, `COM-001` a `COM-003`, `EFE-001` a `EFE-003`, `INI-001`, `INI-002`.
- **Alcance técnico:**
  - Normalizar modelo de datos en `protocol.ts` / `protocol.rs` / `dnd5e.ts` / `fiveEToolsImport.ts`:
    - Unificar claves de atributo (`STR`..`CHA`) eliminando `'DES'`/`'SAB'`/`'ATAQUE'` en `STARTER_SPELLS_5E`.
    - Añadir `resolution_type: 'attack' | 'save' | 'auto'`, `damage_type`, `half_on_save`, `is_healing`, `range_ft`, `aoe_shape`, `aoe_size_ft`, `upcast_formula`, `applied_condition` y `rounds`.
    - Añadir defensas a `Token`/`CharacterSheet`/`MonsterTemplate`: `damage_resistances`, `damage_vulnerabilities`, `damage_immunities`, `condition_immunities`.
  - Selector de objetivos individuales y modo de colocación de AoE (círculo, cono, cubo, línea) conectado a `MED-004`.
  - Validación estricta para **no resolver como salvación un ataque con tirada de ataque ni viceversa**.
  - Motor de resolución en servidor (`server/src/combat.rs` apoyado en `dice.rs`): ataque vs CA (ventaja/desventaja/bonificadores/críticos), salvación vs CD por objetivo, daño completo/mitad/nulo, aplicación de resistencias/vulnerabilidades/inmunidades y estados con duración.
  - Flujo de **confirmación manual del DM** en casos ambiguos (borde de AoE, cobertura dudosa, objetivos ocultos) y **reversión/corrección** mediante snapshot previo de la operación.
  - Tarjeta resumen detallada en chat (y visor flotante si aplica).
- **Ramas pequeñas sugeridas:**
  1. `feat/combat-schema-normalization-and-defenses`
  2. `feat/board-targeting-and-aoe-capture`
  3. `feat/server-combat-resolution-and-revert`
- **Dependencias:** Etapa 1 (`MED-004` detección AoE), Etapa 2 (presentación de resultados) y **Hito de Seguridad S1** (autorización WS + identidad del remitente).
- **Riesgos:** Complejidad de reglas D&D 5e con efectos especiales o conjuros sin daño; mitigar soportando confirmación DM y edición/reversión directa de cada objetivo.
- **Criterios de aceptación:** Ningún ataque se resuelve como salvación ni viceversa; todas las tiradas y deducciones de PG ocurren en servidor; el DM puede revertir un lote completo restaurando PV y condiciones previas; pruebas unitarias en Rust y TypeScript cubren críticos, mitad por salvación, resistencias e inmunidades.

---

### Etapa 4 — Editor de Mapas 2D *(Módulo Central Separado)*
- **Objetivo:** Construir el módulo de autoría de mapas inspirado funcionalmente en Crosshead (Dungeondraft / Nimblehold), separado del tablero de juego en vivo y conectado al modelo de escenas del VTT.
- **IDs del catálogo cubiertos:** `MAP-001` a `MAP-008`, `TER-001` a `TER-004`, `EDI-001` a `EDI-003`, `PAR-004`, `OBJ-001`, `OBJ-002`, `GAL-003`, `DIB-002`.
- **Alcance técnico:**
  - Nueva vista/workspace `MapEditor.svelte` desacoplada de `VttBoard.svelte`.
  - Herramientas de **terrenos** (pinceles, mezcla de texturas, montañas/laderas/elevaciones 2D, ríos/lagos/cascadas/costas, caminos/senderos).
  - Herramientas de **habitaciones y edificios** (generación de suelos + paredes automáticas, paredes con estilo y pilares, puertas/ventanas, escaleras, techos/plantas).
  - Herramientas de **objetos y decoración** (catálogo de recursos original, agrupación/prefabs, copiar/pegar/duplicar/rotar, recoloreado/variantes).
  - **Capas**, **pila Deshacer/Rehacer** (`history.ts`), **guardado automático**, **plantillas** y **exportación/importación** (PNG, JSON nativo, `.dd2vtt`).
  - Publicación directa como escena reutilizable consumible por el tablero 2D y preparada con metadatos de altura para 3D.
- **Ramas pequeñas sugeridas:**
  1. `feat/map-editor-shell-history-and-layers`
  2. `feat/map-editor-terrain-water-and-paths`
  3. `feat/map-editor-rooms-walls-and-portals`
  4. `feat/map-editor-objects-prefabs-and-export`
- **Dependencias:** Etapa 1 (`PAR-*`, `B2D-*`), módulo `GAL-001` consolidado.
- **Riesgos:** Peso de proyectos grandes en JSON/SQLite o texturas en WebGL; mitigar usando capas serializables compactas, compresión de texturas y guardado incremental.
- **Criterios de aceptación:** Crear un mapa desde cero con terreno, agua, camino, habitación, puertas y muebles; deshacer/rehacer pasos; exportar `.dd2vtt`/JSON y cargarlo en el tablero 2D sin pérdida de paredes ni rejilla.

---

### Etapa 5 — Escenarios Avanzados
- **Objetivo:** Elevar la inmersión táctica y visual con iluminación diferenciada, visibilidad autoritativa en servidor, niebla persistente y efectos ambientales unificados.
- **IDs del catálogo cubiertos:** `ILU-001` a `ILU-003`, `VIS-001` a `VIS-003`, `FOG-001`, `FOG-002`, `AMB-001` a `AMB-003`, `CAP-001` a `CAP-003`.
- **Alcance técnico:**
  - Diferenciar luz brillante/tenue y visión en oscuridad (`darkvision_ft`) en 2D/3D, más parpadeo opcional de fuentes.
  - Añadir barreras unidireccionales y cerraduras en puertas (`PAR-002`, `PAR-003`).
  - Sincronizar/filtrar niebla de guerra y visibilidad de tokens desde servidor (`FOG-002`) para que jugadores no reciban coordenadas de enemigos tras paredes o niebla no explorada.
  - Consolidar `AmbientSettings` eliminando los campos legados `weather` y `ambient_light`, y añadir soporte opcional para mapas animados (`AMB-003`).
  - Ocultación automática de capa `roofs` cuando un token entra en un edificio.
- **Ramas pequeñas sugeridas:**
  1. `feat/bright-dim-light-and-darkvision`
  2. `feat/server-fog-and-token-visibility-filtering`
  3. `feat/ambience-consolidation-and-animated-maps`
- **Dependencias:** Etapa 4 (mapas con edificios/puertas/alturas) y **Hito de Seguridad S2** (filtrado autoritativo por jugador).
- **Riesgos:** Coste de CPU al recalcular visibilidad por jugador en servidor; mitigar calculando por escena solo al mover tokens/abrir puertas y cacheando polígonos.
- **Criterios de aceptación:** Un jugador no recibe en red tokens ocultos tras muros cerrados; Darkvision permite ver en escala de grises sin luz; puertas cerradas con llave solo las abre el DM.

---

### Etapa 6 — Construcción y Experiencia 3D
- **Objetivo:** Llevar el tablero 3D de estado experimental/parcial a paridad funcional real con el 2D, aprovechando alturas de terreno y edificios del editor.
- **IDs del catálogo cubiertos:** `B3D-001` a `B3D-006`, `OBJ-001`, `TOK-003`, `GAL-002`.
- **Alcance técnico:**
  - Corregir redimensionado dinámico de `groundGeo` cuando cambia `grid.size` o dimensiones del mapa (`B3D-002`).
  - Paridad de herramientas en 3D: regla, plantillas AoE, selector de objetivos, pines, dibujos, multiselección, arrastre de props y cancelación con `Escape` (`B3D-003`).
  - Niebla de guerra real y recorte de visibilidad por paredes en 3D (`B3D-004`).
  - Integrar `MonsterTemplate.model_id` con `miniaturesCatalog.ts` y unificar `AssetsPropsModal` + `SceneryGalleryModal`.
  - Renderizar elevaciones/laderas y edificios multinivel provenientes del editor de mapas (`TER-002`, `EDI-002`) y añadir cargador validado de modelos `.glb`/`.gltf` (`B3D-005`).
- **Ramas pequeñas sugeridas:**
  1. `fix/3d-grid-resize-and-tools-parity`
  2. `feat/3d-fog-walls-and-props-editing`
  3. `feat/3d-terrain-elevation-buildings-and-gltf`
- **Dependencias:** Etapa 1, Etapa 4 y Etapa 5.
- **Riesgos:** Fugas de memoria WebGL o caída de FPS en GPU integradas; mitigar con reutilización de geometrías/materiales, límite de luces activas y modos de calidad (`low`/`medium`/`high`).
- **Criterios de aceptación:** Cambiar de vista 2D a 3D conserva selección, herramientas, puertas, niebla y objetivos de combate sin fugas de memoria WebGL.

---

### Etapa 7 — Integración General, Rendimiento y Auditoría Final
- **Objetivo:** Consolidar arquitectura, persistencia, rendimiento, accesibilidad y cobertura integral de pruebas antes de cerrar versión estable.
- **IDs del catálogo cubiertos:** `SYN-001` a `SYN-003`, `UX-001` a `UX-003`, `CMP-001`, `CMP-002`, `PER-004`, `PER-005`, `BES-001`.
- **Alcance técnico:**
  - Modularizar `server/src/ws.rs` (2.451 líneas) por dominios (`rest_api.rs`, `ws_combat.rs`, `ws_scene.rs`, `ws_campaign.rs`) y `client/src/App.svelte`.
  - Robustecer `server/src/db.rs`: ejecución no bloqueante (`spawn_blocking`/worker), transacciones explícitas en borrados e importaciones, tabla de migraciones versionada, índices y manejo real de errores SQLite.
  - Evitar pérdidas por `RecvError::Lagged` en WebSocket con resincronización automática y desalojo de salas inactivas en `AppState.rooms`.
  - Completar categorías `class`/`race` en `compendium.rs`, corregir los IDs duplicados `"srd-wolf"`/`"srd-bugbear"` en `bestiary.rs` y añadir script `test` en `client/package.json`.
  - Auditoría final de accesibilidad (teclado/ARIA/contraste en ambos temas) y pruebas de regresión 2D + 3D en las 4 resoluciones objetivo.
- **Ramas pequeñas sugeridas:**
  1. `refactor/server-modules-and-async-sqlite`
  2. `feat/ws-resync-and-room-eviction`
  3. `test/e2e-accessibility-and-performance-audit`
- **Dependencias:** Etapas 1 a 6 y cierre de **Hito de Seguridad S3**.
- **Criterios de aceptación:** `npm run check`, `npm run build`, pruebas de cliente y `cargo test` ampliados pasan al 100%; auditoría de seguridad y rendimiento sin hallazgos críticos abiertos.

---

## 3. Línea de Trabajo Independiente: Seguridad Paralela

Esta línea corre **en paralelo** a las etapas funcionales y tiene prioridad bloqueante en sus tres hitos (`S1`, `S2`, `S3`):

| Área de seguridad | Brecha actual detectada en auditoría | Acción requerida | Hito límite |
|---|---|---|---|
| **Autenticación y sesiones** | `gm_secret` en texto plano solo al enviar `Join`; si está vacío cualquiera entra como DM; sin tokens para REST. | Emitir token/sesión firmada por conexión y sala; exigir política segura cuando no hay PIN; verificación en tiempo constante / hash. | **Hito S1** (antes de Etapa 3) |
| **Autorización REST y WS** | Ningún endpoint `/api/*` exige auth; `allowed_gm` nunca se comprueba tras `Join`; `POST /api/campaigns` usa `INSERT OR REPLACE`. | Middleware/guardas de rol DM o propietario en cada mutación WS y REST; prohibir sobrescritura de campañas/manuales builtin. | **Hito S1** (antes de Etapa 3) |
| **Aislamiento de salas** | `SwitchScene` (`ws.rs:1645`) carga cualquier `scene_id` de la DB sin comprobar `room_id`. | Validar `scene.room_id == current_room.id` en cada operación de escena, handout o token. | **Hito S1** (antes de Etapa 3) |
| **Anti-suplantación de remitentes** | `Chat`, `RollDice` y `PingMap` aceptan `sender` arbitrario enviado por el cliente. | Ignorar `sender` entrante para identidad y derivarlo siempre del `RoomUser` autenticado en servidor. | **Hito S1** (antes de Etapa 3) |
| **Protección de info privada del DM** | `private_notes` en `GET /api/campaigns` y `Welcome`; tokens `gm`/`hide_name`, pines ocultos y broadcasts de handouts filtran datos a jugadores; `/gmroll` no llega al DM. | Proyectar payloads por rol en servidor (`filter_for_player`) antes de serializar REST y WS; enrutar `/gmroll` solo a emisor y DM. | **Hito S2** (antes de Etapa 5; `private_notes` e info de combate en S1) |
| **Validación de acciones en servidor** | `BuyShopItem` acepta `price_gp < 0`; `GrantLoot` solo da ítems a `token_ids[0]` y acepta monedas negativas; `UpdateToken` tiene bug `Option<Option<T>>`; `NaN`/`Infinity` sin validar. | Deserializador `double_option`, validación de rangos/finitud y enums tipados, RNG en servidor para iniciativa/combate/recargas. | **Hito S1** |
| **Seguridad de recursos y archivos** | Sin endpoint seguro de subida binaria; URLs en `POST /api/assets` sin validación servidor; `AssetsPropsModal` pasa URL sin `sanitizeMediaUrl` en un flujo. | Validar esquemas/tamaño/MIME en servidor y cliente; sanitizar `localStorage` macros y URLs antes de persistir o renderizar. | **Hito S3** (antes de Etapa 7) |

---

## 4. Decisiones que Requieren Confirmación (Usuario + ChatGPT)

Antes de iniciar la Etapa 1, confirmar las siguientes decisiones de diseño y producto:

1. **Política de autenticación sin PIN de DM:** Cuando una campaña se crea sin `gm_secret`, ¿cualquiera puede reclamar rol DM al conectarse (solo recomendado para mesas locales confiables) o debe generarse automáticamente un código de anfitrión/DM obligatorio?
2. **Autoridad del movimiento frente a paredes:** Si un jugador intenta mover su token a través de una pared cerrada, ¿el servidor debe **bloquear y revertir** el movimiento por defecto con un botón de "DM permite atravesar / modo fantasma", o solo bloquear en cliente cuando esté activado en la escena?
3. **Resolución automática de combate — umbral de confirmación:** En conjuros AoE o ataques automáticos, ¿aplicar daño inmediatamente tras confirmar el lanzador (con botón de "Deshacer/Revertir" para el DM) o abrir una pausa previa de aprobación del DM por defecto?
4. **Criterio de intersección en AoE:** Para conos, círculos y líneas sobre cuadrícula 5e, ¿usar criterio "toca la casilla/centro del token" (estilo D&D 5e en cuadrícula) o intersección geométrica exacta configurable por escena?
5. **Almacenamiento de recursos e imágenes del Editor de Mapas:** ¿El editor guardará los assets subidos por el usuario como archivos en disco gestionados por el servidor (nuevo endpoint autenticado `/api/uploads`) o manteniendo URLs/WebP optimizados en SQLite?
6. **Alcance del soporte 3D:** ¿Priorizar modelos procedurales ligeros + importación `.glb`/`.gltf` opcional en Etapa 6, o mantener exclusivamente el catálogo procedural propio ampliado?
7. **Persistencia de historial de chat y macros:** ¿Guardar historial de chat y macros en SQLite por campaña/usuario en lugar de memoria volátil y `localStorage`?

---

## 5. Reglas de Organización del Trabajo (Obligatorias para Todas las Etapas)

1. **No desarrollar varias funcionalidades grandes en una misma rama.**
2. **Usar ramas pequeñas** por tarea o grupo estrechamente relacionado (`feat/...`, `fix/...`, `docs/...`).
3. **Nunca trabajar directamente sobre `main`.**
4. **No fusionar PR sin autorización explícita del usuario.**
5. **Mantener compatibilidad** con las funciones ya existentes.
6. **No reemplazar módulos funcionales** sin justificarlo previamente.
7. **Agregar pruebas unitarias y funcionales** por cada cambio de lógica o protocolo.
8. **Ejecutar `npm run check`** en `client/` antes de cada commit/PR.
9. **Ejecutar `npm run build`** en `client/` para verificar empaquetado de producción.
10. **Ejecutar las pruebas pertinentes del cliente y servidor** (`node --test ...` y `cargo test`).
11. **Validar en navegador** las resoluciones habituales: `1728×864`, `1280×800`, `1024×768` y `850×700`.
12. **Verificar temas claro y oscuro** en cada cambio de interfaz.
13. **Probar regresiones 2D y 3D** antes de dar por cerrada una etapa.
14. **Actualizar esta hoja de ruta** (y el catálogo maestro si cambia un estado) después de cada PR fusionado.
15. **Registrar explícitamente** qué pruebas fueron realmente ejecutadas y cuáles fueron solamente propuestas.

---

## 6. Registro de Verificación de la Etapa 0

### Pruebas realmente ejecutadas en esta auditoría
- `client/`: `npm run check` (`svelte-check --tsconfig ./tsconfig.app.json && tsc -p tsconfig.node.json`) — **Pasó** (0 errores, 0 advertencias).
- `client/`: `node --test tests/board2d.test.ts tests/security.test.ts` — **16/16 pruebas pasaron**.
- `server/`: `cargo test` — **1/1 prueba pasó** (`dice::tests::parses_standard_and_advantage_rolls`).

### Pruebas propuestas (no ejecutadas en esta tarea documental)
- `npm run build` (no requerido al no modificar código fuente en esta rama documental; obligatorio en toda rama de código).
- Pruebas visuales en navegador en `1728×864`, `1280×800`, `1024×768`, `850×700` y temas claro/oscuro.
- Pruebas multicliente WebSocket de autorización, aislamiento de salas y regresión 2D/3D.
