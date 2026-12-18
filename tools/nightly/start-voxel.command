#!/bin/sh
cd "$(dirname "$0")" || exit 1
xattr -dr com.apple.quarantine . 2>/dev/null
exec ./mw-desktop --voxel "$@"
