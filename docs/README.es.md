# Hushify · v1.0.0

[English](../README.md) · Español

Utilidad nativa y ligera para Windows escrita en Rust que pausa Spotify automáticamente cuando otra aplicación reproduce audio y lo reanuda cuando hay silencio. Interfaz compacta, filtros, bandeja, idiomas y EcoQoS. Sin cuentas, telemetría ni entornos de ejecución adicionales.

## Descargar

[Hushify v1.0.0 para Windows x64](../dist/Hushify-v1.0.0-Windows-x64.zip) (Windows 10/11)

Extrae el archivo en una carpeta con permisos de escritura y ejecuta `hushify.exe`. Para actualizar, cierra la versión anterior desde la bandeja y reemplaza los archivos. Se conservan los ajustes. El ejecutable no está firmado.

El ZIP solo contiene el ejecutable; el icono y las traducciones están integrados. Los archivos de configuración se crean al guardar las preferencias.

## Uso

- **Pausa automática:** activa y aplica. Hushify reanuda solo su propia pausa; Spotify gestiona las transiciones de audio.
- **Inicio:** Hushify puede iniciarse oculto. La reproducción automática espera Spotify ya abierto; configura por separado el inicio de Spotify.
- **Filtros:** nombres EXE separados por comas. Las exclusiones tienen prioridad; una lista de permitidos vacía admite las demás apps. Los ejemplos grises no son reglas.
- **Interrupciones frecuentes:** tres pausas de una misma app en un segundo abren un diálogo en primer plano. Tú decides si excluirla.
- **Idioma:** se detecta el idioma de Windows al iniciar por primera vez, con inglés como alternativa. Ambas ventanas ofrecen 14 idiomas y guardan la elección.
- **Salir:** desde la ventana o bandeja; ocultar mantiene la monitorización.
- **Tema:** la interfaz y el menú de idiomas siguen automáticamente el modo claro u oscuro de las aplicaciones de Windows.

Umbral fijo de 0,01 %, muestreo cada 50 ms sin esperas adicionales. La respuesta depende de Windows y Spotify. EcoQoS y prioridad baja; `hushify.exe --normal-priority` para diagnosticar latencia. Requiere Spotify de escritorio local con sesión multimedia Windows. No admite Spotify web ni Spotify Connect remoto. El audio no se graba, transmite ni modifica.

## Compilar

Rust estable en Windows: `cargo test --locked` y `cargo build --locked --release`. [Catálogo de traducciones](../locales/catalog.txt).
