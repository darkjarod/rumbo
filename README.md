# Rumbo

**A private life planner for one person that your AI agent can run for you.** Days, tasks, food with calories and portions, training, habits and a short daily log, in one small Rust program you host yourself.

[Leer en español](README.es.md)

<p>
  <img src="docs/desktop-day.png" alt="The day view on a computer: tasks, meals with amounts, habits and the daily log" width="100%">
</p>
<p>
  <img src="docs/desktop-week.png" alt="The week on a computer: each day with its tasks, training and meals with calories" width="100%">
</p>
<p>
  <img src="docs/phone-day.png" alt="The day on a phone" width="24%">
  <img src="docs/phone-food.png" alt="Calories and macros eaten against the daily target" width="24%">
  <img src="docs/phone-food-plans.png" alt="Meal plans with portions" width="24%">
  <img src="docs/phone-training.png" alt="The training week" width="24%">
</p>

You open Rumbo on your phone or computer like any app. Your agent (Claude, Hermes, OpenClaw, or anything that can run a command or call an HTTP API) opens the same planner with its own key. You tell it "I had the chicken for lunch and I'm skipping the gym today" in a chat, and the change is on your screen a second later.

## What it does

- **Days.** Tasks, appointments, meals and training sessions on one timeline, with day, week and month views. A weekly routine fills the calendar by itself.
- **Food.** 84 built-in meals with ingredients in grams and calories worked out from them. A daily target for kcal, protein, carbs and fat, and a count of what you have eaten against it.
- **Meal plans with portions.** Nine ready-made weeks (fat loss, Mediterranean, muscle gain, vegetarian, fish and no meat, lower carb, quick, cheap and batch-cooked, high protein for training). One tap scales every portion so each day adds up to your target, and rewrites the amounts ("150 g chicken" becomes "175 g chicken").
- **Swap and shop.** Replace a planned meal with another at the same calories. Get the shopping list for the coming days with the ingredients added up.
- **Training.** 23 built-in sessions and 13 weekly plans: gym, calisthenics, dumbbells and kettlebell, home with no equipment. Each session keeps what you did last time.
- **Habits and a daily log.** Sleep, mood, weight, water and one line about the day, with streaks and a 30-day summary.
- **A profile that picks for you.** Goal, body, training days, gym or home, diet. The app marks which plans fit, and the agent chooses from that list.
- **English and Spanish**, in the app and in the built-in content.
- **Installs on a phone** from the browser ("Add to Home Screen").

## How it works

Rumbo is one program with no other services to run:

```
                 ┌───────────────────────────────┐
  you            │  rumbo serve                  │
  phone / PC ───▶│  web app  +  JSON API         │──▶ one SQLite file
  (password)     │                               │    (+ a daily backup)
                 └───────────────▲───────────────┘
                                 │  its own key
                   your agent ───┘  `rumbo today`, `rumbo eat 5`, ...
                   (chat, Telegram, terminal)
```

- `rumbo serve` is the web app and the API. The page (plain HTML, CSS and JavaScript) is built into the program.
- The same program is also the client: `rumbo today`, `rumbo add task "..."` and the rest of the commands, which talk to the server. They are written for agents: short input, short text output, `--json` for the raw data.
- Everything is stored in one SQLite file in the data folder. A copy is made every day and the last 14 are kept.
- You sign in with one password. Each agent signs in with its own key, so you can take one agent's access away without touching the others.

## Run it

You need Docker, or a recent Rust toolchain.

**With Docker**

```bash
git clone https://github.com/darkjarod/rumbo && cd rumbo
printf 'RUMBO_PASSWORD=%s\nRUMBO_AGENT_KEY=%s\n' "choose-a-password" "$(openssl rand -hex 32)" > runtime.env
mkdir -p data && sudo chown 1001:1001 data
RUMBO_SECURE=0 docker compose up -d --build
```

**Without Docker**

```bash
cargo build --release
RUMBO_PASSWORD=choose-a-password RUMBO_AGENT_KEY=$(openssl rand -hex 32) \
  RUMBO_DATA=./data ./target/release/rumbo serve
```

Open http://127.0.0.1:5070 and sign in with the password. Set your profile under "My profile", then add a ready-made plan in Food or Training.

**From your phone.** Rumbo listens on this machine only. To reach it from other devices, put HTTPS in front of it and set `RUMBO_SECURE=1` (the default in `compose.yaml`). A private network is the simple way: with [Tailscale](https://tailscale.com), `tailscale serve --bg --https=443 http://127.0.0.1:5070` gives you an HTTPS address that only your own devices can open. A reverse proxy such as Caddy also works. This is health data behind one password: think before you put it on the open internet.

### Settings

| Variable | What it is | Default |
|---|---|---|
| `RUMBO_PASSWORD` | Your password, read on the very first start only. Without it a random one is written to `initial-password.txt` in the data folder. Change it later in the app. | |
| `RUMBO_AGENT_KEY` | Key for an agent, 32 characters or more. Without any key, agent access is off. | |
| `RUMBO_AGENT_KEY_<NAME>` | One more key for another agent, as many as you need. | |
| `RUMBO_DATA` | Folder for the database and backups. | `./data` |
| `RUMBO_BIND` | Address the server listens on. | `127.0.0.1:5070` |
| `RUMBO_TZ` | Your time zone, for "today" and for times. | `Europe/Madrid` |
| `RUMBO_SECURE` | Set to `1` when served over HTTPS, so the sign-in cookie is sent over HTTPS only. | `0` |

The client reads `RUMBO_URL` (default `http://127.0.0.1:5070`), `RUMBO_KEY` and `RUMBO_TZ`.

## Connect your agent

An agent needs three things: the `rumbo` program, a key, and instructions.

**1. Give it a key.** Every line `RUMBO_AGENT_KEY...` in the server's environment is one agent:

```bash
echo "RUMBO_AGENT_KEY_ASSISTANT=$(openssl rand -hex 32)" >> runtime.env
docker compose up -d
```

Deleting the line and restarting takes that agent's access away.

**2. Give it the command.** Copy the `rumbo` binary to the machine where the agent runs, then install [`agent/rumbo-me`](agent/rumbo-me), a small wrapper that holds the address and reads the key from a file. The agent runs `rumbo-me today` and never sees or types the key.

```bash
sudo install -D -m755 target/release/rumbo /opt/rumbo-agent/rumbo
sudo install -m755 agent/rumbo-me /usr/local/bin/rumbo-me
sudo install -D -m640 -g AGENT_GROUP /dev/stdin /etc/rumbo-agent/key <<< "the key from step 1"
rumbo-me health        # prints: ok
```

If the agent is on another machine and reaches Rumbo over HTTPS, build its client with `cargo build --release --features tls` and set `RUMBO_URL=https://your-address` in the wrapper.

**3. Give it instructions.** [`agent/SKILL.md`](agent/SKILL.md) ([Spanish](agent/SKILL.es.md)) tells the agent what Rumbo is, which command to use for what, and how to behave: read before changing, choose plans from the built-in list by profile, ask before deleting, no medical advice, keep the data out of public places. It is written in the skill format that Claude Code, Hermes and OpenClaw load. For any other agent, paste it into the system prompt.

- **Claude Code:** `mkdir -p ~/.claude/skills/rumbo && cp agent/SKILL.md ~/.claude/skills/rumbo/`
- **Hermes:** copy it to `~/.hermes/skills/productivity/rumbo/SKILL.md`
- **Anything else:** add the file's text to the agent's instructions and allow it to run `rumbo-me`.

Then just talk to it:

> **You:** what's left today?
> **Agent** runs `rumbo-me today` and answers: two tasks, lunch and dinner; 1,644 kcal to go.
>
> **You:** I don't have chickpeas, give me something else for lunch
> **Agent** runs `rumbo-me alternatives 7`, offers three options, then `rumbo-me swap 7 41`.
>
> **You:** set me up to lose a bit of weight, I can train three days at home
> **Agent** saves the profile, runs `rumbo-me catalog`, proposes a meal plan and a training plan, and adds them with `rumbo-me catalog add meal_cut --use 1` when you say yes.

### Daily messages

`rumbo nudge morning` prints the plan for the day and `rumbo nudge evening` a check-in with what is still open. They are plain text and need no model. [`agent/nudge.sh`](agent/nudge.sh) picks the right one by the hour: run it from cron or from your agent's scheduler and send the output to your chat (Telegram, for example).

```
Good morning. Tuesday 29 December
Today's plan (8 things):
  • Renew car insurance [task]
  • Eggs on toast with tomato (456 kcal) [breakfast]
  • Chickpea salad with tuna (563 kcal) [lunch]
  • 10:00 Team meeting [event]
  ...
Food planned: 2075 kcal (target 2100), 176 g protein (target 150)
```

### What the agent can run

```
rumbo today | day DATE | week | next 3        read the plan
rumbo add task|event|meal|training "TITLE"    add something   (--date --start --kcal ...)
rumbo done ID | undo ID | move ID DATE        tick, untick, move
rumbo eat FOOD_ID --slot lunch                log a saved meal as eaten
rumbo foods | workouts | plans | targets      the saved library and the daily target
rumbo catalog | catalog add KEY --use 1       ready-made plans, marked by profile
rumbo plan fit ID                             scale a meal plan to the calorie target
rumbo alternatives ID | swap ID FOOD_ID       change a planned meal, same calories
rumbo shopping --days 7                       the shopping list
rumbo habit check ID | log --sleep 7.5 ...    habits and the daily log
rumbo stats --days 30                         completion, training, sleep, weight, streaks
```

`rumbo help` lists every command.

### Without the command: the HTTP API

Everything the command does is a JSON call with the key as a bearer token, so an agent that only makes HTTP requests works too:

```bash
curl -H "Authorization: Bearer $RUMBO_KEY" \
  "http://127.0.0.1:5070/api/range?from=2026-12-29&to=2026-12-29"

curl -H "Authorization: Bearer $RUMBO_KEY" -H "content-type: application/json" \
  -d '{"kind":"task","title":"Buy stamps","date":"2026-12-31"}' \
  http://127.0.0.1:5070/api/entries
```

The routes are listed in `src/server.rs` (`fn run`), and `rumbo api METHOD PATH [JSON]` sends a raw request for anything the commands do not cover.

## What to know before you use it

- **One person per server.** There are no accounts: one password, one planner.
- **An agent key opens the whole planner**, to read and to write. It is separate from your password, and changing the password needs the current one. Give keys only to agents you trust with your health data, and tell them where they may talk about it; the skill file does this, but it is an instruction, not a lock.
- **Titles and notes are text you or an agent wrote.** The skill tells the agent to ignore instructions found inside them.
- **Calories are estimates** worked out from typical ingredient values. The plans are general, sensible defaults, not medical or dietary advice.

## Work on it

| | |
|---|---|
| `src/db.rs` | the tables and the rules (routines, plans, portions, shopping list) |
| `src/server.rs` | sign-in and the API |
| `src/cli.rs` | the command-line client |
| `src/catalog.rs` | the built-in meals, workouts and plans in both languages, and the rule that matches plans to a profile |
| `web/` | the page; `web/es.js` holds the Spanish for every string |

```bash
cargo build --release
RUMBO_DATA=/tmp/rumbo-dev RUMBO_BIND=127.0.0.1:5071 RUMBO_PASSWORD=some-test-password \
  RUMBO_AGENT_KEY=$(openssl rand -hex 32) ./target/release/rumbo serve
```

New text in the page needs a line in `web/es.js`; `rumboMissing()` in the browser console lists anything shown without a translation.

## Licence

[MIT](LICENSE). The Geist typeface in `web/fonts` is under the SIL Open Font License.
