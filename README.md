# Ludoteca

Biblioteca unificada de videojuegos para Windows 10/11: reúne tus juegos de Steam, Epic Games Store y los que tienes en el PC, con portada, descripción, tiempo de juego y logros. Ligera, funciona sin conexión y se actualiza sola.

> **Estado:** versión de desarrollo hacia la 1.0. Steam, Epic, juegos locales, rastreador de tiempo, portadas, estadísticas y copias de seguridad están implementados; las integraciones con cuentas reales (Steam, Epic, SteamGridDB, IGDB) están probadas con respuestas simuladas y **pendientes de validar con tu cuenta** (ver [Qué falta por validar](#qué-falta-por-validar)).

![Inicio](docs/screenshots/inicio.png)

| Biblioteca | Ficha de juego |
|---|---|
| ![Biblioteca](docs/screenshots/biblioteca.png) | ![Ficha](docs/screenshots/ficha.png) |
| ![Logros](docs/screenshots/logros.png) | ![Estadísticas](docs/screenshots/estadisticas.png) |
| ![Sesiones](docs/screenshots/sesiones.png) | ![Ajustes](docs/screenshots/ajustes.png) |

Las capturas usan los datos de ejemplo del modo demo (`?games=N`, solo en desarrollo).

## Qué hace

- **Un juego, varias fuentes.** Si tienes el mismo juego en Steam y como `.exe` local, se ve una sola vez. Puedes unir duplicados desde Ajustes.
- **Juegos locales.** Añade un `.exe` a mano o busca en el PC (Descargas, carpetas de instalación, Menú Inicio y programas instalados). Nada se importa sin que lo revises.
- **Asociación con Steam.** Cada juego local se empareja con su ficha de Steam (nombre normalizado y puntuado). Si la coincidencia es clara se asocia solo; si no, eliges entre candidatas con portada. Con la asociación llegan portada, fondo, logo, datos y la lista de logros.
- **Tiempo de juego.** Lo mide Ludoteca al lanzar un juego local (sin sondeo con la app inactiva) y lo suma a las horas de Steam sin contarlo dos veces.
- **Steam.** Biblioteca y horas por la Web API con tu propia clave, instalados por los manifiestos de Steam, logros con rareza. Conexión por navegador (OpenID): nunca se pide tu contraseña.
- **Epic (opcional).** Mediante la herramienta de código abierto [legendary](https://github.com/derrod/legendary) (GPL-3.0) 0.21.1, descargada con huella SHA-256 verificada. Aislada y desactivable.
- **Portadas bajo demanda.** Solo se descargan las que se ven, en WebP ~300×450, con caché de 500 MB (configurable) y borrado de lo menos usado. Tus propias imágenes (máx. 1200 px) nunca cuentan para el límite ni se borran.
- **SteamGridDB e IGDB (opcionales).** Portadas alternativas y datos de respaldo, siempre con tu confirmación.
- **Estadísticas.** Horas por plataforma, género, semana y mes; juegos sin jugar; logros más raros y casi completados.
- **Copias.** Exporta e importa datos e imágenes propias.

## Instalación

1. Descarga `Ludoteca_x.y.z_x64-setup.exe` de la [última release](https://github.com/IJustDaniii/ludoteca/releases/latest).
2. Ejecútalo: se instala solo para tu usuario, sin permisos de administrador.
3. Windows SmartScreen avisará porque el instalador no está firmado con certificado de código: pulsa **Más información → Ejecutar de todas formas**.

Desde entonces la app se actualiza sola: comprueba al arrancar y cada 12 horas, descarga en segundo plano y la instala al cerrarla o al pulsar **Reiniciar**.

## Conectar tus cuentas

Todo está en **Ajustes → Cuentas y claves**. Las claves se guardan en el Administrador de credenciales de Windows, nunca en archivos ni en el repositorio.

1. **Steam:** crea una clave en <https://steamcommunity.com/dev/apikey>, pégala, pulsa *Conectar con Steam* (se abre el navegador) y *Sincronizar biblioteca*. Tu perfil debe tener **«Detalles del juego» en público**.
2. **Epic:** activa la integración, descarga legendary, abre el inicio de sesión de Epic en el navegador y pega el código que te muestra.
3. **SteamGridDB / IGDB:** opcionales; pega tu clave (SteamGridDB) o Client ID y Secret (IGDB).

## Rendimiento

Objetivos del proyecto: arranque < 1,5 s con 1.000 juegos, < 150 MB de RAM en reposo (WebView2 incluido) y CPU ≈ 0 % en reposo.

Medido en esta máquina (Windows 11), con una biblioteca generada de 1.000 juegos:

| Qué | Resultado |
|---|---|
| Leer 1.000 juegos de SQLite (compilación de depuración) | 16 ms |
| Interfaz con 1.000 juegos: primera pintada (Edge sin ventana, versión compilada) | ~315 ms |
| Nodos del DOM con 1.000 juegos (rejilla virtualizada) | 654 |
| Memoria JS con 1.000 juegos | 8 MB |
| Desplazamiento (40 fotogramas) | 650 ms → 16 ms/fotograma |
| Tamaño del paquete de la interfaz | 380 kB (113 kB comprimido) |

La RAM total (proceso + WebView2) y la CPU en reposo **no se han medido todavía** con la app nativa abierta: se mide con `scripts/measure.ps1` (ver [Qué falta por validar](#qué-falta-por-validar)). Para repetir la medición de la interfaz: `npm run build`, `node node_modules/vite/bin/vite.js preview --port 4173` y `node scripts/shots.mjs`.

## Desarrollo

Requisitos: Node 22+, Rust estable, Build Tools de Visual Studio (C++) y WebView2.

```powershell
npm install
npm run tauri -- dev     # app en modo desarrollo
npm run lint; npm test; npm run test:rust
```

Variables útiles para pruebas (nunca con tus datos reales): `LUDOTECA_DATA_DIR` usa otra carpeta de datos y, junto a `LUDOTECA_SEED=1000`, la rellena con una biblioteca de prueba.

Publicar una versión: ver [RELEASING.md](RELEASING.md). Decisiones de diseño y reglas del proyecto: [CLAUDE.md](CLAUDE.md).

### Cambiar la paleta

Toda la paleta está en un solo sitio: las variables CSS de `:root` (tema oscuro) y `:root[data-theme="light"]` (claro) al principio de `src/styles.css`.

## Qué falta por validar

Esto necesita tu cuenta o tu equipo y no se puede probar con respuestas simuladas:

- Steam con tu biblioteca real (clave, OpenID, `GetOwnedGames`, logros).
- Epic: el formato exacto de `legendary list --json`, `list-installed --json` y `achievements --json` se lee con tolerancia, pero no se ha comprobado con una cuenta real.
- SteamGridDB e IGDB con tus claves.
- Medición de RAM y CPU en reposo con la app nativa (`scripts/measure.ps1`).
- Prueba de aceptación: un juego real de Descargas, importado, lanzado y cronometrado.
- Actualización automática con una instalación real.

## Privacidad

Sin telemetría. Las claves de API se guardan en el Administrador de credenciales de Windows, nunca en archivos. El token de Epic se cifra con DPAPI. Tus datos viven en la carpeta de datos de usuario (`%APPDATA%`), separada de la instalación. **Ajustes → Actividad de red** muestra cada petición que hace la app: con todo al día, abrirla no descarga nada.

## Licencia

[MIT](LICENSE). Ludoteca usa [legendary](https://github.com/derrod/legendary) (GPL-3.0) como herramienta externa, descargada al conectar Epic; no se distribuye dentro del instalador.
