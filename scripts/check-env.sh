#!/usr/bin/env bash
# Comprueba el entorno del proyecto e imprime OK/FALTA por elemento.
#
# Uso:
#   bash scripts/check-env.sh
#
# Devuelve 0 si todo lo imprescindible está presente, 1 en caso contrario.
# Los assets se localizan por HL_ASSETS_DIR o por la clave `assets_dir` de
# config.local.toml (ambos fuera de git).

set -u

ok=0
fail=0
warn=0

green()  { printf '\033[32m%s\033[0m' "$1"; }
red()    { printf '\033[31m%s\033[0m' "$1"; }
yellow() { printf '\033[33m%s\033[0m' "$1"; }

# $1 = comando, $2 = yes/opcional
check_cmd() {
    local name="$1" required="$2" path
    if path="$(command -v "$name" 2>/dev/null)"; then
        printf '[%s] %-18s %s\n' "$(green OK)" "$name" "$path"
        ok=$((ok + 1))
    else
        if [ "$required" = "yes" ]; then
            printf '[%s] %-18s %s\n' "$(red FALTA)" "$name" "imprescindible"
            fail=$((fail + 1))
        else
            printf '[%s] %-18s %s\n' "$(yellow FALTA)" "$name" "recomendado (no bloquea)"
            warn=$((warn + 1))
        fi
    fi
}

echo "== Sistema =="
uname -a 2>/dev/null || echo "uname no disponible"
echo

echo "== Toolchain y herramientas =="
check_cmd rustc   yes
check_cmd cargo   yes
check_cmd git     yes
check_cmd rustup  opcional
check_cmd just    opcional
check_cmd python3 opcional
check_cmd node    opcional
check_cmd java    opcional
check_cmd cmake   opcional
check_cmd ninja   opcional
echo

if command -v rustc >/dev/null 2>&1; then
    echo "rustc:  $(rustc --version)"
fi
if command -v cargo >/dev/null 2>&1; then
    echo "cargo:  $(cargo --version)"
fi
if command -v rustup >/dev/null 2>&1; then
    echo "host:   $(rustup show active-toolchain 2>/dev/null || echo 'desconocido')"
fi
echo

echo "== Assets (copia local del usuario) =="
assets_dir="${HL_ASSETS_DIR:-}"

if [ -z "$assets_dir" ] && [ -f config.local.toml ]; then
    assets_dir="$(sed -n 's/^[[:space:]]*assets_dir[[:space:]]*=[[:space:]]*"\(.*\)".*/\1/p' config.local.toml | head -n 1)"
fi

if [ -z "$assets_dir" ]; then
    printf '[%s] %s\n' "$(red FALTA)" "HL_ASSETS_DIR / config.local.toml sin definir"
    fail=$((fail + 1))
else
    # Traduce rutas Windows (C:/...) al formato de WSL para poder comprobarlas.
    probe="$assets_dir"
    case "$probe" in
        [A-Za-z]:/*)
            drive="$(printf '%s' "$probe" | cut -c1 | tr 'A-Z' 'a-z')"
            rest="$(printf '%s' "$probe" | cut -c3-)"
            probe="/mnt/$drive$rest"
            ;;
    esac
    if [ -d "$probe/valve" ]; then
        printf '[%s] %-18s %s\n' "$(green OK)" "assets" "$assets_dir (valve/ presente)"
        ok=$((ok + 1))
    else
        printf '[%s] %-18s %s\n' "$(red FALTA)" "assets" "$assets_dir (falta valve/)"
        fail=$((fail + 1))
    fi
fi
echo

echo "Resumen: $ok OK, $fail FALTAN imprescindibles, $warn recomendados ausentes"
if [ "$fail" -ne 0 ]; then
    echo "Revisa AGENTS.md §2.4 para instalar lo que falta."
    exit 1
fi
if [ "$warn" -ne 0 ]; then
    echo "Entorno mínimo listo; instala los recomendados que necesites."
else
    echo "Entorno listo."
fi
