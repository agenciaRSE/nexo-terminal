# Avisos de dependencias

`scripts/notices.mjs` lee los archivos de licencia del registro de Cargo y los módulos de la interfaz. Estos textos cubren los paquetes que omiten la licencia de la raíz en su publicación individual.

- `alloc-stdlib.txt` procede del [repositorio de Dropbox](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE), correspondiente a `alloc-stdlib` 0.3.0.
- `webview2-rs.txt` procede de [webview2-rs](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE), correspondiente a `webview2-com` y `webview2-com-sys` 0.39.1.
- `MPL-2.0.txt` contiene el texto de Mozilla Public License 2.0, incluido en `cssparser` 0.38.0. [selectors 0.41.0](https://github.com/servo/stylo/tree/34d25f741765a0bdb894f8271852e633299352d8/selectors) declara la misma licencia.

Cada paquete incluye `LICENCIAS.txt` con las versiones y los enlaces a los archivos fuente publicados.
