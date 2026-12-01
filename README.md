# Tablero VTT — D&D 5e (Free Beta)

Mesa Virtual (**Virtual Tabletop / VTT**) gratuita, autohospedada y en español diseñada para dirigir y jugar partidas de **Dungeons & Dragons 5ª Edición (5e)** en tiempo real desde el navegador, sin suscripciones ni límites artificiales.

Combina un **Centro de Campaña Pre-Tablero** (inspirado en Nivel20), un **Tablero Táctico 2D/3D** con iluminación dinámica y niebla de guerra, un **Compendio y Bestiario SRD 5.1** compatible con importación JSON de **5e.tools**, y un **Asistente de Creación de Personajes** con importación de fichas PDF.

---

## Objetivos del Proyecto

1. **Ofrecer un VTT gratuito y 100% autohospedable:** Cualquier Director de Juego (DM) puede levantar su propia mesa en red local o internet mediante un único binario compilado o en modo desarrollo, sin depender de cuotas mensuales para usar iluminación dinámica, capas ocultas o compendios.
2. **Integrar gestión de campaña + tablero táctico en un solo flujo:** Unificar la organización previa a la sesión (campañas, fichas, diario, bestiario, manuales, botín y escenas) con el combate en vivo sobre cuadrícula.
3. **Respetar las reglas de D&D 5e en español:** Validar la creación de personajes por clase, raza y trasfondo, automatizar tiradas de ataques, salvaciones, habilidades, concentración, recargas, espacios/puntos de conjuro y descansos.
4. **Facilitar la migración desde otras plataformas:** Permitir importar fichas PDF de **Nivel20**, mapas **Universal VTT (`.dd2vtt` / `.uvtt`)** y paquetes JSON de **5e.tools**.

---

## Funcionalidades Principales

- **Centro de Campaña (Hub Pre-Tablero):** Pantalla inicial para crear o cambiar de campaña (con PIN opcional de DM), configurar rol, revisar fichas de personajes, activar escenas y acceder a todos los módulos antes de entrar al tablero.
- **Tablero Virtual 2D y Vista 3D Isométrica (Pixi.js v8):**
  - Paneo, zoom al puntero, selección múltiple (`Shift + Arrastrar`), regla rápida (`Ctrl + Arrastrar`), plantillas AoE (círculo, cono, cubo, línea) fijables, dibujo libre, texto en mapa, pings y pines interactivos.
  - Modo **3D inclinable** con rotación de cámara (`-45° / 0° / +45°`), miniaturas verticales (*standees*) y selector de calidad gráfica (*Alta / Media / Baja*).
  - **Iluminación dinámica y Niebla de Guerra:** Muros sólidos, puertas interactivas clicables, ventanas, antorchas, visión por token (`60°–360°`), memoria de exploración, vista como jugador para el DM e importación directa de mapas `.dd2vtt / .uvtt`.
  - **Ambientación y Clima:** 4 niveles de luz ambiental (*Día, Atardecer, Noche, Oscuridad total*) y 5 climas (*Lluvia, Tormenta con relámpagos, Viento, Brasas, Nieve*).
- **Barra Táctica de Token y Hoja D&D 5e:**
  - Al seleccionar un token se despliega la barra inferior con control de PG / PG temporales, Iniciativa rápida y 5 cajones desplegables: **Ataques** (incluye Multiataque y Recargas), **Conjuros y ranuras**, **Características y Salvaciones**, **18 Habilidades con buscador** y **Gestión de Token/Estados**.
  - Hoja completa con recursos de clase, grimorio (espacios o **Puntos de Conjuro DMG**), inventario con peso/sintonización, descansos corto/largo, subida de nivel y exportación a PDF.
- **Creador Reglamentario de Personajes + Importador PDF:**
  - 21 razas/subrazas (con regla opcional Tasha `+2/+1`), 14 trasfondos, 13 clases (hasta Artífice y **Multiclase**), 28 armas, 15 armaduras y 6 paquetes de equipo.
  - Validación de **Matriz Estándar**, **Compra de 27 puntos**, tiradas **`4d6kh3`** y límites de habilidades por clase/raza/trasfondo (más modo libre opcional).
  - Importación directa de fichas **PDF (Nivel20 / D&D 5e)**.
- **Compendio SRD 5.1, Bestiario, Diario, Botín y Jukebox:**
  - Manual Base SRD 5.1 en español (conjuros Nv 0–9, objetos mágicos, 15 condiciones, reglas de combate) con botón **`📣 Enviar al Chat`** e importador automático de archivos JSON de **5e.tools**.
  - Bestiario con 32 criaturas base, creador de monstruos, calculadora de dificultad de encuentro y despliegue con patrullas.
  - Diario de campaña con proyección de *handouts*, generador de botín/tiendas, Jukebox Web Audio sincronizado (5 pistas offline + URL externa + 7 SFX) y macros rápidas en chat.

---

## Tecnologías Utilizadas

### Backend
- **Rust** (Edition 2024)
- **Axum `0.8`** (Servidor HTTP, API REST y WebSockets en tiempo real)
- **Tokio `1.x`** (Runtime asíncrono)
- **SQLite (`rusqlite` bundled)** (Persistencia local automática en `vtt.db` sin necesidad de instalar motores externos)
- **Serde / Serde JSON** (Serialización de estado y protocolos)
- **Tower-HTTP** (CORS y servicio de archivos estáticos)

### Frontend
- **Svelte 5** (`$state`, `$derived`, `$effect` con Runes)
- **TypeScript**
- **Vite `8`**
- **Pixi.js `8`** (Motor de renderizado WebGL/WebGPU 2D y proyección 2.5D/3D)
- **Web Audio API** (Motor procedural offline para música ambiental y efectos de sonido)

---

## Estructura del Proyecto

```text
tablero DnD/
├── client/                 # Frontend Svelte 5 + TypeScript + Pixi.js
│   ├── src/
│   │   ├── board/          # Lienzo táctico VttBoard.svelte
│   │   ├── components/     # Hub, Barra Táctica, Creador PJ, Hoja 5e, Bestiario, Compendio, Jukebox, etc.
│   │   └── lib/            # Reglas 5e (dnd5e.ts), importador PDF, convertidor 5e.tools, audio, WS
│   └── package.json
├── server/                 # Backend Rust (Axum + WebSockets + SQLite)
│   ├── src/
│   │   ├── main.rs         # Arranque del servidor y rutas HTTP/WS
│   │   ├── ws.rs           # Sincronización en tiempo real y endpoints de manuales
│   │   ├── db.rs           # Persistencia SQLite y migración incremental SRD
│   │   ├── bestiary.rs     # Criaturas SRD 5.1 precargadas
│   │   ├── compendium.rs   # Conjuros, objetos, condiciones y reglas SRD 5.1
│   │   ├── dice.rs         # Evaluador de dados y pruebas unitarias
│   │   ├── protocol.rs     # Tipos de mensajes Cliente/Servidor
│   │   └── state.rs        # Estado concurrente de salas
│   └── Cargo.toml
├── .gitignore
└── README.md
```

---

## Requisitos Previos

- **Node.js** `20+` y **npm** (para compilar el frontend)
- **Rust y Cargo** (`rustup` / `rustc` estable con soporte Edition 2024, para compilar el servidor)
- **Git** (para clonar el repositorio)

---

## Paso a Paso: Instalación y Compilación

### 1. Clonar el repositorio

```bash
git clone https://github.com/LeandroNallibAsis/Tablero-DnD-Free-beta.git
cd Tablero-DnD-Free-beta
```

### 2. Instalar dependencias y compilar el cliente (Frontend)

```bash
cd client
npm install
npm run check
npm run build
cd ..
```

Esto genera los archivos optimizados en `client/dist/`, los cuales serán servidos automáticamente por el backend en Rust.

### 3. Ejecutar pruebas y compilar el servidor (Backend)

```bash
cd server
cargo test
cargo build --release
```

Al finalizar, tendrás el ejecutable listo en `server/target/release/vtt-server` (o `vtt-server.exe` en Windows).

---

## Cómo Probar el Proyecto

### Opción A: Modo Producción (Recomendado)

Ejecuta el servidor compilado desde la carpeta `server/` (para que encuentre `../client/dist` o cree `vtt.db` allí):

```bash
# En Windows (PowerShell):
cd server
.\target\release\vtt-server.exe

# En Linux / macOS:
cd server
./target/release/vtt-server
```

Luego abre tu navegador en:
**[http://localhost:3000](http://localhost:3000)**

### Opción B: Modo Desarrollo (Hot Reload)

1. **Terminal 1 — Backend Rust:**
   ```bash
   cd server
   cargo run
   ```
2. **Terminal 2 — Frontend Vite:**
   ```bash
   cd client
   npm run dev
   ```
3. Abre la URL que muestra Vite (por defecto **[http://localhost:5173](http://localhost:5173)**).

### Guía rápida de prueba multijugador (DM + Jugador)

1. En el **Centro de Campaña**, introduce tu nombre, deja o elige un ID de sala (ej. `mesa-1`), marca **"Conectar en modo Director de Juego (DM)"** y pulsa **🎲 Entrar al Tablero Virtual**.
2. Abre una **segunda ventana en modo incógnito** en la misma URL, entra con otro nombre a `mesa-1` sin marcar DM, y verifica la sincronización en tiempo real de:
   - Movimiento de tokens, niebla de guerra, puertas y visión.
   - Tiradas de dados, macros y mensajes en chat (o enviar entradas del Compendio al chat).
   - Creación de personajes con `✨ Crear PJ` o importando una ficha PDF de Nivel20 (`🐉 Ficha Fus'roh'dha` como prueba rápida).
   - Audio ambiental y efectos de sonido en `🎵 Audio`.
   - Vista `🧊 3D` y documentación completa dentro del botón **`? Guía`**.
