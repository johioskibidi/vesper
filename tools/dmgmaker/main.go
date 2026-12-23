// vsp-dmg: cross-platform DMG helper used by the Vesper packager.
// Usage: vsp-dmg -name "Vesper Engine" -out Vesper.dmg -source path/to/Vesper.app
package main

import (
	"flag"
	"fmt"
	"os"
	"path/filepath"

	"github.com/leaanthony/dmg/dmg"
)

func main() {
	name := flag.String("name", "Vesper App", "volume name")
	out := flag.String("out", "app.dmg", "output .dmg path")
	source := flag.String("source", "", "source .app directory")
	flag.Parse()
	if *source == "" {
		fmt.Fprintln(os.Stderr, "vsp-dmg: -source is required")
		os.Exit(2)
	}
	absOut, err := filepath.Abs(*out)
	if err != nil {
		fmt.Fprintln(os.Stderr, "vsp-dmg:", err)
		os.Exit(1)
	}
	appName := filepath.Base(*source)
	opts := dmg.Options{
		VolumeName:             *name,
		OutputPath:             absOut,
		Files:                  map[string]string{appName: *source},
		AddApplicationsSymlink: true,
		Backend:                dmg.BackendNative,
		Format:                 dmg.FormatUDZO,
	}
	if err := dmg.Build(opts); err != nil {
		fmt.Fprintln(os.Stderr, "vsp-dmg:", err)
		os.Exit(1)
	}
	fmt.Println(absOut)
}
