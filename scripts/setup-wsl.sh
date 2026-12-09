#!/usr/bin/env bash
# Installs the Linux (Arch) dependencies inside WSL.
# Run as root (the default WSL distribution user is root).
set -euo pipefail

if ! command -v pacman >/dev/null; then
  echo "This script assumes Arch Linux (pacman). Adapt the package list to your distribution." >&2
  exit 1
fi

# multilib (needed for i686 targets; see docs/fase1.md)
if ! grep -q '^\[multilib\]' /etc/pacman.conf; then
  printf '\n[multilib]\nInclude = /etc/pacman.d/mirrorlist\n' >> /etc/pacman.conf
fi

pacman -Syu --noconfirm --needed \
  base-devel git cmake ninja python python-pip \
  sdl2 freetype2 fontconfig opus libogg libvorbis mpg123 bzip2 zlib libpng \
  clang llvm lld valgrind gdb \
  xorg-server-xvfb mesa xdotool imagemagick \
  jdk21-openjdk

# 32-bit libraries available in multilib (32-bit SDL2 does not exist on Arch;
# the real i686 build uses MSVC x86 on Windows, see ADR-004/007)
pacman -S --noconfirm --needed \
  lib32-glibc lib32-gcc-libs lib32-freetype2 lib32-fontconfig \
  lib32-opus lib32-bzip2 lib32-libvorbis lib32-zlib lib32-libpng || true

echo "Dependencies installed."
