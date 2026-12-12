#!/bin/sh
# Opens the installed Rume with a simulated home from scripts/sim/make.py. Usage: open.sh <env> [root]
ENV="$1"
ROOT="${2:-$HOME/rume-sims}"
[ -n "$ENV" ] && [ -d "$ROOT/$ENV" ] || { echo "usage: open.sh <env>   envs: $(ls "$ROOT" 2>/dev/null | tr '\n' ' ')"; exit 1; }
open -n --env HOME="$ROOT/$ENV" -a "/Applications/Rume Terminal.app" && echo "opened Rume as $ROOT/$ENV"
