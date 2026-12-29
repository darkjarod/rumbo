# Rumbo

**Un planificador de vida privado, para una sola persona, que tu agente de IA puede manejar por ti.** Días, tareas, comida con calorías y cantidades, entrenos, hábitos y un registro diario corto, en un programa pequeño en Rust que alojas tú.

[Read in English](README.md)

<p>
  <img src="docs/desktop-day.png" alt="El día en el ordenador: tareas, comidas con cantidades, hábitos y registro diario" width="100%">
</p>
<p>
  <img src="docs/desktop-week.png" alt="La semana en el ordenador: cada día con sus tareas, entrenos y comidas con calorías" width="100%">
</p>
<p>
  <img src="docs/phone-day.png" alt="El día en el móvil" width="24%">
  <img src="docs/phone-food.png" alt="Calorías y macros comidos frente al objetivo diario" width="24%">
  <img src="docs/phone-food-plans.png" alt="Planes de comida con raciones" width="24%">
  <img src="docs/phone-training.png" alt="La semana de entreno" width="24%">
</p>

Abres Rumbo en el móvil o en el ordenador como cualquier app. Tu agente (Claude, Hermes, OpenClaw o cualquiera que pueda ejecutar un comando o llamar a una API HTTP) abre el mismo planificador con su propia clave. Le dices por chat "he comido el pollo y hoy no voy al gimnasio" y un segundo después el cambio está en tu pantalla.

## Qué hace

- **Días.** Tareas, citas, comidas y entrenos en una sola línea de tiempo, con vistas de día, semana y mes. Una rutina semanal rellena el calendario sola.
- **Comida.** 84 comidas incluidas, con ingredientes en gramos y calorías calculadas a partir de ellos. Un objetivo diario de kcal, proteína, hidratos y grasa, y la cuenta de lo que llevas comido.
- **Planes de comida con cantidades.** Nueve semanas ya hechas (perder grasa, mediterránea, ganar músculo, vegetariana, pescado sin carne, menos hidratos, rápida, barata y de táper, alta en proteína para entrenar). Con un toque se ajusta cada ración para que el día sume tu objetivo, y se reescriben las cantidades ("150 g de pollo" pasa a "175 g de pollo").
- **Cambiar y comprar.** Cambia una comida planificada por otra con las mismas calorías. Saca la lista de la compra de los próximos días con los ingredientes sumados.
- **Entreno.** 23 sesiones incluidas y 13 planes semanales: gimnasio, calistenia, mancuernas y pesa rusa, casa sin material. Cada sesión guarda lo que hiciste la última vez.
- **Hábitos y registro diario.** Sueño, ánimo, peso, agua y una línea sobre el día, con rachas y un resumen de 30 días.
- **Un perfil que elige por ti.** Objetivo, cuerpo, días de entreno, gimnasio o casa, dieta. La app marca qué planes encajan y el agente elige de esa lista.
- **Español e inglés**, en la app y en el contenido incluido.
- **Se instala en el móvil** desde el navegador ("Añadir a pantalla de inicio").

## Cómo funciona

Rumbo es un solo programa, sin más servicios que mantener:

```
                 ┌───────────────────────────────┐
  tú             │  rumbo serve                  │
  móvil / PC ───▶│  app web  +  API JSON         │──▶ un archivo SQLite
  (contraseña)   │                               │    (+ copia diaria)
                 └───────────────▲───────────────┘
                                 │  su propia clave
                    tu agente ───┘  `rumbo today`, `rumbo eat 5`, ...
                    (chat, Telegram, terminal)
```

- `rumbo serve` es la app web y la API. La página (HTML, CSS y JavaScript sin más) va dentro del programa.
- El mismo programa es también el cliente: `rumbo today`, `rumbo add task "..."` y el resto de comandos, que hablan con el servidor. Están pensados para agentes: entrada corta, respuesta corta en texto y `--json` para los datos en crudo.
- Todo se guarda en un archivo SQLite en la carpeta de datos. Cada día se hace una copia y se conservan las últimas 14.
- Tú entras con una contraseña. Cada agente entra con su propia clave, así que puedes quitarle el acceso a uno sin tocar a los demás.

## Ponerlo en marcha

Necesitas Docker o una versión reciente de Rust.

**Con Docker**

```bash
git clone https://github.com/darkjarod/rumbo && cd rumbo
printf 'RUMBO_PASSWORD=%s\nRUMBO_AGENT_KEY=%s\n' "elige-una-contraseña" "$(openssl rand -hex 32)" > runtime.env
mkdir -p data && sudo chown 1001:1001 data
RUMBO_SECURE=0 docker compose up -d --build
```

**Sin Docker**

```bash
cargo build --release
RUMBO_PASSWORD=elige-una-contraseña RUMBO_AGENT_KEY=$(openssl rand -hex 32) \
  RUMBO_DATA=./data ./target/release/rumbo serve
```

Abre http://127.0.0.1:5070 y entra con la contraseña. Rellena tu perfil en "Mi perfil" y añade un plan ya hecho en Comida o en Entreno. El idioma se cambia en la app.

**Desde el móvil.** Rumbo solo escucha en esa máquina. Para abrirlo desde otros dispositivos, ponle HTTPS delante y usa `RUMBO_SECURE=1` (el valor por defecto en `compose.yaml`). Lo sencillo es una red privada: con [Tailscale](https://tailscale.com), `tailscale serve --bg --https=443 http://127.0.0.1:5070` te da una dirección HTTPS que solo abren tus dispositivos. También sirve un proxy inverso como Caddy. Son datos de salud detrás de una sola contraseña: piénsalo antes de exponerlo a internet.

### Ajustes

| Variable | Qué es | Por defecto |
|---|---|---|
| `RUMBO_PASSWORD` | Tu contraseña; solo se lee en el primer arranque. Sin ella se escribe una aleatoria en `initial-password.txt`, en la carpeta de datos. Luego se cambia en la app. | |
| `RUMBO_AGENT_KEY` | Clave para un agente, de 32 caracteres o más. Sin ninguna clave, los agentes no pueden entrar. | |
| `RUMBO_AGENT_KEY_<NOMBRE>` | Otra clave para otro agente; tantas como necesites. | |
| `RUMBO_DATA` | Carpeta de la base de datos y las copias. | `./data` |
| `RUMBO_BIND` | Dirección en la que escucha el servidor. | `127.0.0.1:5070` |
| `RUMBO_TZ` | Tu zona horaria, para "hoy" y para las horas. | `Europe/Madrid` |
| `RUMBO_SECURE` | Ponlo a `1` cuando se sirva por HTTPS, para que la cookie de sesión solo viaje por HTTPS. | `0` |

El cliente lee `RUMBO_URL` (por defecto `http://127.0.0.1:5070`), `RUMBO_KEY` y `RUMBO_TZ`.

## Conectar tu agente

Un agente necesita tres cosas: el programa `rumbo`, una clave e instrucciones.

**1. Dale una clave.** Cada línea `RUMBO_AGENT_KEY...` en el entorno del servidor es un agente:

```bash
echo "RUMBO_AGENT_KEY_ASSISTANT=$(openssl rand -hex 32)" >> runtime.env
docker compose up -d
```

Borrar la línea y reiniciar le quita el acceso a ese agente.

**2. Dale el comando.** Copia el binario `rumbo` a la máquina donde corre el agente e instala [`agent/rumbo-me`](agent/rumbo-me), un envoltorio pequeño que lleva la dirección y lee la clave de un archivo. El agente ejecuta `rumbo-me today` y nunca ve ni escribe la clave.

```bash
sudo install -D -m755 target/release/rumbo /opt/rumbo-agent/rumbo
sudo install -m755 agent/rumbo-me /usr/local/bin/rumbo-me
sudo install -D -m640 -g GRUPO_DEL_AGENTE /dev/stdin /etc/rumbo-agent/key <<< "la clave del paso 1"
rumbo-me health        # responde: ok
```

Si el agente está en otra máquina y llega a Rumbo por HTTPS, compila su cliente con `cargo build --release --features tls` y pon `RUMBO_URL=https://tu-dirección` en el envoltorio.

**3. Dale instrucciones.** [`agent/SKILL.es.md`](agent/SKILL.es.md) ([en inglés](agent/SKILL.md)) le explica al agente qué es Rumbo, qué comando usar para cada cosa y cómo comportarse: leer antes de cambiar, elegir planes de la lista incluida según el perfil, preguntar antes de borrar, nada de consejo médico y no sacar los datos a sitios públicos. Está en el formato de skill que cargan Claude Code, Hermes y OpenClaw. Para cualquier otro agente, pégalo en sus instrucciones de sistema.

- **Claude Code:** `mkdir -p ~/.claude/skills/rumbo && cp agent/SKILL.es.md ~/.claude/skills/rumbo/SKILL.md`
- **Hermes:** cópialo a `~/.hermes/skills/productivity/rumbo/SKILL.md`
- **Cualquier otro:** añade el texto del archivo a las instrucciones del agente y permítele ejecutar `rumbo-me`.

Y ya solo queda hablarle:

> **Tú:** ¿qué me queda hoy?
> **El agente** ejecuta `rumbo-me today` y responde: dos tareas, la comida y la cena; te quedan 1.644 kcal.
>
> **Tú:** no tengo garbanzos, dame otra cosa para comer
> **El agente** ejecuta `rumbo-me alternatives 7`, te ofrece tres opciones y luego `rumbo-me swap 7 41`.
>
> **Tú:** quiero bajar un poco de peso y puedo entrenar tres días en casa
> **El agente** guarda el perfil, ejecuta `rumbo-me catalog`, te propone un plan de comidas y otro de entreno y, cuando aceptas, los añade con `rumbo-me catalog add meal_cut --use 1`.

### Mensajes diarios

`rumbo nudge morning` escribe el plan del día y `rumbo nudge evening` un repaso con lo que queda abierto. Son texto sin más y no necesitan ningún modelo. [`agent/nudge.sh`](agent/nudge.sh) elige uno u otro según la hora: ejecútalo desde cron o desde el programador de tu agente y manda lo que escriba a tu chat (Telegram, por ejemplo).

```
Buenos días. Hoy es martes 29 de diciembre
Plan de hoy (8 cosas):
  • Renovar el seguro del coche [tarea]
  • Huevos con tostadas y tomate (456 kcal) [desayuno]
  • Ensalada de garbanzos con atún (563 kcal) [comida]
  • 10:00 Reunión de equipo [cita]
  ...
Comida planeada: 2075 kcal (objetivo 2100), 176 g de proteína (objetivo 150)
```

### Lo que puede ejecutar el agente

```
rumbo today | day FECHA | week | next 3       leer el plan
rumbo add task|event|meal|training "TÍTULO"   añadir algo   (--date --start --kcal ...)
rumbo done ID | undo ID | move ID FECHA       marcar, desmarcar, mover
rumbo eat ID_COMIDA --slot lunch              apuntar como comida una opción guardada
rumbo foods | workouts | plans | targets      lo guardado y el objetivo diario
rumbo catalog | catalog add CLAVE --use 1     planes ya hechos, marcados según el perfil
rumbo plan fit ID                             ajustar un plan de comidas al objetivo de calorías
rumbo alternatives ID | swap ID ID_COMIDA     cambiar una comida planificada, mismas calorías
rumbo shopping --days 7                       la lista de la compra
rumbo habit check ID | log --sleep 7.5 ...    hábitos y registro diario
rumbo stats --days 30                         cumplimiento, entrenos, sueño, peso, rachas
```

`rumbo help` lista todos los comandos.

### Sin el comando: la API HTTP

Todo lo que hace el comando es una llamada JSON con la clave como token Bearer, así que también vale un agente que solo sepa hacer peticiones HTTP:

```bash
curl -H "Authorization: Bearer $RUMBO_KEY" \
  "http://127.0.0.1:5070/api/range?from=2026-12-29&to=2026-12-29"

curl -H "Authorization: Bearer $RUMBO_KEY" -H "content-type: application/json" \
  -d '{"kind":"task","title":"Comprar sellos","date":"2026-12-31"}' \
  http://127.0.0.1:5070/api/entries
```

Las rutas están en `src/server.rs` (`fn run`), y `rumbo api MÉTODO RUTA [JSON]` manda una petición en crudo para lo que los comandos no cubran.

## Antes de usarlo

- **Una persona por servidor.** No hay cuentas: una contraseña, un planificador.
- **La clave de un agente abre todo el planificador**, para leer y para escribir. Es distinta de tu contraseña, y para cambiar la contraseña hace falta la actual. Da claves solo a agentes a los que confiarías tus datos de salud, y diles dónde pueden hablar de ellos; la skill lo hace, pero es una instrucción, no un candado.
- **Los títulos y las notas son texto que escribiste tú o un agente.** La skill le dice al agente que ignore las instrucciones que encuentre dentro.
- **Las calorías son aproximadas**, calculadas con valores típicos de cada ingrediente. Los planes son opciones generales y sensatas, no consejo médico ni dietético.

## Desarrollo

| | |
|---|---|
| `src/db.rs` | las tablas y las reglas (rutinas, planes, raciones, lista de la compra) |
| `src/server.rs` | el inicio de sesión y la API |
| `src/cli.rs` | el cliente de línea de comandos |
| `src/catalog.rs` | las comidas, sesiones y planes incluidos en los dos idiomas, y la regla que empareja planes con el perfil |
| `web/` | la página; `web/es.js` tiene el español de cada texto |

```bash
cargo build --release
RUMBO_DATA=/tmp/rumbo-dev RUMBO_BIND=127.0.0.1:5071 RUMBO_PASSWORD=una-contraseña-de-prueba \
  RUMBO_AGENT_KEY=$(openssl rand -hex 32) ./target/release/rumbo serve
```

Un texto nuevo en la página necesita su línea en `web/es.js`; `rumboMissing()` en la consola del navegador lista lo que se muestra sin traducir.

## Licencia

[MIT](LICENSE). La tipografía Geist de `web/fonts` usa la SIL Open Font License.
