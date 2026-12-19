<div align="center">

# 🔍 WinSpot

**El lanzador estilo Spotlight que le faltaba a Windows.**
Pulsa <kbd>Win</kbd> + <kbd>Espacio</kbd>, escribe y listo: apps, archivos, cálculos y el dólar del día.

[![Release](https://img.shields.io/github/v/release/kattae23/winspot?style=for-the-badge&color=0a64dc&label=versi%C3%B3n)](https://github.com/kattae23/winspot/releases/latest)
[![Descargas](https://img.shields.io/github/downloads/kattae23/winspot/total?style=for-the-badge&color=2ea043)](https://github.com/kattae23/winspot/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/kattae23/winspot/release.yml?style=for-the-badge&label=build)](https://github.com/kattae23/winspot/actions)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?style=for-the-badge&logo=windows&logoColor=white)
![Rust](https://img.shields.io/badge/hecho%20con-Rust-CE422B?style=for-the-badge&logo=rust&logoColor=white)
[![Licencia](https://img.shields.io/badge/licencia-MIT-yellow?style=for-the-badge)](LICENSE)

<img src="docs/divisas.png" alt="WinSpot convirtiendo 450 dólares BCV a bolívares" width="680">

Creado por **[Alfonzo Hernandez (@kattae23)](https://github.com/kattae23)** 🇻🇪

</div>

---

## ✨ Qué hace

| | Función | Ejemplo |
|---|---|---|
| 🚀 | **Abre apps** del menú Inicio, el Escritorio y la Microsoft Store | `chrome`, `calcu`, `spotify` |
| 📄 | **Encuentra archivos y carpetas** en Escritorio, Documentos, Descargas, Imágenes, Música y Vídeos | `factura 2026` |
| 🖩 | **Calculadora** con `+ - * / % ^`, paréntesis, `sqrt`, `sin`, `cos`, `log`, `pi`… | `2*(3+4)^2` → `98` |
| 💵 | **Dólar BCV, USDT y euro** en vivo, con la conversión inversa, el cruce y la brecha cambiaria | `bcv 100`, `50 usdt`, `bs 10000`, `euro 20` |
| ⚙ | **Atajos de Windows**: Wi-Fi, Bluetooth, Sonido, Windows Update, Papelera… | `wifi`, `bluetooth` |
| 🌐 | **Abre webs** directamente o busca en Google | `github.com`, `receta de arepas` |
| 🧠 | **Aprende de ti**: lo que más abres sube en los resultados | — |
| 🖥️ | **Multi-monitor**: se abre en la pantalla donde tienes el cursor | — |
| ⬆ | **Se actualiza solo** desde GitHub Releases | escribe `actualizar` |

<div align="center">
<img src="docs/calculadora.png" alt="Calculadora" width="49%">
<img src="docs/bolivares.png" alt="Bolívares a dólares" width="49%">
</div>

## 📦 Instalación

Abre **PowerShell** y pega esto:

```powershell
irm https://raw.githubusercontent.com/kattae23/winspot/main/install.ps1 | iex
```

Eso es todo. El instalador:

- descarga la última versión desde [Releases](https://github.com/kattae23/winspot/releases/latest) y **verifica su SHA-256**;
- la instala en `%LOCALAPPDATA%\Programs\WinSpot` (**sin permisos de administrador**);
- crea el acceso directo en el menú Inicio;
- la registra en *Configuración → Aplicaciones instaladas*, desde donde la puedes desinstalar.

> [!TIP]
> El **inicio con Windows viene apagado**. Actívalo desde ⚙ **Ajustes** dentro de WinSpot.

<details>
<summary><b>Otras formas de instalar</b></summary>

**Descarga manual:** baja `winspot-x64.exe` de la [última release](https://github.com/kattae23/winspot/releases/latest) y ejecútalo desde donde quieras. Es un único `.exe` portable.

**Con opciones** (descargando el script primero):

```powershell
# Activar el inicio con Windows desde el principio
powershell -ExecutionPolicy Bypass -File install.ps1 -Startup

# Instalar una versión concreta
powershell -ExecutionPolicy Bypass -File install.ps1 -Version 0.1.0
```

**Desde el código fuente:**

```powershell
git clone https://github.com/kattae23/winspot
cd winspot
cargo build --release
powershell -ExecutionPolicy Bypass -File install.ps1 -LocalExe .\target\release\winspot.exe
```

</details>

## ⌨️ Uso

| Tecla | Acción |
|---|---|
| <kbd>Win</kbd> + <kbd>Espacio</kbd> | Mostrar / ocultar WinSpot |
| <kbd>Alt</kbd> + <kbd>Espacio</kbd> | Atajo de respaldo (o <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Espacio</kbd> si está ocupado) |
| <kbd>↑</kbd> <kbd>↓</kbd> | Moverse entre resultados |
| <kbd>Enter</kbd> | Abrir, o copiar el resultado de un cálculo o conversión |
| <kbd>Ctrl</kbd> + <kbd>Enter</kbd> | Mostrar el archivo en el Explorador |
| <kbd>Esc</kbd> | Borrar la búsqueda / ocultar |

**Comandos:** `ajustes` · `actualizar` · `reindexar` · `salir`

### 💱 Conversor de divisas

Las tasas vienen de [ve.dolarapi.com](https://ve.dolarapi.com) y se refrescan cada 15 minutos.

| Escribes | Obtienes |
|---|---|
| `bcv` / `dolar` / `usd` | Tasa BCV de 1 dólar |
| `bcv 100` o `100 bcv` | 100 USD en Bs, Bs → USD, el equivalente en USDT y la diferencia |
| `usdt 50` / `paralelo 50` / `binance 50` | Lo mismo con la tasa paralela |
| `euro 20` | Euros a Bs con la tasa BCV |
| `bs 10000` / `bolivares 1.234,56` | Bs a USD (BCV y USDT) y la diferencia |
| `usdt 10*3` | También acepta operaciones como monto |

Los montos aceptan formato venezolano (`1.234,56`). Al pulsar <kbd>Enter</kbd> se copia el número listo para pegar.

## ⚙️ Ajustes

Ábrelos con el ⚙ de la barra de búsqueda o escribiendo `ajustes`.

<div align="center">
<img src="docs/ajustes.png" alt="Panel de ajustes de WinSpot" width="680">
</div>

| Opción | Por defecto |
|---|---|
| Iniciar con Windows | ❌ |
| Abrir con Win+Espacio (si no, Alt+Espacio) | ✅ |
| Buscar en mis archivos | ✅ |
| Conversor de bolívares | ✅ |
| Buscar actualizaciones al iniciar | ✅ |

Se guardan en `%APPDATA%\WinSpot\config.json`.

## 🔄 Actualizaciones

WinSpot revisa GitHub Releases al arrancar. Cuando hay una versión nueva, aparece **⬆ Actualizar WinSpot a vX.Y.Z** al abrirlo. Pulsa <kbd>Enter</kbd> y el instalador reemplaza el exe y lo vuelve a abrir. También puedes escribir `actualizar` o volver a ejecutar el comando de instalación.

## 🗑️ Desinstalar

*Configuración → Aplicaciones → Aplicaciones instaladas → WinSpot → Desinstalar*, o:

```powershell
& "$env:LOCALAPPDATA\Programs\WinSpot\install.ps1" -Uninstall
```

## 🛡️ ¿El antivirus avisa?

WinSpot es nuevo y todavía no tiene firma digital. Además usa un *hook* de teclado de bajo nivel para capturar <kbd>Win</kbd>+<kbd>Espacio</kbd>, porque Windows reserva esa combinación. Es la misma técnica que usa [PowerToys](https://github.com/microsoft/PowerToys) y solo reacciona a esa combinación: no registra ni envía nada de lo que escribes. El código está aquí para que lo revises.

Para reducir falsos positivos: el instalador no activa el inicio automático, la app no lanza procesos ocultos y el exe lleva sus metadatos de versión. Si aun así Defender lo marca, [repórtalo como falso positivo](https://www.microsoft.com/wdsi/filesubmission) o abre un [issue](https://github.com/kattae23/winspot/issues).

## 🔒 Privacidad

- Todo se indexa **en tu PC**; nada sale de ella.
- Las únicas conexiones son a `ve.dolarapi.com` (tasas, desactivable) y a `api.github.com` (actualizaciones, desactivable).
- El historial de uso se guarda en `%APPDATA%\WinSpot\history.tsv`.

## 🛠️ Desarrollo

Requisitos: [Rust](https://rustup.rs) estable y Windows 10/11.

```powershell
cargo run                       # modo debug (con consola)
cargo test                      # tests
cargo test -- --ignored         # incluye la prueba contra la API real de tasas
cargo run -- --query "bcv 100"  # arranca con una búsqueda y no se oculta (útil para capturas)
cargo run -- --settings         # arranca directamente en los ajustes
```

- 📐 [Arquitectura del proyecto](docs/ARQUITECTURA.md)
- 🚀 [Cómo publicar una versión nueva](docs/PUBLICAR.md)

## 🤝 Contribuir

¡Los PRs son bienvenidos! Abre un [issue](https://github.com/kattae23/winspot/issues) para ideas o bugs, haz un fork, crea tu rama y manda tu PR con `cargo fmt` y `cargo test` pasando.

## 📄 Licencia

[MIT](LICENSE) © 2026 **Alfonzo Hernandez ([@kattae23](https://github.com/kattae23))**

<div align="center">
<sub>Hecho con ❤️ y Rust en Venezuela. Si te sirve, deja una ⭐</sub>
</div>
