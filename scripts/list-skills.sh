#!/usr/bin/env bash
set -euo pipefail
# Adapted from mattpocock/skills scripts/ (MIT, Copyright (c) Matt Pocock): skills live under harnesses/.

REPO="$(cd "$(dirname "$0")/.." && pwd)"

cd "$REPO"
find harnesses -name SKILL.md -not -path '*/node_modules/*' | sed 's|^\./||' | sort
