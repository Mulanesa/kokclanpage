# King of the Kings

<p align="center">
  <img src="assets/media/kingdom-gate.webp" alt="Las puertas del reino, arte visual de King of the Kings" width="100%">
</p>

<p align="center">
  Landing page comunitaria para un clan de Lineage II, construida con Rust y Actix Web.
  Incluye panel de administración, autenticación de Discord, roster del clan y descubrimiento de directos de Twitch.
</p>

## Contenido

- [Descripción](#descripción)
- [Funciones](#funciones)
- [Tecnologías](#tecnologías)
- [Requisitos](#requisitos)
- [Inicio local](#inicio-local)
- [Variables de entorno](#variables-de-entorno)
- [Discord OAuth y administración](#discord-oauth-y-administración)
- [Roster de Discord](#roster-de-discord)
- [Twitch](#twitch)
- [API pública](#api-pública)
- [Base de datos y despliegue](#base-de-datos-y-despliegue)
- [Pruebas](#pruebas)
- [Solución de problemas](#solución-de-problemas)
- [Estructura del proyecto](#estructura-del-proyecto)
- [Recursos visuales](#recursos-visuales)

## Descripción

King of the Kings es un sitio de presentación y gestión para un clan de Lineage II. El backend sirve la web estática, la API, la autenticación y el panel desde una sola aplicación Actix Web. Los cambios de contenido y configuración se guardan en SQLite.

La página se organiza en pestañas para mantener la navegación compacta:

- **Inicio:** presentación, reino actual, historial y streamers oficiales.
- **El clan:** actividades de asedio, raids y PvP.
- **Miembros:** roster sincronizado con Discord, filtros por rol y medallas con los colores de Discord.
- **Streamers:** directos públicos de Twitch que coinciden con los filtros configurados.
- **Unirme:** información de reclutamiento y enlace a Discord.

La interfaz incluye tema claro/oscuro, diseño adaptable a móviles y animaciones que respetan la preferencia del sistema para reducir movimiento.

## Funciones

### Sitio público

- Contenido de la landing editable desde el panel, sin modificar HTML.
- Ficha del servidor actual y enlace al reino.
- Historial de servidores anteriores; cambiar el nombre del reino archiva el anterior. Reiniciar el historial no elimina el reino actual.
- Cards de streamers oficiales, independientes de la búsqueda automática de directos.
- Búsqueda de directos de Twitch por categoría, términos del título y etiquetas.
- Roster de miembros activos según un rol de Discord. Los miembros con varios roles aparecen una sola vez; el rol de líder `L` se muestra primero.

### Panel de administración

El panel está disponible en `/admin` y organiza sus herramientas en pestañas:

1. **Contenido:** edición de los textos generales del sitio por grupos.
2. **Búsqueda Twitch:** categoría, palabras o frases del título y etiquetas.
3. **Streamers oficiales:** crear, editar y eliminar canales de las cards de inicio.
4. **Servidor actual:** cambiar nombre y enlace, consultar historial y reiniciarlo.

Las operaciones de escritura están restringidas a las cuentas de Discord incluidas en `ADMIN_DISCORD_IDS`.

## Antes de publicar

- Reemplaza el enlace de invitación de ejemplo `https://discord.gg/tu-invitacion` en `index.html` y revisa los textos que todavía mencionen valores de ejemplo.
- Configura el servidor actual desde el panel antes de anunciar el sitio.
- Confirma que `.env`, `data/` y cualquier otro archivo con credenciales o datos privados no se incluyan en el commit. El `.gitignore` ya excluye `.env` y `data/`, pero revisa los archivos que vayas a subir.
- Confirma que tienes permiso para redistribuir los recursos visuales de Lineage II incluidos en el repositorio.

## Tecnologías

- **Backend:** Rust, Actix Web y Tokio.
- **Persistencia:** SQLite mediante SQLx.
- **Frontend:** HTML, CSS y JavaScript sin framework de build.
- **Autenticación:** OAuth2 de Discord y cookies de sesión.
- **Integraciones:** Discord REST API y Twitch Helix API.

## Requisitos

- Rust estable y Cargo. Se recomienda instalarlo desde [rustup.rs](https://rustup.rs/).
- Python 3, solo para generar fácilmente una clave aleatoria de sesión.
- Una aplicación de Discord si se quiere habilitar el login o el roster.
- Una aplicación de Twitch Developer si se quiere habilitar la búsqueda de directos.

La landing y el panel visual pueden iniciarse sin configurar Discord o Twitch, pero las funciones asociadas a esas APIs no estarán disponibles.

## Inicio local

### Windows (PowerShell)

Desde la raíz del proyecto:

```powershell
Copy-Item .env.example .env
```

Genera una clave de sesión:

```powershell
python -c "import secrets; print(secrets.token_urlsafe(64))"
```

Copia el resultado en `SESSION_KEY` dentro de `.env`. La clave debe tener al menos 64 bytes; no reutilices una clave publicada ni la guardes en el repositorio.

Para habilitar el login local, configura la aplicación OAuth de Discord como se explica en [Discord OAuth y administración](#discord-oauth-y-administración). Después inicia el servidor:

```powershell
cargo run
```

Abre <http://localhost:8080>.

### Linux o macOS

```sh
cp .env.example .env
python3 -c "import secrets; print(secrets.token_urlsafe(64))"
cargo run
```

La aplicación carga `.env` al arrancar y crea `data/` si no existe. La base predeterminada queda en `data/king-of-the-kings.db`.

## Variables de entorno

Completa únicamente los valores de las integraciones que vayas a utilizar. No publiques `.env`, tokens, secretos OAuth, claves de sesión ni contraseñas de base de datos.

| Variable | Requerida | Descripción |
| --- | --- | --- |
| `HOST` | No | Dirección de escucha. Predeterminada: `127.0.0.1`. En contenedores normalmente debe ser `0.0.0.0`. |
| `PORT` | No | Puerto HTTP. Predeterminado: `8080`. En alojamiento, debe coincidir con el puerto que expone la plataforma. |
| `SITE_ORIGIN` | No | Origen público del sitio, sin una ruta final. Predeterminado local: `http://localhost:8080`; en producción usa el dominio HTTPS. |
| `DATABASE_URL` | No | URL de SQLite. Predeterminada: `sqlite://data/king-of-the-kings.db?mode=rwc`. |
| `SESSION_KEY` | Sí | Secreto aleatorio de al menos 64 bytes para firmar las sesiones. |
| `DISCORD_CLIENT_ID` | Para login | ID de la aplicación OAuth de Discord. |
| `DISCORD_CLIENT_SECRET` | Para login | Secreto OAuth de Discord; solo se usa en el backend. |
| `DISCORD_REDIRECT_URI` | Para login | Callback OAuth registrado en Discord. Debe coincidir exactamente; por defecto se deriva de `SITE_ORIGIN`. |
| `ADMIN_DISCORD_IDS` | Para administración | IDs numéricos de Discord autorizados, separados por comas. Admite hasta 50 IDs. |
| `DISCORD_BOT_TOKEN` | Para roster | Token privado del bot. Nunca lo pongas en el frontend ni en el repositorio. |
| `DISCORD_GUILD_ID` | Para roster | ID del servidor de Discord que contiene el clan. |
| `DISCORD_MEMBER_ROLE_ID` | Para roster | ID del rol que identifica a los miembros activos del clan. |
| `TWITCH_CLIENT_ID` | Para Twitch | Client ID de la aplicación de Twitch Developer. |
| `TWITCH_CLIENT_SECRET` | Para Twitch | Client Secret de Twitch; solo se usa en el backend. |
| `TWITCH_CHANNELS` | No | Canales separados por comas que se importan como streamers oficiales durante la inicialización inicial de la base de datos. No limita la búsqueda de directos. |

El archivo [.env.example](.env.example) contiene la plantilla local completa. El `.gitignore` excluye `.env`, `data/` y `target/`.

## Discord OAuth y administración

1. Crea una aplicación en el [Discord Developer Portal](https://discord.com/developers/applications).
2. En la configuración OAuth2, registra el callback local:

   ```text
   http://localhost:8080/auth/discord/callback
   ```

3. Copia el Client ID y Client Secret a `DISCORD_CLIENT_ID` y `DISCORD_CLIENT_SECRET`.
4. Define el callback exacto en `DISCORD_REDIRECT_URI` y configura `SITE_ORIGIN=http://localhost:8080`.
5. Activa el modo desarrollador en Discord, copia tu ID de usuario y agrégalo a `ADMIN_DISCORD_IDS`.
6. Inicia sesión en el sitio y abre <http://localhost:8080/admin>.

El login solicita el scope `identify`. Los estados OAuth son aleatorios, de un solo uso y expiran a los 10 minutos. La sesión usa una cookie `HttpOnly` y `SameSite=Lax`; en HTTPS también se marca como segura. La landing es pública, pero el backend verifica la lista de administradores para las operaciones de gestión.

Para producción, registra también el callback HTTPS del dominio desplegado en Discord, actualiza `SITE_ORIGIN` y `DISCORD_REDIRECT_URI` y vuelve a iniciar sesión. No uses la URL local en producción.

## Roster de Discord

Para publicar la pestaña **Miembros**:

1. Crea un bot o utiliza uno existente y añádelo al servidor del clan.
2. En el Developer Portal, habilita **Server Members Intent** para el bot.
3. Copia el token, el ID del servidor y el ID del rol `Lineage2` a las variables `DISCORD_BOT_TOKEN`, `DISCORD_GUILD_ID` y `DISCORD_MEMBER_ROLE_ID`.
4. Reinicia el servicio.

`GET /api/members` pagina el roster del servidor, mantiene solo usuarios con el rol configurado y excluye bots. Devuelve nombre visible, avatar y roles adicionales con sus nombres y colores; omite `Lineage2` y `@everyone`. El rol de líder `L` con ID `1577100415651029213` se presenta primero. Los roles sin color de Discord reciben un color estable. La respuesta se almacena en caché durante cinco minutos y se limita a 10.000 miembros.

**Privacidad:** los nombres visibles, avatares y roles del roster quedan expuestos públicamente. Asegúrate de que los miembros estén de acuerdo antes de habilitar esta integración.

## Twitch

1. Crea una aplicación en [Twitch Developer Console](https://dev.twitch.tv/console/apps).
2. Define `TWITCH_CLIENT_ID` y `TWITCH_CLIENT_SECRET` en `.env` o en las variables secretas del proveedor de alojamiento.
3. Inicia sesión como administrador y abre la pestaña **Búsqueda Twitch**.
4. Configura la categoría, términos del título y etiquetas. Los términos se separan por comas o saltos de línea.

El backend consulta Twitch Helix, resuelve la categoría, revisa hasta cinco páginas de directos (hasta 500 resultados ordenados por audiencia) y filtra localmente los títulos y etiquetas. Coincidir con cualquier término del título **o** de las etiquetas es suficiente; la comparación no distingue mayúsculas. La web actualiza los resultados cada minuto.

Las cards de streamers oficiales se gestionan por separado en la pestaña **Streamers oficiales**. `TWITCH_CHANNELS` solo sirve para sembrar esas cards en la primera inicialización del esquema; luego SQLite es la fuente de verdad.

Para detalles adicionales, consulta [TWITCH_SETUP.md](TWITCH_SETUP.md). Si faltan credenciales, `/api/streamers` responde `503`; si Twitch devuelve un error, el endpoint responde `502`.

## API pública

| Método y ruta | Descripción |
| --- | --- |
| `GET /health` | Estado básico del servidor. |
| `GET /api/content` | Textos públicos editables del sitio. |
| `GET /api/servers` | Reino actual e historial de servidores. |
| `GET /api/official-streamers` | Canales oficiales que aparecen en el inicio. |
| `GET /api/streamers` | Directos de Twitch que coinciden con la búsqueda configurada. |
| `GET /api/members` | Miembros activos de Discord según el rol configurado. |
| `GET /auth/discord` | Inicia el login OAuth de Discord. |
| `GET /auth/discord/callback` | Callback de OAuth. |
| `GET /auth/me` | Devuelve la cuenta autenticada actual, si existe. |
| `POST /auth/logout` | Cierra la sesión actual. |

Las rutas de administración usan el prefijo `/api/admin/` y requieren una sesión autenticada perteneciente a un ID autorizado en `ADMIN_DISCORD_IDS`.

## Base de datos y despliegue

### Persistencia

El proyecto usa **SQLite** y guarda los datos en `data/king-of-the-kings.db` por defecto. El contenido, los streamers oficiales, las preferencias de Twitch, los servidores y los perfiles OAuth se guardan allí. Haz copias de seguridad regulares del archivo.

En un proveedor cloud, configura un disco o volumen persistente y apunta `DATABASE_URL` a una ruta dentro de ese volumen. Si el sistema de archivos del servicio es efímero, la base se puede perder al reiniciar o desplegar de nuevo. El servidor escucha por defecto en `127.0.0.1`; en contenedores establece `HOST=0.0.0.0` y configura `PORT` de acuerdo con la plataforma.

Por ejemplo, si un volumen se monta en `/data`, una URL SQLite absoluta puede tener esta forma:

```text
sqlite:///data/king-of-the-kings.db?mode=rwc
```

Los planes y límites de alojamiento cambian; revisa la documentación del proveedor antes de desplegar. Railway ofrece volúmenes persistentes y puede servir para una instancia pequeña; verifica el [plan gratuito y su uso incluido](https://docs.railway.com/pricing/free-plan) y los [límites de volúmenes](https://docs.railway.com/volumes/reference). Render Free no conserva cambios en el sistema de archivos local, así que no debe usarse con la SQLite de esta aplicación sin cambiar la estrategia de persistencia.

### Supabase / PostgreSQL

La aplicación **no es compatible directamente con Supabase** en su estado actual: el pool y las consultas están implementados para SQLite. Para usar Supabase habría que migrar el acceso de datos a PostgreSQL, adaptar el esquema y las consultas, y probar la migración. No es suficiente con reemplazar `DATABASE_URL`.

### Configuración del dominio y OAuth

En producción:

- Define `SITE_ORIGIN` con el origen HTTPS definitivo.
- Define `DISCORD_REDIRECT_URI` como `https://tu-dominio/auth/discord/callback`.
- Registra exactamente esa URL en el Developer Portal de Discord.
- Define todos los secretos en el gestor de variables del proveedor, nunca en el repositorio.
- Mantén la base en almacenamiento persistente y planifica copias de seguridad.

## Pruebas

Desde la raíz del repositorio:

```sh
cargo fmt --check
cargo test
cargo check
```

Si tienes Node.js, también puedes comprobar la sintaxis del JavaScript:

```sh
node --check assets/js/script.js
node --check assets/js/admin.js
```

No se requiere Node.js para ejecutar la web.

## Solución de problemas

| Síntoma | Revisión |
| --- | --- |
| El servidor termina al arrancar indicando que falta `SESSION_KEY` | Genera una clave aleatoria de al menos 64 bytes y configúrala en el entorno. |
| Discord muestra un error de callback u OAuth | Confirma que `SITE_ORIGIN`, `DISCORD_REDIRECT_URI` y el Redirect URI del Developer Portal coincidan exactamente. |
| El estado de OAuth de Discord no coincide o expiró | Inicia el login de nuevo desde la misma ventana del navegador y completa el flujo antes de que expire (10 minutos). No mezcles intentos abiertos en sesiones distintas. |
| El admin no permite editar | Inicia sesión con Discord y comprueba que tu ID esté en `ADMIN_DISCORD_IDS`. |
| `/api/members` responde `503` | Revisa que estén definidos el token del bot, el ID del servidor y el ID del rol. Verifica también Server Members Intent. |
| `/api/streamers` responde `503` | Configura `TWITCH_CLIENT_ID` y `TWITCH_CLIENT_SECRET`. |
| El sitio funciona localmente, pero no en el host | En contenedores usa `HOST=0.0.0.0`; revisa `PORT`, el puerto expuesto y que las carpetas `assets/` e `index.html` se incluyan en la imagen. |
| Se pierden los datos después de un deploy | La ruta de SQLite debe estar en un volumen persistente; una ruta en el filesystem efímero no conserva la base. |
| El contenido del sitio no cambia | Edita los campos desde el panel y guarda; el contenido se persiste en SQLite. |

## Estructura del proyecto

```text
.
├── assets/
│   ├── css/              # Estilos del sitio y del panel
│   ├── js/               # Interacciones y consumo de API
│   └── media/            # Recursos visuales
├── data/                 # SQLite local (ignorada por Git)
├── src/
│   └── main.rs           # Backend Actix, API, OAuth e integraciones
├── .env.example          # Plantilla de configuración
├── admin.html            # Interfaz de administración
├── index.html            # Landing page
├── Cargo.toml            # Dependencias y metadata de Rust
└── TWITCH_SETUP.md       # Configuración ampliada de Twitch
```

## Recursos visuales

El sitio usa recursos visuales incluidos en `assets/media/`:

<p align="center">
  <img src="assets/media/dark-winged-knight.png" alt="Guerrero alado utilizado en el hero" width="30%">
  <img src="assets/media/siege-fighter.png" alt="Personaje de Lineage II utilizado en la sección de asedios" width="30%">
  <img src="assets/media/raid-demon.png" alt="Enemigo utilizado en la sección de raids" width="30%">
</p>

Los recursos gráficos relacionados con Lineage II pertenecen a sus respectivos titulares. Antes de publicar el repositorio como público, confirma que tienes permiso para redistribuirlos. El proyecto es comunitario y no implica afiliación oficial con Lineage II, NCSoft ni Twitch.
