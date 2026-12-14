# Ludoteca: guía para sesiones de Claude

App de escritorio (Windows 10/11) que unifica la biblioteca de juegos de Steam, Epic y locales. Repo público `IJustDaniii/ludoteca`, licencia MIT, **solo Windows**. Idioma de la interfaz y la documentación: español (i18n preparado para inglés).

## Stack y comandos
- Tauri 2 (Rust) + React + TypeScript + Vite. SQLite local, secretos con `keyring`, rejilla con `@tanstack/react-virtual`.
- `npm run tauri -- dev` desarrollo · `npm run lint` · `npm test` · `npm run test:rust` · `npx tsc --noEmit`
- `npm run release -- patch|minor|major` publica (ver RELEASING.md).
- En esta máquina `npx` y `npm create` fallan (error de `node` entre comillas): ejecutar binarios con `node node_modules/<paquete>/...` o `npm run`.

## Reglas obligatorias
- **Primero offline**: la app funciona con lo guardado; la red solo para sincronizar. Sin bucles de sondeo con la app inactiva.
- Sincronización incremental (máx. cada 6 h al abrir, configurable, más botón manual). Metadatos: 30 días. Logros: al abrir la ficha, máx. cada 24 h. Imágenes perezosas, WebP ~300x450, sin originales. Caché con presupuesto (500 MB) y LRU; las imágenes subidas por el usuario (máx. 1200 px) nunca cuentan ni se borran.
- Objetivos: arranque < 1,5 s con 1.000 juegos, < 150 MB RAM en reposo (WebView2 incluido), CPU ~0 %.
- Datos del usuario en la carpeta de datos, nunca en la de instalación. Migraciones solo hacia delante con copia previa.
- Ediciones del usuario en tabla aparte: la sincronización no las pisa.
- Secretos solo en el almacén de credenciales; nunca en repo, logs ni workflows. Sin telemetría. Nunca pedir contraseñas de Steam/Epic.
- Tauri con permisos mínimos, CSP estricta, rutas validadas; solo se ejecutan los juegos que el usuario registró.
- Sin acciones irreversibles (borrar repos, releases estables, force push) sin avisar. Commits convencionales.

## Decisiones técnicas (verificadas en dic. 2026)
- Updater: `tauri-plugin-updater` 2.x, NSIS `currentUser`, `createUpdaterArtifacts: true`, endpoint `releases/latest/download/latest.json`. `install()` termina el proceso en Windows; `restart_after_install(false)` para instalar al cerrar. La release debe estar publicada (no borrador).
- Steam: portadas con rutas fijas dan 404 en juegos nuevos; usar `IStoreBrowseService/GetItems/v1` (público) para las rutas con hash. `GetOwnedGames` con clave del usuario; `rtime_last_played` solo llega para el dueño de la clave. Logros: `GetPlayerAchievements`, esquema/rareza con `IPlayerService/GetGameAchievements/v1` (público). `appdetails` ~200 peticiones/5 min.
- Steam (hito 5): `ISteamApps/GetAppList/v2` ya no existe (404); el catálogo para emparejar usa `IStoreService/GetAppList/v1` con la clave del usuario y se guarda en `steam_apps`. Toda la red sale por `net.rs` (ritmo por servidor + tabla `request_log`, sin claves en el registro). Conexión por OpenID con redirección a 127.0.0.1 y `check_authentication`. Claves solo en `secrets.rs` (keyring). Los comandos de Steam usan su propia conexión SQLite (WAL) para no bloquear la interfaz. `LUDOTECA_DATA_DIR` cambia la carpeta de datos (pruebas).
- Epic: `legendary` 0.21.1 (GPL-3.0) descargado al conectar, SHA-256 verificado, `LEGENDARY_CONFIG_PATH` propio, token cifrado con DPAPI. Da biblioteca y logros (`legendary achievements`), no tiempo de juego. Usa servicios internos de Epic: aislado y desactivable.
- Epic (hito 6): integración opcional (`epicEnabled`), `legendary` en `data/legendary/`, descarga con SHA-256 verificado, token de `user.json` cifrado con DPAPI en `token.bin` y en claro solo mientras corre un comando. Login: página `legendary.gl/epiclogin` en el navegador y el usuario pega el código (`auth --code`). Formatos de `list --json`, `list-installed --json` y `achievements --json` leídos con tolerancia; SIN verificar contra una cuenta real (pendiente del usuario).
- SteamGridDB (clave del usuario) e IGDB (Twitch, 4 req/s, no comercial) para portadas/metadatos; siempre con confirmación del usuario.
- Imágenes (hito 7): `imgcache.rs` baja solo lo que se va a ver (`image_get`, cola de 3 en la UI), lo reduce (portada 300x450, fondo 960x540, logo 480x240) a WebP lossless en `imgcache/`, presupuesto `cacheMb` (500 por defecto) con LRU por `last_used`; solo hosts permitidos (steamstatic, steamgriddb, epicgames, igdb) por https. Las imágenes del usuario están en `userimages/` y no cuentan. Elección del usuario en `remote_images(source='user')`, que la sincronización no pisa. SteamGridDB/IGDB solo ofrecen opciones; aplicarlas lo decide el usuario (IGDB se guarda como edición). Sincronización al abrir solo si pasó `syncHours` (6 h); registro en `request_log`.
- Firma del updater: clave privada fuera del repo (`Documentos\Claves\Ludoteca`) y en secretos del repo.

- Precarga (`preload.rs`): al abrir guarda lo que falte de todos los juegos (logros con icono color/gris, amigos, iconos, portadas, fondos, logos) y solo la primera vez muestra pantalla de carga. Las imágenes salen primero de `Steam/appcache/librarycache` (sin red). Con todo al día, cero peticiones; los logros solo se repiden si el juego se ha jugado (o al abrir la ficha, máx. 24 h).
- La interfaz no tiene botones que abran el navegador salvo el inicio de sesión de Steam/Epic. Plugin window-state sin `DECORATIONS` (si no, restaura la barra de Windows).

- Añadir juego (`catalog.rs` + `AddGame.tsx`): busca en la tienda de Steam y, fuera de Steam, en SteamGridDB con Wikipedia/Wikidata de respaldo (ficha, logo P154, carátula o captura; host `wikimedia.org`). Nada se guarda sin que el usuario elija. Un juego de la cuenta de Steam solo gana el ejecutable; uno de fuera guarda sus imágenes en `remote_images(source='user')`. Sin banner, la ficha lo compone con la carátula.
- SQLite con varias conexiones: las transacciones que escriben usan `db::write_tx` (con `transaction()` fallan con «database is locked» mientras la precarga guarda).

## Hitos
1 plan ✔ · 2 esqueleto+CI+release+updater ✔ · 3 interfaz con datos de ejemplo ✔ · 4 BD, locales, tracker ✔ · 5 Steam ✔ · 6 Epic ✔ · 7 portadas/caché/sync ✔ · 8 estadísticas, pulido, medición ✔ (falta validar con cuentas reales y medir RAM/CPU nativa; ver README).
Cada hito: tests en verde, commit, resumen, y release si toca.
