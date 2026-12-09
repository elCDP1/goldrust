@echo off
REM Starts Half-Life (compiled Xash3D) from Windows through WSLg.
wsl -d archlinux -- bash -lc "cd \"$(wslpath -a '%~dp0..')\" && ./scripts/run-game.sh %*"
