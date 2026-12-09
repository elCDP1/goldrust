#!/usr/bin/env bash
# Instala dependencias del entorno Linux (Arch) dentro de WSL.
# Ejecutar como root (la distro WSL por defecto lo es).
set -euo pipefail

if ! command -v pacman >/dev/null; then
  echo "Este script asume Arch Linux (pacman). Adapta los paquetes a tu distro." >&2
  exit 1
fi

# multilib (necesario para objetivos i686; ver docs/fase1.md)
if ! grep -q '^\[multilib\]' /etc/pacman.conf; then
  printf '\n[multilib]\nInclude = /etc/pacman.d/mirrorlist\n' >> /etc/pacman.conf
fi

pacman -Syu --noconfirm --needed \
  base-devel git cmake ninja python python-pip \
  sdl2 freetype2 fontconfig opus libogg libvorbis mpg123 bzip2 zlib libpng \
  clang llvm lld valgrind gdb \
  xorg-server-xvfb mesa xdotool imagemagick \
  jdk21-openjdk

# libs de 32 bits disponibles en multilib (SDL2 de 32 bits no existe en Arch;
# para el build i686 real se usa MSVC x86 en Windows, ver ADR-004/007)
pacman -S --noconfirm --needed \
  lib32-glibc lib32-gcc-libs lib32-freetype2 lib32-fontconfig \
  lib32-opus lib32-bzip2 lib32-libvorbis lib32-zlib lib32-libpng || true

echo "Dependencias instaladas."
