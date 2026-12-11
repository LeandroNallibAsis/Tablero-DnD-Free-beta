# Ingeniería inversa — Roll20

> Fecha de captura: 2026-12-11. Evidencia: `evidence/roll20/` (prefijo `roll20_step_N[_shot_M].png`).

## 0. Alcance y bloqueo (documentado exactamente)

- **El VTT en vivo es INACCESIBLE.** `https://app.roll20.net/` redirige a `/login` y muestra una **verificación anti-bot de Cloudflare** ("Verificación de seguridad en curso", HTTP 403) (`roll20_step_14_shot_1.png`). No se resolvió ni evadió el desafío, no se creó cuenta ni se ingresaron credenciales.
- Todo lo del tablero (capas, iluminación, tokens, turn tracker…) se documenta desde **documentación oficial** (`help.roll20.net/hc/en-us`, leída en el navegador) y se marca **CONFIRMADA_DOCUMENTACIÓN**, nunca CONFIRMADA_DIRECTAMENTE.
- Observado directamente solo: portada, menú Herramientas, flujo de login, fichas D&D (escaparate), **Lanzador de dados público**, **Creador de tokens público**, Help Center.
- Sin videos; solo capturas.

## 1. Observado directamente (público)

| Ítem | Detalle | Evidencia |
|---|---|---|
| Portada `roll20.net` (localizada en ES) | Barra: Jugar ahora, Unirte a una partida, Personajes, Tienda, Herramientas, Compendio, Comunidad, Crear cuenta, Iniciar sesión | `step_4_shot_1` |
| Menú Herramientas | Compendio, audio, marcadores de ficha, Bóveda, Creador de fichas, Lanzador de dados, Herramientas DJ, Demiplane, Dungeon Scrawl | `step_4_shot_2` |
| "VTT Playground Interface" (gráfico promocional) | Muestra capas `TOKEN`, `GM`, `MAP`, `FORE`, `LIGHT` y panel Journal. **Es imagen promocional, no VTT interactivo** → ANUNCIADA | `step_6_shot_1` |
| Panel de login en línea | Correo/contraseña, enlaces a crear cuenta y recuperar | `step_8_shot_1` |
| `/dnd-character-sheet` | Escaparate; abrir el creador redirige a `app.roll20.net/create-account` | `step_16_shot_1` |
| `tools.roll20.net/dice-roller` | Utilizable sin cuenta: d4–d100, `Y/N`, `Mod`, `Dice`, fórmula, historial | `step_18_shot_1` |
| `tools.roll20.net/token-maker` | Pestañas `Library`, `Adjust`, `Export` (PNG, WebM animado); packs requieren cuenta | `step_20_shot_2` |

### Prueba interactiva
1. Abrir `tools.roll20.net/dice-roller`.
2. Escribir `2d20kh1+5` → `Roll`.
3. Resultado: error "THAT'S NOT EVEN MATH - Unexpected character in formula." aunque la ayuda de la propia página lista `4d6kh3` y Quick Rolls `2d20kh1`. Quick Rolls y D20 Roll Report requieren login. (CONFIRMADA_DIRECTAMENTE; `step_20_shot_1`.) Nota: puede ser limitación del roller público, no del VTT.

## 2. Confirmado en documentación oficial

| Área | Capacidad | Clasificación | Estado en Tablero D&D |
|---|---|---|---|
| Capas | Objects & Tokens (Ctrl+O), GM Info Overlay (Ctrl+K), Map & Background (Ctrl+M); Foreground (Ctrl+.) y Dynamic Lighting (Ctrl+,) solo Plus/Pro | CONFIRMADA_DOCUMENTACIÓN | Parcial (7 capas, CAP-001; gm layer sin filtrado servidor — S2) |
| Niebla | Hide/Reveal Mask gratuita | CONFIRMADA_DOCUMENTACIÓN | Parcial (FOG-001) |
| Iluminación | Luz por token (bright/low/color/direccional/total, multiplicador), Place Light, Daylight Mode, visión (Night Vision, cono) | CONFIRMADA_DOCUMENTACIÓN (suscripción) | Parcial (ILU-001); bright/dim: no existe (ILU-002) |
| Barreras | Walls, Transparent, **One-Way**, puertas/ventanas con Secret y Locked, importación UVTT | CONFIRMADA_DOCUMENTACIÓN | Parcial (PAR-*); one-way y cerraduras: no existen; UVTT: existe |
| Opciones de página | Only Update on Drop, Lines Block Movement, GM Darkness Opacity, Darkness Effect | CONFIRMADA_DOCUMENTACIÓN | No existe |
| Tokens | Escala/rotación, bloqueo, `/pausemovement`, radial bubbles (3–4), bar overlay, nameplate, tooltip, 40+ markers, auras (máx. 2), Controlled By, vínculo barra↔atributo | CONFIRMADA_DOCUMENTACIÓN | Parcial (TOK-001/002; auras/markers: existe pero necesita mejoras) |
| Fichas/Journal | Characters y Handouts en carpetas (3 niveles), pestañas Bio/Sheet/Attributes, permisos, Player View | CONFIRMADA_DOCUMENTACIÓN | Parcial (CHT-004, PER-001) |
| Macros | Macros globales `#x`, Token Actions `%{pj|hab}`, `@{selected|attr}`, `?{query}`, plantillas, barra rápida | CONFIRMADA_DOCUMENTACIÓN | Parcial (DAD-002, solo localStorage); requiere decisión de diseño (lenguaje de macros) |
| Chat | `/w`, `/gmroll`, `/sr`, `/ssr`, `/me`, Speak As | CONFIRMADA_DOCUMENTACIÓN | Parcial (sin `/w`; `/gmroll` enrutado al DM tras S1-D) |
| Dados | QuantumRoll, 3D Dice compartidos, Dice Agency | CONFIRMADA_DOCUMENTACIÓN | Parcial (DAD-004) |
| Turn Tracker | Solo GM abre; visible a jugadores; Ctrl+U; `&{tracker}`; items custom con +1/-1 por ronda | CONFIRMADA_DOCUMENTACIÓN | Parcial (INI-001) |
| Dibujo | Freehand, rectángulo/círculo (Alt), polígono/línea, texto, agrupar, clear por capa | CONFIRMADA_DOCUMENTACIÓN | Parcial (DIB-001; DIB-002 pendiente) |
| Art Library | My Library vs Premium Assets, búsqueda AND/OR/-, filtros por tipo | CONFIRMADA_DOCUMENTACIÓN | Parcial (GAL-001) |
| Páginas | Page Menu GM, carpetas, subir imagen/UVTT/Dungeon Scrawl, duplicar/archivar, **Party Toolbox** (mover/dividir grupo, Regroup Players) | CONFIRMADA_DOCUMENTACIÓN | Parcial (CAP-002); split party: no existe |
| Configuración de página | Celda 70px=1", escala (ft/m/km/mi), cuadrícula Square/Hex H/Hex V, reglas diagonales 5e/3.5/Euclid/Manhattan | CONFIRMADA_DOCUMENTACIÓN | Cuadrada: existe; hex: no existe (B2D-004) |

## 3. Responsive (solo web pública `roll20.net`)

| Viewport | Observación |
|---|---|
| 1728×864 | Nav en una línea (64 px) |
| 1280×800 | Nav envuelve (86 px) |
| 1024×768 | Menú → hamburguesa |
| 850×700 | Hamburguesa, héroe centrado |

Capturas `roll20_step_12_shot_1..4`. Responsive del VTT: INACCESIBLE.

## 4. DM vs jugador (documentación)

GM: Page Menu, Turn Tracker (abrirlo), GM layer/notes, Party Toolbox, bloqueo de movimiento, puertas Secret/Locked. Jugadores: tokens controlados, chat, tiradas, Journal según permisos.

## 5. Observaciones

- Funciones avanzadas (iluminación dinámica, foreground, UVTT con luces) son de pago → no replicar lógica de negocio, solo el modelo funcional.
- El help-center en `/hc/es` tiene traducciones automáticas defectuosas; se usó `/hc/en-us`.
