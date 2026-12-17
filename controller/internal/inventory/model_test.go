package inventory

import (
	"bytes"
	"strings"
	"testing"
)

const targetJSON = `{"id":"alpha","kind":"ExistingServer","ssh":{"host":"example.com","port":22,"user":"root"},"credentialRef":"cred_demo","privilege":{"mode":"effective-root"}}`

func exampleTarget(t *testing.T) Target {
	t.Helper()
	v, e := DecodeTarget(strings.NewReader(targetJSON))
	if e != nil {
		t.Fatal(e)
	}
	return v
}
func TestStrictTarget(t *testing.T) {
	good := []string{targetJSON, strings.Replace(targetJSON, `"effective-root"`, `"sudo","sudoPolicy":"noninteractive-root"`, 1), strings.Replace(targetJSON, "example.com", "192.0.2.1", 1)}
	for _, b := range good {
		if _, e := DecodeTarget(strings.NewReader(b)); e != nil {
			t.Fatalf("positive: %v", e)
		}
	}
	bad := []string{
		"null", targetJSON + " {}", strings.Replace(targetJSON, `"id"`, `"Id"`, 1), strings.Replace(targetJSON, `"host"`, `"HOST"`, 1), strings.Replace(targetJSON, `"credentialRef"`, `"credentialREF"`, 1), strings.Replace(targetJSON, `"id":"alpha"`, `"id":"alpha","\\u0069d":"beta"`, 1),
		strings.Replace(targetJSON, `"host":"example.com"`, `"host":"example.com","host":"example.com"`, 1),
		strings.Replace(targetJSON, `"port":22`, `"port":22.0`, 1), strings.Replace(targetJSON, `"port":22`, `"port":2.2e1`, 1),
		strings.Replace(targetJSON, `"port":22`, `"port":null`, 1), strings.Replace(targetJSON, `"port":22,`, "", 1),
		strings.Replace(targetJSON, `"kind":"ExistingServer"`, `"kind":"CloudServer"`, 1),
		strings.Replace(targetJSON, `"mode":"effective-root"`, `"mode":"effective-root","sudoPolicy":""`, 1),
		strings.Replace(targetJSON, `"id":"alpha"`, `"id":"alpha","secret":"redacted"`, 1),
		strings.Replace(targetJSON, "example.com", "010.0.0.1", 1), strings.Replace(targetJSON, "example.com", "0x7f.0.0.1", 1), strings.Replace(targetJSON, "example.com", "localhost", 1),
		strings.Replace(targetJSON, "example.com", "::1", 1), strings.Replace(targetJSON, "cred_demo", "/private/key", 1),
		strings.Replace(targetJSON, "alpha", `alpha\n`, 1), string([]byte{0xff}), strings.Repeat(" ", MaxInput) + targetJSON,
	}
	// Escaped duplicate keys must normalize before comparison.
	bad = append(bad, strings.Replace(targetJSON, `"id":"alpha"`, `"id":"alpha","\u0069d":"beta"`, 1))
	for i, b := range bad {
		if _, e := DecodeTarget(strings.NewReader(b)); e == nil {
			t.Fatalf("negative %d accepted", i)
		}
	}
}
func TestSnapshotCanonicalAndGeneration(t *testing.T) {
	a := exampleTarget(t)
	s := Snapshot{1, 0, []Target{a}}
	b, e := s.Canonical()
	if e != nil {
		t.Fatal(e)
	}
	if _, e = decodeSnapshot(b); e != nil {
		t.Fatal(e)
	}
	for _, bad := range [][]byte{append([]byte(" "), b...), bytes.Replace(b, []byte(`"schemaVersion":1`), []byte(`"schemaVersion":2`), 1), bytes.Replace(b, []byte(`"generation":0`), []byte(`"generation":0.0`), 1)} {
		if _, e := decodeSnapshot(bad); e == nil {
			t.Fatal("noncanonical or future accepted")
		}
	}
	s.Generation = MaxGeneration
	if _, e := change(s, "remove", a.ID, Target{}, MaxGeneration); e != Refused {
		t.Fatalf("overflow: %v", e)
	}
	s.Generation = 0
	if _, e := change(s, "remove", a.ID, Target{}, 1); e != Conflict {
		t.Fatalf("CAS: %v", e)
	}
	if _, e := change(s, "update", a.ID, a, 0); e != Refused {
		t.Fatalf("identical: %v", e)
	}
	s.Targets = append(s.Targets, a)
	if _, e := s.Canonical(); e == nil {
		t.Fatal("duplicate accepted")
	}
}
