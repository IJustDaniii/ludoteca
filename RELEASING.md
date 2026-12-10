# Publicar una versión

Versionado semántico y commits convencionales (`feat:`, `fix:`, `perf:`, `chore:`...).

```powershell
npm run release -- patch      # o minor, major, o una versión concreta como 0.2.0
```

El comando: comprueba que no hay cambios pendientes y que estás en `main`; sube la versión en `package.json`, `src-tauri/Cargo.toml` y `src-tauri/tauri.conf.json`; añade la sección a `CHANGELOG.md` desde los commits; hace commit, crea la etiqueta `vX.Y.Z` y la sube. Pide confirmación (`--yes` la omite).

Al subirse la etiqueta, `.github/workflows/release.yml` compila el instalador NSIS, firma los artefactos del updater y sube `latest.json` a una release en borrador; cuando todo está subido, la publica con las notas del changelog. Las apps instaladas leen `releases/latest/download/latest.json`.

## Clave de firma del updater

- Clave pública: en `tauri.conf.json` (`plugins.updater.pubkey`).
- Clave privada y contraseña: secretos del repo `TAURI_SIGNING_PRIVATE_KEY` y `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, y una copia fuera del repo en `Documentos\Claves\Ludoteca`.
- **Si se pierde la privada, las apps ya instaladas no podrán actualizarse**: habría que reinstalar a mano. Guarda otra copia en un gestor de contraseñas o un USB.

## SmartScreen

El instalador no lleva firma de código, así que Windows avisa la primera vez. Opciones para firmarlo más adelante: SignPath Foundation (gratis para código abierto, hay que solicitarlo) o un certificado de Certum. Azure Artifact Signing no admite particulares de la UE.
