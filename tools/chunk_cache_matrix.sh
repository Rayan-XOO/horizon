#!/usr/bin/env bash
# Chunk-send cache benchmark: runs scenarios on Horizon's server, alternating builds, and keeps each
# run's report (docs/performance/chunk-send-caches.md).
#
#   tools/chunk_cache_matrix.sh ROUNDS OUT SIDES SCENARIO...
#
# SIDES are folders of horizon-client, horizon-server and horizon-bots (`HORIZON_BENCH_BIN` of
# tools/server_bench.py), as `name=folder` pairs, e.g. "base=$HOME/bench/base branch=$HOME/bench/branch".
# Each round runs every scenario once on every side, in that order, so that no side always runs warm.
# `HORIZON_CHUNK_CACHE` (the policy to measure; the base build ignores it) and the run lengths come from
# the environment. Run it where the servers run, with the stack limit raised (`prlimit --stack`).
set -uo pipefail
cd "$(dirname "$0")/.."

rounds=$1 out=$2 sides=$3
shift 3
mkdir -p "$out"
warmup=${WARMUP:-30}
seconds=${SECONDS_MEASURED:-120}

# scenario -> server_bench arguments
args_for() {
  case $1 in
    solo)      echo "--bots 1  --behaviour explore" ;;
    disp4)     echo "--bots 4  --behaviour explore --spread 20000" ;;
    disp10)    echo "--bots 10 --behaviour explore --spread 20000" ;;
    disp25)    echo "--bots 25 --behaviour explore --spread 20000" ;;
    clust4)    echo "--bots 4  --behaviour walk" ;;
    clust10)   echo "--bots 10 --behaviour walk" ;;
    clust25)   echo "--bots 25 --behaviour walk" ;;
    explore4)  echo "--bots 4  --behaviour explore" ;;
    explore10) echo "--bots 10 --behaviour explore" ;;
    build10)   echo "--bots 10 --behaviour build" ;;
    churn10)   echo "--bots 10 --behaviour walk --churn 3,30" ;;
    slow10)    echo "--bots 8  --behaviour walk --slow 2" ;;
    hop10)     echo "--bots 10 --behaviour walk --hop 15" ;;
    *) echo "unknown scenario $1" >&2; return 1 ;;
  esac
}

for round in $(seq 1 "$rounds"); do
  for scenario in "$@"; do
    for side in $sides; do
      name=${side%%=*} dir=${side#*=}
      echo "== round $round $scenario $name"
      HORIZON_BENCH_BIN=$dir HORIZON_CHUNK_STATS=${STATS:-10} HORIZON_NO_AUDIO=1 HORIZON_TELEMETRY_URL=off \
        python3 tools/server_bench.py --servers horizon $(args_for "$scenario") \
        --warmup "$warmup" --seconds "$seconds" --out "$out/$scenario.$name.r$round.json" 2>&1 | tail -4
    done
  done
done
