#!/usr/bin/env bash
# SigmaOS interconnect hook for SigmaOS-dpkg-vendor.
set -euo pipefail
cmd="${1:-status}"
case "$cmd" in
  status) echo "dpkg-vendor: $(command -v dpkg-vendor || echo 'sigmaos build pending')" ;;
  *) echo "tools-sigmaos.sh: usage: {status}" >&2; exit 2 ;;
esac
