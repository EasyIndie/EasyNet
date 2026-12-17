// Package state resolves the local state layout of the management app.
//
//	<root>/inventory/      SQLite server inventory (owned by package inventory)
//	<root>/known_hosts     trusted SSH host keys (OpenSSH format)
//	<root>/profiles/<id>/  client configs fetched from a server
package state

import (
	"errors"
	"os"
	"path/filepath"
)

type Dirs struct{ Root string }

// Resolve picks the state root: explicit flag, then $EASYNET_HOME, then the
// per-user config directory (~/Library/Application Support/EasyNet on macOS).
func Resolve(flag string) (Dirs, error) {
	root := flag
	if root == "" {
		root = os.Getenv("EASYNET_HOME")
	}
	if root == "" {
		base, err := os.UserConfigDir()
		if err != nil {
			return Dirs{}, err
		}
		root = filepath.Join(base, "EasyNet")
	}
	if !filepath.IsAbs(root) {
		return Dirs{}, errors.New("state directory must be an absolute path")
	}
	return Dirs{Root: filepath.Clean(root)}, nil
}

func (d Dirs) Inventory() string        { return filepath.Join(d.Root, "inventory") }
func (d Dirs) KnownHosts() string       { return filepath.Join(d.Root, "known_hosts") }
func (d Dirs) Profile(id string) string { return filepath.Join(d.Root, "profiles", id) }

// EnsureRoot creates the root (0700) if missing and refuses group/other access.
func (d Dirs) EnsureRoot() error {
	if err := os.MkdirAll(d.Root, 0o700); err != nil {
		return err
	}
	st, err := os.Stat(d.Root)
	if err != nil {
		return err
	}
	if st.Mode().Perm()&0o077 != 0 {
		return errors.New("state directory " + d.Root + " must not be accessible by group/others (chmod 700)")
	}
	return nil
}

// WritePrivate writes data to path with mode 0600, creating parent dirs 0700.
func WritePrivate(path string, data []byte) error {
	if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
		return err
	}
	tmp, err := os.CreateTemp(filepath.Dir(path), ".tmp-*")
	if err != nil {
		return err
	}
	defer os.Remove(tmp.Name())
	if err := tmp.Chmod(0o600); err != nil {
		tmp.Close()
		return err
	}
	if _, err := tmp.Write(data); err != nil {
		tmp.Close()
		return err
	}
	if err := tmp.Close(); err != nil {
		return err
	}
	return os.Rename(tmp.Name(), path)
}
