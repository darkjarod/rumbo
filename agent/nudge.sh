#!/bin/sh
# For a scheduler (cron, or the agent's own): prints the morning plan before 14:00 and the evening
# check-in after. Send whatever it prints to the chat as it is; no model is needed.
# Example crontab: 0 8 * * * and 30 21 * * *
hour=$(date +%H)
if [ "${hour#0}" -lt 14 ]; then when=morning; else when=evening; fi
exec rumbo-me nudge "$when"
