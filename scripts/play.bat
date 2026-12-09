@echo off
REM Lanza Half-Life (Xash3D compilado) desde Windows usando WSLg.
wsl -d archlinux -- bash -lc "cd \"$(wslpath -a '%~dp0..')\" && ./scripts/run-game.sh %*"
