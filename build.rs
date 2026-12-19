// Inserta en winspot.exe la información de versión que muestra Windows en
// Propiedades → Detalles (producto, autor, versión, descripción).
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "WinSpot")
            .set(
                "FileDescription",
                "WinSpot - lanzador estilo Spotlight para Windows",
            )
            .set("CompanyName", "kattae23")
            .set(
                "LegalCopyright",
                "Copyright (c) 2026 kattae23 - Licencia MIT",
            )
            .set("OriginalFilename", "winspot.exe")
            .set("InternalName", "winspot");
        if let Err(e) = res.compile() {
            println!("cargo:warning=No se pudo insertar la información de versión: {e}");
        }
    }
}
