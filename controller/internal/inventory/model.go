// Package inventory stores local bookkeeping only; it grants no remote trust.
package inventory

import (
	"bytes"
	"encoding/json"
	"errors"
	"io"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"unicode/utf8"
)

const MaxGeneration int64 = 1<<63 - 2
const MaxSnapshot = 1 << 20
const MaxInput = 64 << 10

// Error is a fixed public code. Never wrap raw storage or input errors.
type Error string

func (e Error) Error() string { return string(e) }

const (
	Invalid       Error = "invalid-input"
	Unsupported   Error = "unsupported-platform"
	UnsafePath    Error = "unsafe-state-path"
	Recovery      Error = "recovery-required"
	InvalidStore  Error = "invalid-inventory"
	Conflict      Error = "generation-conflict"
	Refused       Error = "mutation-refused"
	Storage       Error = "storage-failure"
	Busy          Error = "inventory-busy"
	CommitUnknown Error = "commit-unknown"
)

func Code(err error) string {
	var e Error
	if errors.As(err, &e) {
		return string(e)
	}
	return string(Storage)
}

type SSH struct {
	Host string `json:"host"`
	Port int    `json:"port"`
	User string `json:"user"`
}
type Privilege struct {
	Mode       string `json:"mode"`
	SudoPolicy string `json:"sudoPolicy,omitempty"`
}
type Target struct {
	ID            string    `json:"id"`
	Kind          string    `json:"kind"`
	SSH           SSH       `json:"ssh"`
	CredentialRef string    `json:"credentialRef"`
	Privilege     Privilege `json:"privilege"`
}
type Snapshot struct {
	SchemaVersion int      `json:"schemaVersion"`
	Generation    int64    `json:"generation"`
	Targets       []Target `json:"targets"`
}

var identifier = regexp.MustCompile(`\A[A-Za-z][A-Za-z0-9_-]{0,63}\z`)
var credential = regexp.MustCompile(`\Acred_[A-Za-z0-9_-]{1,64}\z`)
var account = regexp.MustCompile(`\A[a-z_][a-z0-9_-]{0,31}\z`)
var label = regexp.MustCompile(`\A[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?\z`)
var numeric = regexp.MustCompile(`\A(?:[0-9]*|0[xX][A-Fa-f0-9]+)\z`)
var octet = regexp.MustCompile(`\A(?:0|[1-9][0-9]{0,2})\z`)

func ValidID(id string) bool { return identifier.MatchString(id) }
func validHost(host string) bool {
	parts := strings.Split(host, ".")
	allNumeric := true
	for _, p := range parts {
		allNumeric = allNumeric && numeric.MatchString(p)
	}
	if allNumeric {
		if len(parts) != 4 {
			return false
		}
		for _, p := range parts {
			n, e := strconv.Atoi(p)
			if !octet.MatchString(p) || e != nil || n > 255 {
				return false
			}
		}
		return true
	}
	if len(host) > 253 || len(parts) < 2 {
		return false
	}
	for _, p := range parts {
		if !label.MatchString(p) {
			return false
		}
	}
	return true
}
func (t Target) Validate() error {
	if !ValidID(t.ID) || t.Kind != "ExistingServer" || !validHost(t.SSH.Host) || t.SSH.Port < 1 || t.SSH.Port > 65535 || !account.MatchString(t.SSH.User) || !credential.MatchString(t.CredentialRef) {
		return Invalid
	}
	if t.Privilege.Mode == "effective-root" && t.Privilege.SudoPolicy == "" {
		return nil
	}
	if t.Privilege.Mode == "sudo" && t.Privilege.SudoPolicy == "noninteractive-root" {
		return nil
	}
	return Invalid
}

// scanValue checks decoded key identity before struct decoding (including escaped duplicates).
func scanValue(d *json.Decoder) error {
	tok, e := d.Token()
	if e != nil || tok == nil {
		return Invalid
	}
	delim, ok := tok.(json.Delim)
	if !ok {
		if n, ok := tok.(json.Number); ok {
			if _, e := strconv.ParseInt(string(n), 10, 64); e != nil {
				return Invalid
			}
		}
		return nil
	}
	switch delim {
	case '{':
		seen := map[string]bool{}
		for d.More() {
			k, e := d.Token()
			key, ok := k.(string)
			if e != nil || !ok || seen[key] {
				return Invalid
			}
			seen[key] = true
			if e := scanValue(d); e != nil {
				return e
			}
		}
	case '[':
		for d.More() {
			if e := scanValue(d); e != nil {
				return e
			}
		}
	default:
		return Invalid
	}
	end, e := d.Token()
	if e != nil || (delim == '{' && end != json.Delim('}')) || (delim == '[' && end != json.Delim(']')) {
		return Invalid
	}
	return nil
}
func strict(data []byte, dst any) error {
	if !utf8.Valid(data) {
		return Invalid
	}
	d := json.NewDecoder(bytes.NewReader(data))
	d.UseNumber()
	if e := scanValue(d); e != nil {
		return Invalid
	}
	if _, e := d.Token(); e != io.EOF {
		return Invalid
	}
	d = json.NewDecoder(bytes.NewReader(data))
	d.DisallowUnknownFields()
	if d.Decode(dst) != nil {
		return Invalid
	}
	return nil
}
func exactKeys(object map[string]json.RawMessage, keys ...string) bool {
	if len(object) != len(keys) {
		return false
	}
	for _, key := range keys {
		if _, ok := object[key]; !ok {
			return false
		}
	}
	return true
}
func DecodeTarget(r io.Reader) (Target, error) {
	var t Target
	b, e := io.ReadAll(io.LimitReader(r, MaxInput+1))
	if e != nil || len(b) > MaxInput {
		return t, Invalid
	}
	if strict(b, &t) != nil {
		return t, Invalid
	}
	// A roundtrip key check also enforces required fields and privilege's variant shape.
	var shape map[string]json.RawMessage
	_ = json.Unmarshal(b, &shape)
	if !exactKeys(shape, "id", "kind", "ssh", "credentialRef", "privilege") {
		return t, Invalid
	}
	var ssh, priv map[string]json.RawMessage
	_ = json.Unmarshal(shape["ssh"], &ssh)
	_ = json.Unmarshal(shape["privilege"], &priv)
	if !exactKeys(ssh, "host", "port", "user") || !(exactKeys(priv, "mode") || exactKeys(priv, "mode", "sudoPolicy")) {
		return t, Invalid
	}
	if t.Privilege.Mode == "effective-root" && len(priv) != 1 || t.Privilege.Mode == "sudo" && len(priv) != 2 {
		return t, Invalid
	}
	return t, t.Validate()
}
func (s Snapshot) Canonical() ([]byte, error) {
	if s.SchemaVersion != 1 || s.Generation < 0 || s.Generation > MaxGeneration || s.Targets == nil || len(s.Targets) > 128 {
		return nil, Invalid
	}
	for i, t := range s.Targets {
		if t.Validate() != nil || i > 0 && s.Targets[i-1].ID >= t.ID {
			return nil, Invalid
		}
	}
	b, e := json.Marshal(s)
	if e != nil || len(b) > MaxSnapshot {
		return nil, Invalid
	}
	return b, nil
}
func decodeSnapshot(b []byte) (Snapshot, error) {
	var s Snapshot
	if strict(b, &s) != nil {
		return s, InvalidStore
	}
	canonical, e := s.Canonical()
	if e != nil || !bytes.Equal(b, canonical) {
		return s, InvalidStore
	}
	return s, nil
}
func change(s Snapshot, action, id string, target Target, expected int64) (Snapshot, error) {
	if expected < 0 || expected > MaxGeneration {
		return s, Invalid
	}
	if s.Generation != expected {
		return s, Conflict
	}
	if s.Generation == MaxGeneration {
		return s, Refused
	}
	pos := sort.Search(len(s.Targets), func(i int) bool { return s.Targets[i].ID >= id })
	exists := pos < len(s.Targets) && s.Targets[pos].ID == id
	switch action {
	case "add":
		if exists || len(s.Targets) == 128 {
			return s, Refused
		}
		s.Targets = append(s.Targets, Target{})
		copy(s.Targets[pos+1:], s.Targets[pos:])
		s.Targets[pos] = target
	case "update":
		if !exists || target.ID != id || target == s.Targets[pos] {
			return s, Refused
		}
		s.Targets[pos] = target
	case "remove":
		if !exists {
			return s, Refused
		}
		s.Targets = append(s.Targets[:pos], s.Targets[pos+1:]...)
	default:
		return s, Invalid
	}
	s.Generation++
	return s, nil
}
