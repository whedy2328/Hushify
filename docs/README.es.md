<p align="center">
  <img src="../assets/hushify.svg" width="112" alt="Hushify logo">
</p>

# Hushify · v1.0.0

[English](../README.md) · Español

Utilidad nativa y ligera para Windows escrita en Rust que pausa Spotify automáticamente cuando otra aplicación reproduce audio y lo reanuda cuando hay silencio. Interfaz compacta, filtros, bandeja, idiomas y EcoQoS. Sin cuentas, telemetría ni entornos de ejecución adicionales.

> [!NOTE]
> **Proyecto creado con vibe coding e IA.** Hushify fue concebido, dirigido y probado por [whedy2328](https://github.com/whedy2328), y desarrollado con la ayuda de **ChatGPT**.

## Descargar

[Hushify v1.0.0 para Windows x64](https://github.com/whedy2328/Hushify/releases/latest) (Windows 10/11)

Descarga `hushify.exe` en una carpeta con permisos de escritura y ejecútalo. Para actualizar, cierra la versión anterior desde la bandeja y reemplaza el ejecutable. Se conservan los ajustes. El ejecutable no está firmado.

El icono y las traducciones están integrados en el EXE. Los archivos de configuración se crean al guardar las preferencias.

## Uso

- **Pausa automática:** Hushify pausa Spotify automáticamente, ignora los sonidos del sistema Windows y reanuda solo su propia pausa; Spotify gestiona las transiciones.
- **Inicio:** Hushify puede iniciarse oculto. La reproducción automática espera Spotify sin límite, incluso si se abre manualmente más tarde; Hushify no inicia Spotify por sí mismo.
- **Filtros:** nombres EXE separados por comas. Las exclusiones tienen prioridad; una lista de permitidos vacía admite las demás apps. Los ejemplos grises no son reglas.
- **Elegir aplicaciones:** pulsa `+` junto a un filtro para buscar ejecutables en ejecución y añadir varias apps. Puedes escribir nombres manualmente; Aplicar guarda la selección.
- **Restablecer ajustes:** restaura los valores predeterminados tras la confirmación, incluidos filtros e inicio, conservando el idioma y los registros existentes.
- **Interrupciones frecuentes:** Cuatro pausas rápidas de la misma aplicación abren de inmediato un diálogo en primer plano. La ventana de detección se adapta a las demoras. La app se ignora temporalmente mientras decides; no se añade una exclusión permanente sin permiso.
- **Idioma:** se detecta el idioma de Windows al iniciar por primera vez, con inglés como alternativa. Ambas ventanas ofrecen 14 idiomas y guardan la elección.
- **Salir:** Desde la ventana o bandeja. Si Cerrar a la bandeja está activado, X oculta la ventana; de lo contrario, sale de Hushify.
- **Tema:** la interfaz y el menú de idiomas siguen automáticamente el modo claro u oscuro de las aplicaciones de Windows.
- **Actualizaciones:** comprueba GitHub una vez al iniciar o manualmente y notifica nuevas versiones mediante Windows. Las actualizaciones automáticas están desactivadas por defecto; al activarlas se verifica el EXE con SHA-256 y se instala al minimizar u ocultar la ventana.

En Ajustes avanzados configura la sensibilidad, duración mínima del sonido, espera de silencio y filtros. Valores predeterminados: 0 %, 0 ms de sonido mínimo y 0 ms de silencio; muestreo de 50 ms. La respuesta depende de Windows y Spotify. EcoQoS y prioridad baja; `hushify.exe --normal-priority` para diagnosticar latencia. Requiere Spotify de escritorio local con sesión multimedia Windows. No admite Spotify web ni Spotify Connect remoto. El audio no se graba, transmite ni modifica.

El registro de diagnóstico está desactivado por defecto. Actívalo en los ajustes avanzados para registrar localmente nombres EXE, ajustes, picos de audio y eventos multimedia a un intervalo objetivo de 20 ms. Dos archivos de hasta 8 MiB: Hushify.log y Hushify.previous.log. Revisa el registro antes de adjuntarlo voluntariamente a un issue. No registra audio, títulos, URLs ni rutas completas.

## Compilar

Rust estable en Windows: `cargo test --locked` y `cargo build --locked --release`. [Catálogo de traducciones](../locales/catalog.txt).

## Licencia y privacidad

[Licencia MIT](../LICENSE) · [Privacidad](../PRIVACY.md)
