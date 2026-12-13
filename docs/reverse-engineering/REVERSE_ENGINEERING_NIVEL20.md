# Ingeniería inversa — Nivel20

> Fase 1 (investigación). Capturas web: 2026-12-11 (`nivel20_step_*`, 36 archivos). Capturas del **Tablero Virtual en vivo**: 2026-12-13 (`nivel20_vtt_step_*`, 32 archivos curados en Git). Versión web visible: `v3.0.15`. Base: viewport 1280×800.
> Evidencia: `evidence/nivel20/`. Ver [EVIDENCE_INDEX.md](./EVIDENCE_INDEX.md).

## 0. Alcance y limitaciones (leer primero)

- El navegador contaba con una **sesión autenticada propia** del usuario evaluador. No se cerró sesión, no se alteraron credenciales ni se modificaron campañas ni personajes existentes.
- **Parte 1 (2026-12-11):** sitio web, compendio, ficha de personaje propia, campañas y sala de combate/chat (`tracking_log`).
- **Parte 2 (2026-12-13 — Tablero Virtual en vivo):** desde `/tabletop` se pulsó `Crear nueva partida` (la campaña es **opcional**, sin suscripción ni alteración de campañas existentes) y se creó una **sala independiente de prueba** (`/tabletop/<id-sala>`). Se probó el VTT completo en vivo y al finalizar se borró el token de prueba (`Enana clérigo`), dejando el tablero limpio.
- **Limitaciones observadas:**
  - **Sin botón de borrado de sala:** ni el menú `Sala` ni `/tabletop` ofrecen opción para eliminar definitivamente una sala independiente.
  - **Sin vista de jugador ni campañas vinculadas en la sala de prueba:** al ser sala independiente sin campaña vinculada, no hubo rastreador de iniciativa dentro del VTT ni se probó una segunda sesión como jugador (vista de jugador = `NO_VERIFICADA`).
  - **Galerías 3D de pago:** `Galería de miniaturas` (48 modelos) y `Galería de escenografía` (78 modelos) muestran sus ítems bloqueados tras **`Suscripción Oro`** (`OBSERVADA_PARCIALMENTE` en UI / `INACCESIBLE` para colocación gratuita).
  - **Publicidad:** Google AdSense en compendio, `/changelog` y viñeta `#google_vignette` al abrir `Menú de usuario` en `/tabletop` o clicar filas del Bestiario.
  - **Sin videos:** solo secuencias de capturas.

## 1. Rutas observadas

| Ruta | Contenido | Acceso |
|---|---|---|
| `/` | Bienvenida, Patreon, menú | público/sesión |
| `/games`, `/games/dnd-5` | 6 sistemas; hub D&D 5e (2014) con menú `Explorar` (9 enlaces) | público |
| `/games/dnd-5/{creatures,professions,spells,feats,items,conditions,rulebooks,races,backgrounds}` | Compendio (`/classes` devuelve **HTTP 404**; ruta real: `professions`) | público (colección requiere cuenta) |
| `/characters`, `/characters/setup`, `/games/dnd-5/characters/<id>` | Mis personajes, parcial AJAX de creación (sin estilos directo), ficha | cuenta |
| `/campaigns`, `/games/dnd-5/campaigns/<id>`, `.../tracking_log` | Campañas, detalle y sala de combate + chat/dados | cuenta |
| `/tabletop` | Lobby del Tablero Virtual (`Crear nueva partida`, `Unirse`) | cuenta |
| `/tabletop/<id-sala>` | **Tablero Virtual (VTT v2) en vivo** (3D/2D WebGL) | cuenta (sala gratuita) |
| `/changelog`, `/patreon` | Novedades, mecenazgo | público |

## 2. Inventario visual: Web, Ficha y `tracking_log`

- **Barra superior web + navegación contextual:** `NIVEL20`, pantalla completa, `Novedades`, `Solicitudes de amistad`, menú de usuario; en `/games/dnd-5` cambia a navegación contextual + `Explorar`.
- **Ficha de personaje:** cabecera (`Listado`, `Editar`, `Subir de nivel`, `Compartir`, `Imprimir en PDF`, `Más acciones`, XP) + pestañas (`Información`, `Trasfondo`, `Rasgos`, `Equipo`, `Compañeros`, `Acciones` con filtros y comandos rápidos).
- **`tracking_log`:** layout de 2 paneles a pantalla completa (`PERSONAJES` con barra de combate `Aplicar daño o curación`, `Encuentro`, `Iniciativa`, `Descanso`, `Repartir experiencia`, `Ajustes`, asalto/turno + temporizador y tarjetas; derecha `SALA DE CHAT Y DADOS` con botones `Aplicar X como daño o curación` y cajón `Dados`).

## 3. Inventario visual: Tablero Virtual en vivo (`/tabletop/<id-sala>`, 1280×800)

### A. Barra de navegación superior (`Tablero virtual`)
1. **`Jugar` + `?` (`Controles de la herramienta`)**: submenú con `Jugar`, `Seleccionar` (`Modo selección`), `Señalar` (`Forma del cursor`: `Por defecto`/`Mano`, `Color`), `Medir` (chincheta mantener, limpiar), `Áreas de efecto` (`Círculo`, etc., `Mostrar la flecha`, chincheta mantener, `Visibilidad`, `Color`, limpiar). Las herramientas secundarias y modos especiales muestran el botón contextual `Volver a jugar`. (`nivel20_vtt_step_8_shot_1_vtt_initial_1280x800`)
2. **Selector de capa activa** (por defecto `Personajes`): 7 capas (`Tejados`, `Entorno`, `Personajes`, `Rivales`, `Mobiliario`, `Suelo`, `Oculta`), `Ocultar capa activa`, `Bloquear capa activa` y `Listado de capas` (ventana flotante, `step_27_shot_1`).
3. **`Tablero`**: `Personajes`, `Escenografía`, `Mapas`, `Galería de miniaturas` (48, bloqueados tras `Suscripción Oro`, `step_55_shot_1`), `Galería de escenografía` (78: Entorno 31, Objetos, Construcciones, bloqueados tras `Suscripción Oro`), `Ambientación` (`Iluminación` 9 presets + ajuste, `Efectos ambientales`, `Cielo y fondo`, `Restablecer`, `step_23_shot_6`). (`step_10_shot_3`)
4. **`Niebla`**: `Activar niebla de guerra`, `Mostrar zonas exploradas` (habilitado solo activa), `Ver a través de la niebla` (solo activa), `Editar muros`.
5. **`Escenas`**: `Listado de escenas`, `Guardar como nueva`, `Zona de reaparición` (`Vaciar zona`, `Volver a jugar`, `step_36_shot_1`).
6. **`Vista`**: `Vista 3D` (toggle 3D ↔ 2D cenital), `Mostrar estela de movimiento`, `Cámara de los jugadores` (`Bloquear cámara participantes`, `Forzar punto de vista`) (`step_13_shot_1`).
7. **`Dados`**: ventana flotante `d4..d100`, fórmula, `Lanzar como...`, `Lanzar`, `Limpiar` y enlace a `/dices`.
8. **`Sala`**: `Invitar` (enlace de sala), `Manual`, `Novedades`, `Ajustes`, `Alternar pantalla completa`, `Modo oscuro`, `Salir` (`step_13_shot_3`).
9. **Participantes (`1`)**: lista de conectados.

### B. Panel lateral derecho, selección de tokens y `Ajustes`
- **Panel lateral derecho** (`Chat y dados`, `Ajustes`, `Más ajustes del chat`: sonido/borrar): cajón `Dados`, historial con Markdown y dados 3D, selector de visibilidad (`Todo el mundo`, `Master y remitente`, `Solo remitente`, `Nadie`), `Interactuar como` (`step_13_shot_5`, `step_20_shot_3`).
- **Panel contextual `Tokens seleccionados`** (arriba izq.): nombre + capa, `Cambiar capa`, `Visible · Ocultar`, `Libre · Bloquear`, `Cancelar selección`, `Editar`, `Duplicar`, `Borrar` (`step_67_shot_1`).
- **Modal `Tabletop Token` (`Editar`)**: `Lo esencial` (Imagen, Nombre, `Tamaño` ½×½ a 5×5, 11 `Equipos`, `Ocultar nombre`), `Aspecto` (`Ficha 2D`: recorte, bordes, `Orientación` [`Girar al desplazarse`, indicador de dirección, `Libre | Fija | Mirar a la cámara`] + `Miniatura 3D` 5 modos + `Peana 3D`), `Durante la partida` (`Visión y niebla`, `Iluminación`, `Visibilidad y movimiento`), `Biblioteca` (`step_71_shot_1..2`).
- **Modal `Ajustes`**: `Apariencia`, `Chat` (incluye mensajes flotantes), `Tiradas de dados` (en tablero/web/solo resultados, volumen, colores, autolimpiar), `Miniaturas` (numerar repetidas, magnetismo rejilla), `Calidad` (`Alta`, `Sólo 2D`, `Baja`, `Media`, `Ultra`, `Personalizada`) + `Opciones avanzadas` (10 controles: FPS primer/segundo plano, sombras entorno/luces, lluvia, nieve, viento, niebla atmosférica, relámpagos, forzar cámara 2D; `step_20_shot_1`, `step_183_shot_1`).

## 4. Interacciones probadas (reproducibles)

### Web, compendio y ficha
1. Desplegables `Juegos`, usuario y `Solicitudes de amistad` (`nivel20_step_4_shot_1..3`).
2. Búsqueda de `Bola de fuego` en `/spells` y detalle con unidades conmutables (`step_17`, `step_19`).
3. Clic en fila de `/creatures` → dispara `#google_vignette` (`step_21`).
4. Ficha propia → `Acciones` cambia panel; `Equipo` sin cambio visible en primer clic (`step_42_shot_2`).

### Tablero Virtual en vivo (`/tabletop/<id-sala>`)
5. **Creación:** `/tabletop` → `Crear nueva partida` → nombre de prueba → entra a la sala en vivo (`nivel20_vtt_step_6_shot_1`, `step_8_shot_1`).
6. **Cámara y 2D/3D:** rueda (zoom), arrastre derecho/central, `W/A/S/D` (mover), `Q/E` (rotar), `ESC` (cerrar modo) y toggle `Vista -> Vista 3D` alternan a vista cenital 2D (`step_53_shot_1`).
7. **Tokens:** en `Tablero -> Personajes -> Personajes Nivel20 · Pública`, arrastrar fila no coloca token; el botón verde de reproducción activa `Colocar elementos` (`step_61_shot_1`, `step_65_shot_2`). Arrastrar mueve con snap; `Bloqueada`, `Ocultar`, `Cambiar capa` y escalado a `2×2` funcionan (`step_67_shot_1`, `step_73_shot_2`). `Duplicar` entra en `Colocar elementos` precargado (`Enana clérigo 2`, `step_80_shot_1`). `Borrar` elimina el token (`step_187_shot_2`). Clic derecho sobre token rota la cámara (no abre menú) y tecla `R` no rota el token.
8. **Niebla y muros:** `Niebla -> Activar niebla de guerra` oscurece el tablero con `Ver a través de la niebla` desactivado y habilita `Editar muros` (`step_82_shot_2`, `step_84_shot_3`).
9. **Medir, AoE y Señalar:** `Medir` muestra distancia en unidades con etiqueta de usuario (`1.8 UD.`) (`step_45_shot_1`); `Áreas de efecto` dibuja círculo con flecha/color (`step_43_shot_4`); `Señalar` muestra etiqueta 3D (`step_45_shot_2`). **No existen herramientas de dibujo libre** en el tablero.
10. **Dados 3D y chat:** enviar `**negrita**`/`_cursiva_` y lanzar `1d20+3` ejecuta animación 3D sobre el tablero (`9 + 3 = 12`) (`step_20_shot_3`).
11. **Recarga (`page.reload`):** tras recargar la sala de prueba, persistieron el historial de chat, la tirada `12` y el token colocado (`step_98_shot_1`).

## 5. Pruebas Responsive

| Viewport | Web (`/` y ficha propia) | Tablero Virtual (`<id-sala>`) |
|---|---|---|
| 1728×864 | 2 columnas; nombre de usuario visible | Barra superior completa incluso con panel lateral abierto (`nivel20_vtt_step_98_shot_3`) |
| 1280×800 | 2 columnas, nav 1 línea | Panel cerrado = textos completos; panel abierto = `Escenas`, `Vista`, `Dados` y `Sala` colapsan en `... Más` (`step_98_shot_4`) |
| 1024×768 | Mantiene 2 columnas; oculta nombre usuario | Panel abierto = botones principales solo-icono + `... Más` (`step_98_shot_5`) |
| 850×700 | Mantiene 2 columnas; AdSense recorta borde derecho | Incluso con panel cerrado colapsa en `... Más`; con panel abierto (~570 px) deja lienzo estrecho a la izquierda (`step_98_shot_6`) |

## 6. Clasificación de evidencias y comparación con Tablero D&D

| Función | Clasificación | Evidencia / explicación | Estado en Tablero D&D |
|---|---|---|---|
| Tablero Virtual 3D/2D con toggle `Vista 3D`, cámara WASD/QE y calidad avanzada | CONFIRMADA_DIRECTAMENTE | `step_8_shot_1`, `step_53_shot_1`, `step_183_shot_1` | B2D implementado / B3D experimental (sin presets FPS/calidad) |
| 7 capas (`Tejados..Oculta`), ocultar/bloquear capa y cambiar capa de token | CONFIRMADA_DIRECTAMENTE | `step_27_shot_1`, `step_67_shot_1` | Ya existe en Tablero D&D (CAP-001; filtrado servidor pendiente en Hito S2) |
| Niebla de guerra por equipos, zonas exploradas y editor de muros | CONFIRMADA_DIRECTAMENTE (UI/flujo DM; efecto por equipo `NO_VERIFICADA` sin vista jugador) | `step_82_shot_2`, `step_84_shot_3` | Parcial (FOG-001, PAR-001; filtrado servidor pendiente en Hito S2) |
| Zona de reaparición (`Zona de reaparición`) | CONFIRMADA_DIRECTAMENTE | `step_36_shot_1` | Parcial (`SpawnZone` existe sin usar en spawn — CAP-003) |
| Medición (`1.8 UD.`), AoE (`Círculo`, flecha, mantener) y `Señalar` (cursor/ping) | CONFIRMADA_DIRECTAMENTE | `step_43_shot_4`, `step_45_shot_1..2` | Parcial en 2D; pendiente en 3D (B3D-003) |
| Tokens: colocar, duplicar, escalar, bloquear, ocultar, 11 equipos, peana, orientación 2D | CONFIRMADA_DIRECTAMENTE | `step_65_shot_2`, `step_71_shot_1..2`, `step_73_shot_2` | Parcial (TOK-001..004; falta orientación 2D `Fija`/`Mirar a cámara`) |
| Galerías 3D de miniaturas (48) y escenografía (78) | OBSERVADA_PARCIALMENTE (catálogo visible) / INACCESIBLE (colocación gratuita) | Bloqueadas tras `Suscripción Oro` (`step_55_shot_1`) | Ya existe en Tablero D&D **gratis** (GAL-002: 48+78 modelos procedurales) |
| Ambientación (9 presets iluminación, efectos lluvia/nieve/viento/niebla/relámpagos) | CONFIRMADA_DIRECTAMENTE | `step_23_shot_6`, `step_183_shot_1` | Parcial (`AmbiencePanel`, AMB-001/002; duplicidad legacy) |
| Dados 3D en tablero, visibilidad en chat (`Todo el mundo`/`Master`/`Remitente`/`Nadie`) | CONFIRMADA_DIRECTAMENTE | `step_20_shot_3`, `step_13_shot_5` | Parcial (sin dados 3D animados; en `main`, **S1-D ya implementó el enrutamiento de `/gmroll` al emisor y DM autenticado**; modos adicionales siguen pendientes) |
| Dibujo libre en tablero | CONFIRMADA_DIRECTAMENTE (ausente) | No existe herramienta en barra | Ya existe en Tablero D&D (DIB-001) |
| Compendio, ficha con `Acciones`, PDF y `tracking_log` ("Aplicar X como daño/curación") | CONFIRMADA_DIRECTAMENTE | `nivel20_step_13..58` | Parcial (EFE-003 manual; ficha/PDF existen) |
| Vista de jugador en VTT, tracker en VTT de campaña y automatización AoE multiobjetivo | **NO_VERIFICADA** | No probadas en esta fase | Vista jugador parcial (`ADM-001`); AoE auto pendiente (Etapa 3) |
