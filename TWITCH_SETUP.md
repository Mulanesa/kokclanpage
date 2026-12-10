# Integración de streamers de Twitch

El backend Actix consulta la API oficial de Twitch Helix. El Client Secret permanece en el servidor; el navegador consulta el endpoint local `/api/streamers`.

## Configuración

1. Crea una aplicación en [Twitch Developer Console](https://dev.twitch.tv/console/apps).
2. Define `TWITCH_CLIENT_ID` y `TWITCH_CLIENT_SECRET` en `.env`.
3. En `/admin`, configura la categoría, palabras o frases del título y etiquetas que quieres encontrar. Varios términos se separan por comas o saltos de línea; cualquier coincidencia parcial, sin distinguir mayúsculas, en título **o** etiquetas incluye el directo.
4. Reinicia Actix. La página actualiza los resultados cada minuto y el backend mantiene en caché el token y la respuesta.

La sección de directos descubre canales en vivo, no solo los registrados como oficiales. Usa Twitch Helix: resuelve la categoría con Search Categories, consulta Streams y filtra localmente los títulos y etiquetas devueltos por Twitch. Twitch no ofrece filtros de título/etiquetas en ese endpoint, así que se recorren hasta 5 páginas (500 directos, ordenados por audiencia) por actualización. La categoría predeterminada es `Lineage II`; si se deja vacía, se analiza la lista general de Twitch y es más probable que los canales relevantes queden fuera del límite.

`TWITCH_CHANNELS` es opcional y solo sirve para sembrar una vez las cards de streamers oficiales; no limita ni alimenta la búsqueda pública. Sin credenciales de Twitch el endpoint responde `503`; sin términos configurados responde una lista vacía e indica que hay que configurar filtros. Ante un fallo de Twitch responde `502`. En producción, sirve el sitio detrás de HTTPS y configura `SITE_ORIGIN` con su origen público.

Referencias: [Search Categories](https://dev.twitch.tv/docs/api/reference/search/#search-categories) y [Get Streams](https://dev.twitch.tv/docs/api/reference/streams/#get-streams).

