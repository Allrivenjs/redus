package agenda

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
	"time"
)

// panelBin es el binario del panel; se instala junto a redus.
const panelBin = "redus-panel"

// Open muestra la agenda en el panel. Con focus toma el teclado al abrirse;
// sin él (apertura automática) no interrumpe lo que se esté escribiendo.
// Si ya hay un panel abierto, el proceso nuevo lo reutiliza y termina.
func Open(path string, width, height int, focus bool) error {
	self, err := os.Executable()
	if err != nil {
		return err
	}
	// el PATH del servicio puede no incluir ~/.local/bin
	panel := filepath.Join(filepath.Dir(self), panelBin)
	args := []string{"--file", path, "--redus", self,
		"--width", strconv.Itoa(width), "--height", strconv.Itoa(height)}
	if !focus {
		args = append(args, "--no-focus")
	}
	cmd := exec.Command(panel, args...)
	env := sessionEnv()
	if !env.has("GSK_RENDERER") {
		env["GSK_RENDERER"] = "cairo" // dibujar por CPU: la mitad de memoria
	}
	cmd.Env = env.list()
	cmd.Stderr = os.Stderr
	cmd.SysProcAttr = &syscall.SysProcAttr{Setsid: true} // sobrevive a la terminal
	if err := cmd.Start(); err != nil {
		return fmt.Errorf("abriendo el panel (¿falta make install?): %w", err)
	}
	return waitStarted(cmd, 1500*time.Millisecond)
}

// waitStarted devuelve el error si el proceso falla durante d (p. ej. sin
// pantalla). Seguir vivo, o terminar bien, cuenta como abierto.
func waitStarted(cmd *exec.Cmd, d time.Duration) error {
	done := make(chan error, 1)
	go func() { done <- cmd.Wait() }()
	select {
	case err := <-done:
		if err != nil {
			return fmt.Errorf("el panel se cerró al abrir: %w", err)
		}
		return nil
	case <-time.After(d):
		return nil
	}
}

type envMap map[string]string

func (e envMap) has(k string) bool { return e[k] != "" }

func (e envMap) list() []string {
	res := make([]string, 0, len(e))
	for k, v := range e {
		res = append(res, k+"="+v)
	}
	return res
}

// sessionEnv toma el entorno del proceso y le suma el de la sesión de
// systemd: al arrancar el PC el daemon puede iniciar antes de que Hyprland
// exporte WAYLAND_DISPLAY y HYPRLAND_INSTANCE_SIGNATURE.
func sessionEnv() envMap {
	env := envMap{}
	for _, kv := range os.Environ() {
		if k, v, ok := strings.Cut(kv, "="); ok {
			env[k] = v
		}
	}
	out, err := exec.Command("systemctl", "--user", "show-environment").Output()
	if err != nil {
		return env
	}
	for _, line := range strings.Split(string(out), "\n") {
		k, v, ok := strings.Cut(line, "=")
		if !ok {
			continue
		}
		switch k {
		case "WAYLAND_DISPLAY", "DISPLAY", "HYPRLAND_INSTANCE_SIGNATURE", "XDG_CURRENT_DESKTOP",
			"XDG_SESSION_TYPE", "DBUS_SESSION_BUS_ADDRESS":
			env[k] = v
		}
	}
	return env
}
