# redus

Avisos de reuniones de varias cuentas de Google en el escritorio (Hyprland, dunst y waybar), en Go; el panel de la agenda, en Rust.

- `cmd/redus`: binario. `internal/`: agenda, llamadas, demonio, notificaciones, menú y waybar.
- `panel/`: `redus-panel` (Rust, GTK4 + layer-shell). Solo dibuja `agenda.json`; la grilla se calcula en `internal/agenda`.
- `README.md`: configuración y uso.

Comandos: `make build`, `make test`. `make install` instala en el sistema.
