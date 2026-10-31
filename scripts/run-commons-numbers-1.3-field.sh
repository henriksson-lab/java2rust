#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export NUMBERS_MODULE=field
exec bash "$repo_root/scripts/run-commons-numbers-1.3.sh" "$@"
