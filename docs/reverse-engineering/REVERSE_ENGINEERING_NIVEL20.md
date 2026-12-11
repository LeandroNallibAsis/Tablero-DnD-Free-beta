# Ingeniería inversa — Nivel20

> Fase 1 (investigación). Fecha de captura: 2026-12-11. Versión visible en el pie: `v3.0.15`. Navegador base: viewport 1280×800.
> Evidencia: `evidence/nivel20/` (prefijo `nivel20_step_N[_shot_M].png`). Ver [EVIDENCE_INDEX.md](./EVIDENCE_INDEX.md).

## 0. Alcance y limitaciones (leer primero)

- El navegador del usuario ya tenía una **sesión autenticada** (usuario propio `LeandroNA`). No se cerró sesión, no se crearon cuentas y no se tocaron credenciales. Las capturas de `/characters`, `/campaigns` y la ficha `Gotus` muestran datos **de la propia cuenta del usuario**, no de terceros.
- **No se entró a una partida del Tablero Virtual en vivo.** Solo se visitó la página de acceso `/tabletop` (descripción + capturas oficiales + botones). El clic en `Unirse a partida existente` dejó el botón en estado activo sin abrir modal ni redirigir durante la prueba. Por tanto **todo lo del tablero (niebla, tokens, miniaturas 3D, etc.) está ANUNCIADO/CONFIRMADA_DOCUMENTACIÓN (página oficial y changelog), no CONFIRMADA_DIRECTAMENTE.**
- Sí se observó directamente la **sala de "Tiradas y registro" (`tracking_log`)** de una campaña propia: panel de combate + chat/dados.
- No se grabaron videos (solo secuencias de capturas).

## 1. Rutas observadas

| Ruta | Contenido | Acceso |
|---|---|---|
| `/` | Bienvenida, Patreon, menú | público/sesión |
| `/games` | 6 sistemas (PF2, D&D 5.5 2024, D&D 5e 2014, Universal, Resurgir del Dragón, D&D 3.5) | público |
| `/games/dnd-5` | Hub del sistema, menú `Explorar` (9 enlaces) | público |
| `/games/dnd-5/{creatures,professions,spells,feats,items,conditions,rulebooks,races,backgrounds}` | Compendio | público (colección del usuario requiere cuenta) |
| `/games/dnd-5/classes` | **HTTP 404** (la ruta real es `professions`) | — |
| `/characters`, `/characters/setup` | Mis personajes, asistente de creación | cuenta |
| `/games/dnd-5/characters/<id>` | Ficha | cuenta |
| `/campaigns`, `/games/dnd-5/campaigns/<id>` , `.../tracking_log` | Campañas, detalle, registro/combate | cuenta |
| `/tabletop` | Acceso al Tablero Virtual | cuenta |
| `/changelog`, `/patreon` | Novedades, mecenazgo | público |

## 2. Inventario visual

| Elemento | Ubicación | Función / interacción observada | Persistente | Rol |
|---|---|---|---|---|
| Barra superior | Arriba, ancho completo | Logo, pantalla completa, `Novedades`, `Solicitudes de amistad` (popover), menú de usuario (`Ver mi perfil`, `Mi cuenta`, `Cerrar sesión`) | Persistente | Cuenta |
| Navegación principal | Bajo la barra | `Inicio`, `Mis personajes`, `Campañas`, desplegable `Juegos`, `Tablero Virtual`; en el hub de sistema cambia a contexto + `Explorar` | Persistente, contextual | — |
| Barra lateral derecha | Home/hub | `APOYAR EN PATREON`, `MENÚ`/`Accesos rápidos` | Persistente | — |
| Filtros de compendio | Cabecera de listas | Texto `#q`, `Nivel`, `Escuela`, `Clase`, `Categoría`, orden, `Buscar`; paginación (39 págs. en conjuros) | Temporal (query string) | — |
| Ficha: cabecera | Arriba de la ficha | `Listado`, `Editar`, `Subir de nivel`, `Compartir`, `Imprimir en PDF`, `Más acciones`, barra de XP | Persistente | Propietario/DM |
| Ficha: pestañas | Bajo la cabecera | `Información`, `Trasfondo`, `Rasgos`, `Equipo`, `Compañeros`, `Acciones` | Temporal | — |
| Pestaña Acciones | Ficha | Filtros `Todo/Ataques/Acciones/Equipo/Recursos`, buscador y comandos rápidos (`Arco corto`, `Iniciativa`, `TS`…) | — | — |
| Campaña: pestañas | Detalle | `Detalles`, `Personajes`, `Diario de campaña`, `Bestiario`, `Tiradas y registro`; botones `Tablero Virtual`, `Tablero Clásico`, `Invitar`, `Equipos` | Persistente | DM (gestión) |
| Tracking log: panel izq. `PERSONAJES` | Pantalla completa 2 paneles | Barra de combate: `Aplicar daño o curación`, `Encuentro`, `Iniciativa`, `Descanso`, `Repartir experiencia`, `Ajustes`; control de asalto/turno + temporizador; tarjetas por iniciativa con barra de PG y ataques rápidos | Persistente | DM (la mayoría) |
| Tracking log: panel der. `SALA DE CHAT Y DADOS` | Derecha | Historial de tiradas con botones `Aplicar X como daño o curación`, cajón `Dados`, ajustes, caja de mensaje con markdown | Persistente | Todos |

Publicidad (AdSense): tiras de chips arriba/abajo, banners en `/changelog` y viñeta intersticial al clicar filas del Bestiario.

## 3. Interacciones probadas (reproducibles)

1. Abrir `Juegos`, menú de usuario y `Solicitudes de amistad` → los tres despliegan popover (`nivel20_step_4_shot_1..3`).
2. `/games/dnd-5/spells` → buscar `Bola de fuego` → 4 resultados; abrir `/spells/bola-de-fuego` → tarjeta con componentes, alcance con unidad conmutable, salvación, listas de clase, `Compartir` (`step_17`, `step_19`).
3. `/creatures` → clic en fila → aparece viñeta publicitaria (`#google_vignette`) (`step_21`).
4. Ficha `Gotus` → clic en `Acciones` → cambia el panel; clic en `Equipo` → **sin cambio visible en la primera captura** (OBSERVADA_PARCIALMENTE) (`step_29`, `step_42`).
5. `/characters/setup` por URL directa → HTTP 200 pero **sin hoja de estilos** (es un parcial AJAX para modal) (`step_29_shot_2`).
6. `/tabletop` → `Unirse a partida existente` → sin modal ni redirección (`step_37_shot_1`).

No probados: doble clic, arrastrar, selección múltiple, menús contextuales, atajos, recarga y guardado dentro del tablero (no se accedió al tablero).

## 4. Responsive (Inicio y ficha `Gotus`)

| Viewport | Resultado |
|---|---|
| 1728×864 | Contenedor centrado, 2 columnas; ficha en 2 columnas, nombre de usuario visible |
| 1280×800 | 2 columnas, navegación en una línea |
| 1024×768 | Mantiene 2 columnas; se oculta el texto del usuario (solo avatar) |
| 850×700 | Mantiene 2 columnas más estrechas, sin hamburguesa; la tira de AdSense recorta ligeramente el borde derecho |

Capturas: `nivel20_step_48_shot_1..7`, `nivel20_step_52_shot_1`. Conclusión: diseño de escritorio que no colapsa; soporte móvil completo **NO_VERIFICADA** (existe app en Google Play, no evaluada).

## 5. Funciones y clasificación

| Función | Clasificación | Evidencia / explicación | Estado en Tablero D&D |
|---|---|---|---|
| Compendio D&D 5e con filtros y detalle | CONFIRMADA_DIRECTAMENTE | `step_13_shot_2`, `step_17`, `step_19` | Parcial (CMP-001: SRD ES con 126 entradas; faltan clases/razas) |
| Asistente de creación de personajes | OBSERVADA_PARCIALMENTE | Solo el parcial `/characters/setup` (juego/campaña/filtro de libros) | Ya existe (PER-002, 6 pasos) — necesita mejoras: filtro por libros |
| Ficha con pestañas, subir de nivel, PDF | CONFIRMADA_DIRECTAMENTE | `step_29_shot_1`, `step_42_shot_2` | Existe (PER-001) / PDF parcial (PER-004) |
| Acciones rápidas desde ficha (tirada) | CONFIRMADA_DIRECTAMENTE (UI) | Pestaña `Acciones` | Existe parcialmente (ATA-001/002) |
| Panel de combate: iniciativa, daño/curación, descansos, XP, encuentro | CONFIRMADA_DIRECTAMENTE (UI en `tracking_log`) | `step_58_shot_2`; no se ejecutó una acción | Parcial (INI-001/002; sin reparto de XP, sin daño en bloque desde chat) |
| Botón "Aplicar X como daño/curación" en tarjeta de tirada | CONFIRMADA_DIRECTAMENTE (UI) | `step_58_shot_2` | Parcial (EFE-003 manual) — **candidato de alto valor** |
| Temporizador de turno | OBSERVADA_PARCIALMENTE | Control visible, no probado | No existe |
| Tablero Virtual 2D con niebla por equipos, tokens, estados | ANUNCIADA | Texto en `/tabletop` y `/changelog` | Parcial (FOG-001, TOK-*) |
| Miniaturas 3D animadas + cambio 2D/3D | ANUNCIADA | `/changelog` | Experimental/implementado (TOK-003, B3D) |
| Tarjetas en chat, botones de acción, colores de dados | ANUNCIADA | `/changelog` | Parcial (CHT-003) |
| Tiradas calculadas en servidor | ANUNCIADA | `/changelog` | Parcial (DAD-001) |
| Diario de campaña | OBSERVADA_PARCIALMENTE | Pestaña existe, contenido no abierto | Parcial (CHT-004) |
| Modelo gratuito + Patreon | CONFIRMADA_DIRECTAMENTE | `/patreon`, `/tabletop` | n/a |
| Automatización AoE con salvaciones multiobjetivo | NO_VERIFICADA | Sin evidencia | No existe (Etapa 3) |

## 6. DM vs jugador

Observado: `Invitar`, `Equipos`, `Editar` campaña y la barra de combate pertenecen al DM de la campaña propia; el rol del usuario fue propietario, por lo que **la vista de jugador no se observó** (NO_VERIFICADA). Las páginas de tablero indican niebla "por equipos".

## 7. Hallazgos de usabilidad

- `/games/dnd-5/classes` → 404; la ruta es `professions` (inconsistencia de nomenclatura).
- Parciales AJAX accesibles sin estilos.
- Publicidad intersticial en el compendio.
- Flujo eficiente a imitar: tirada → botón de aplicar daño/curación directamente en el chat; panel de personajes + chat/dados en una sola pantalla.
