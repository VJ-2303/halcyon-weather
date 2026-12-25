#!/usr/bin/env bash
# Short installer forwarder for Halcyon Weather (Linux, no sudo).
set -euo pipefail
curl -fsSL https://github.com/VJ-2303/halcyon-weather/raw/master/scripts/install.sh | bash -s -- "$@"
