# 🚀 Cómo publicar una versión nueva

Cada vez que hagas un cambio y quieras que les llegue a todos (incluido tu PC):

```powershell
# 1. Sube la versión en Cargo.toml, por ejemplo 0.1.0 -> 0.2.0
# 2. Comprueba que todo va bien
cargo fmt
cargo test
cargo build --release

# 3. Commit + tag + push
git commit -am "v0.2.0: lo que cambiaste"
git tag v0.2.0
git push --follow-tags
```

GitHub Actions (`.github/workflows/release.yml`) hace el resto:

1. Comprueba que el tag (`v0.2.0`) coincide con la versión de `Cargo.toml`.
2. Ejecuta los tests y compila en modo release.
3. Publica la release con `winspot-x64.exe`, su `.sha256` e `install.ps1`.

Las instalaciones existentes detectan la versión nueva al arrancar y muestran
**⬆ Actualizar WinSpot a v0.2.0**. Con Enter se descarga e instala sola.

## Reglas

- Versiones con [SemVer](https://semver.org/lang/es/): `MAYOR.MENOR.PARCHE`.
  WinSpot compara números, así que `0.1.10` es más nueva que `0.1.9`.
- El tag siempre lleva `v` delante: `v0.2.0`.
- No cambies el nombre del archivo `winspot-x64.exe` ni la ruta de `install.ps1`
  en `main`: el actualizador de las versiones ya instaladas depende de ellos.
- Si algo sale mal, borra la release y el tag en GitHub, corrige y vuelve a taggear.

## Probar el instalador sin publicar

```powershell
cargo build --release
powershell -ExecutionPolicy Bypass -File install.ps1 -LocalExe .\target\release\winspot.exe
```
