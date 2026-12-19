# 📐 Arquitectura de WinSpot

WinSpot es un único ejecutable de Rust con interfaz [egui/eframe](https://github.com/emilk/egui)
(render OpenGL vía `glow`). Vive oculto en segundo plano y aparece con un atajo global.

```
src/
├── main.rs      Interfaz, búsqueda, puntuación de resultados, panel de ajustes
├── platform.rs  Win32: hook Win+Espacio, mostrar/ocultar, multi-monitor, instancia única
├── indexer.rs   Índice de apps (menú Inicio, Escritorio, shell:AppsFolder), ajustes y archivos
├── calc.rs      Calculadora (parser descendente recursivo)
├── rates.rs     Tasas BCV/USDT/EUR (ve.dolarapi.com) y parser de consultas de divisas
├── history.rs   Contador de aperturas para priorizar resultados (history.tsv)
├── config.rs    Ajustes (config.json) e inicio con Windows (clave Run de HKCU)
└── update.rs    Comprobación de versiones en GitHub Releases y lanzamiento del instalador
build.rs         Inserta la información de versión (autor, producto) en el .exe
install.ps1      Instalador / actualizador / desinstalador
```

## Flujo general

1. **Arranque** – `platform::acquire_single_instance` crea el mutex
   `Local\WinSpotSingleInstance`; si ya existe, el proceso sale. Con `--restart`
   espera hasta 5 s a que la instancia anterior lo suelte.
2. **Atajos** – `platform::install_win_space_hook` instala un `WH_KEYBOARD_LL` en su
   propio hilo con bucle de mensajes. Cuando ve Espacio con Win pulsado, se "come" la
   tecla y avisa por un canal. Otro hilo inyecta la tecla virtual `0xE8` (para que al
   soltar Win no se abra el menú Inicio) y alterna la ventana. Si el hook falla o está
   desactivado, `global-hotkey` registra Alt+Espacio o Ctrl+Alt+Espacio.
3. **Mostrar** – `platform::show_window` coloca la ventana con `SetWindowPos`
   centrada en el área de trabajo del monitor bajo el cursor, escalada con
   `GetDpiForMonitor`, y la trae al frente.
4. **Índice** – `indexer::build_index` corre en un hilo aparte al iniciar y cada 10
   minutos (al mostrar la ventana). Las apps UWP salen de recorrer `shell:AppsFolder`
   con `IShellItem`/`IEnumShellItems`, sin PowerShell. Los archivos se limitan a 4
   niveles de profundidad y 30 000 entradas, y se saltan `node_modules`, `target`,
   `AppData`, ocultos, etc.
5. **Búsqueda** (`App::search`), en orden:
   divisas → cálculo → URL/ruta → comandos (`ajustes`, `actualizar`, `reindexar`,
   `salir`) → índice con `SkimMatcherV2` → «Buscar en la web».
   La puntuación suma bonus por coincidencia exacta o de prefijo, por tipo (App >
   Sistema > Carpeta > Archivo) y por historial (+20 por apertura, hasta +200).
   Los archivos exigen coincidencia literal para no meter ruido.
6. **Acciones** – `ShellExecuteW` abre rutas, URLs, `ms-settings:` y
   `shell:AppsFolder\<AUMID>`. Ctrl+Enter abre el Explorador con el archivo
   seleccionado. Los cálculos y las conversiones se copian al portapapeles.

## Concurrencia

El estado compartido usa `Arc<RwLock<…>>` y atómicos. Los hilos de fondo (índice,
tasas, actualizaciones) incrementan `index_version` y llaman a `request_repaint`;
`update()` recalcula los resultados cuando cambia esa versión o la consulta.

## Datos en disco

| Ruta | Contenido |
|---|---|
| `%LOCALAPPDATA%\Programs\WinSpot\` | `winspot.exe` + copia de `install.ps1` |
| `%APPDATA%\WinSpot\config.json` | Ajustes |
| `%APPDATA%\WinSpot\history.tsv` | `veces<TAB>destino` por línea |
| `HKCU\…\CurrentVersion\Run\WinSpot` | Solo si se activa «Iniciar con Windows» |
| `HKCU\…\CurrentVersion\Uninstall\WinSpot` | Entrada de «Aplicaciones instaladas» |

## Actualizaciones

`update::check` consulta `api.github.com/repos/kattae23/winspot/releases/latest` y
compara versiones numéricamente. `update::run_installer` descarga `install.ps1` a
`%TEMP%` y lo ejecuta en una consola visible. El script verifica el SHA-256,
cierra WinSpot, reemplaza el exe y lo vuelve a abrir. Ver [PUBLICAR.md](PUBLICAR.md).
