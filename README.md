# Ludoteca

Biblioteca unificada de videojuegos para Windows 10/11: reúne tus juegos de Steam, Epic Games Store y los que tienes en el PC, con portada, descripción, tiempo de juego y logros. Ligera, funciona sin conexión y se actualiza sola.

> **Estado:** en desarrollo. La interfaz ya está completa pero con **datos de ejemplo**; la conexión con Steam, Epic y los juegos locales llega en los próximos hitos.

![Inicio](docs/screenshots/inicio.png)

| Biblioteca | Ficha de juego |
|---|---|
| ![Biblioteca](docs/screenshots/biblioteca.png) | ![Ficha](docs/screenshots/ficha.png) |
| ![Logros](docs/screenshots/logros.png) | ![Estadísticas](docs/screenshots/estadisticas.png) |

## Instalación

1. Descarga `Ludoteca_x.y.z_x64-setup.exe` de la [última release](https://github.com/IJustDaniii/ludoteca/releases/latest).
2. Ejecútalo: se instala solo para tu usuario, sin permisos de administrador.
3. Windows SmartScreen avisará porque el instalador no está firmado con certificado de código: pulsa **Más información → Ejecutar de todas formas**.

Desde entonces la app se actualiza sola: comprueba al arrancar y cada 12 horas, descarga en segundo plano y la instala al cerrarla o al pulsar **Reiniciar**.

## Desarrollo

Requisitos: Node 22+, Rust estable, Build Tools de Visual Studio (C++) y WebView2.

```powershell
npm install
npm run tauri -- dev     # app en modo desarrollo
npm run lint; npm test; npm run test:rust
```

Publicar una versión: ver [RELEASING.md](RELEASING.md). Decisiones de diseño y reglas del proyecto: [CLAUDE.md](CLAUDE.md).

## Privacidad

Sin telemetría. Las claves de API se guardarán en el almacén de credenciales de Windows, nunca en archivos. Tus datos viven en la carpeta de datos de usuario, separada de la instalación.

## Licencia

[MIT](LICENSE)
