# parity/

Harness de paridad: ejecuta los mismos escenarios de entrada sobre el oráculo
(original de Steam) y sobre el build propio, y compara por frame.

- `run_reference.sh`: reproduce la línea base (Fase 2).
- `run_parity.sh`: compara build vs. trazas de referencia (Fase 3).
- `configs/`: configuración limpia y determinista (ADR-008).

Estado: pendiente (Fases 2–3).
