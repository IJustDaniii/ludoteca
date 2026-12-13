# Changelog

Formato: [Conventional Commits](https://www.conventionalcommits.org/es/) y [SemVer](https://semver.org/lang/es/).

<!-- next -->

## 0.4.0 - 2026-12-13

### Novedades
- **Añadir juego:** escribes el nombre, eliges cuál es y se importan su ficha, portada, banner, logo y lista de logros de Steam. Sirve también para identificar un juego que ya tenías.
- **Juegos de fuera de Steam** (por ejemplo, GTA VI): ficha e imágenes de SteamGridDB (con tu clave) o de Wikipedia y Wikidata. Sin banner propio, la ficha lo compone con la portada.
- El ejecutable se puede elegir al añadir el juego o después, desde su ficha.
- **Tus imágenes:** cambia portada, banner y logo de cualquier juego desde su ficha, con un archivo de tu PC o una imagen de internet.
- La primera vez descarga logros, amigos, iconos, portadas, banners y logos de toda la biblioteca, con pantalla de carga; lo que Steam ya tiene en tu PC se copia sin usar la red.
- Interfaz de biblioteca, ficha y logros al estilo de Steam.

### Correcciones
- Fuera los botones que no funcionaban o que abrían el navegador (noticias, contenido descargable y enlaces).
- Ya no aparece la barra de Windows duplicada sobre la barra de la app.
- Iconos de juegos y logros que no se veían.
- El selector de imágenes ya no se cierra con un error si SteamGridDB no responde.

### A tener en cuenta
- La base de datos se actualiza al abrir (antes se guarda una copia). Después no se puede abrir con una versión anterior de la app.


## 0.3.1 - 2026-12-11

### Novedades
- iconos pequenos, banner mas fiel y descarga de todas las imagenes

### Rendimiento
- perfil release con LTO thin para acortar la compilacion de las releases


## 0.3.0 - 2026-12-11

### Novedades
- estadisticas reales, duplicados, colecciones, medicion y documentacion (hito 8)
- portadas, cache LRU, SteamGridDB, IGDB y sincronizacion incremental (hito 7)
- Epic con legendary aislado y desactivable (hito 6)
- Steam (hito 5)
- base de datos, juegos locales, escáner, rastreador y copias (hito 4)
- rediseño con la estética del cliente de escritorio de Steam


## 0.2.0 - 2026-12-11

### Novedades
- interfaz completa con datos de ejemplo


## 0.1.1 - 2026-12-10

### Novedades
- añadir lema bajo el título para probar la actualización

### Correcciones
- incluir las notas del changelog en latest.json


## 0.1.0 - 2026-12-10

### Novedades
- esqueleto de Ludoteca con actualización automática

### Correcciones
- el script de release no depende de npm para el lockfile
- simplificar condición del cierre para clippy

