#!/bin/sh
# 仅编译开发机上的离线采样器，不改变客户端构建。
set -eu
cd "$(dirname "$0")"
for source in motion still; do
    flags=
    if [ "$source" = motion ]; then flags=-ffast-math; fi
    "${CXX:-g++}" -std=c++17 -O3 -Wall -Wextra -Werror -march=native $flags -fPIC -shared \
        "$source.cpp" -o "_$source.tmp.so"
    mv "_$source.tmp.so" "_$source.so"
done
