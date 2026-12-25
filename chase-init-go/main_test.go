package main

import "testing"

// La sugerencia por RAM es la decision que el init reducido
// tomara encima del kernel propio con la RAM que le entregue
// la llamada 14 (selector 0, MiB usable); en el anfitrion de
// desarrollo esa misma cifra sale de /proc/meminfo. Los
// umbrales son los de Lucas: nada precargado, segun equipo.
func TestSugerenciaModeloPorRAM(t *testing.T) {
	casos := []struct {
		ramMiB int
		quiere string
	}{
		{0, "RAM desconocida"},
		{198, "equipo humilde"}, // QEMU del kernel propio hoy
		{2047, "equipo humilde"},
		{2048, "modelo local pequeno"},
		{4095, "modelo local pequeno"},
		{4096, "modelo local mediano"},
		{8191, "modelo local mediano"},
		{8192, "modelo local grande"},
		{16384, "modelo local grande"},
	}
	for _, c := range casos {
		got := sugerenciaModelo(c.ramMiB)
		if len(got) < len(c.quiere) || got[:len(c.quiere)] != c.quiere {
			t.Errorf("sugerenciaModelo(%d) = %q, queria prefijo %q", c.ramMiB, got, c.quiere)
		}
	}
}
