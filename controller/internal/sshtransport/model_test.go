package sshtransport

import (
	"context"
	"strings"
	"testing"
	"time"

	"github.com/EasyIndie/EasyNet/controller/internal/inventory"
)

func sampleTarget() TargetSnapshot {
	return TargetSnapshot{Target: inventory.Target{ID: "fixture", Kind: "ExistingServer", SSH: inventory.SSH{Host: "127.0.0.1", Port: 22, User: "fixture"}, CredentialRef: "cred_fixture", Privilege: inventory.Privilege{Mode: "effective-root"}}, Generation: 7}
}
func TestStrictUID(t *testing.T) {
	for _, s := range []string{"0\n", "1\n", "4294967295\n"} {
		if _, e := parseUID(s, ""); e != nil {
			t.Fatal(s, e)
		}
	}
	for _, s := range []string{"", "0", "00\n", "01\n", "+1\n", "-1\n", " 1\n", "1 \n", "1\r\n", "1\n2\n", "1\n\n", "4294967296\n"} {
		if _, e := parseUID(s, ""); e != Unknown {
			t.Fatalf("accepted %q", s)
		}
	}
	if _, e := parseUID("0\n", "warning"); e != Unknown {
		t.Fatal(e)
	}
}
func TestRequestBoundaries(t *testing.T) {
	pin := "SHA256:" + strings.Repeat("A", 43)
	if !ValidFingerprint(pin) {
		t.Fatal("canonical pin")
	}
	for _, s := range []string{"", pin + "=", strings.Replace(pin, "SHA256:", "sha256:", 1), pin[:len(pin)-1] + "B"} {
		if ValidFingerprint(s) {
			t.Fatal("accepted malformed pin")
		}
	}
	r := ProbeRequest{Target: sampleTarget(), CredentialRef: "cred_fixture", ExpectedHostKeySHA256: pin, ConfirmHostKey: true, AgentSocket: "/private/tmp/fixture/socket", AgentKeySHA256: pin, AllowAgentConfirmation: true}
	if e := r.validate(); e != nil {
		t.Fatal(e)
	}
	for _, change := range []func(*ProbeRequest){func(r *ProbeRequest) { r.ConfirmHostKey = false }, func(r *ProbeRequest) { r.AllowAgentConfirmation = false }, func(r *ProbeRequest) { r.AgentSocket = "relative" }, func(r *ProbeRequest) { r.AgentSocket = "/a/../b" }, func(r *ProbeRequest) { r.AgentKeySHA256 = "bad" }, func(r *ProbeRequest) { r.Target.Timeout = MaxTimeout + 1 }, func(r *ProbeRequest) { r.Target.Generation = -1 }} {
		bad := r
		change(&bad)
		if _, e := Probe(context.Background(), bad); e != Invalid {
			t.Fatal(e)
		}
	}
	bad := r
	bad.CredentialRef = "cred_other"
	if _, e := Probe(context.Background(), bad); e != ReferenceMismatch {
		t.Fatal(e)
	}
	ctx, cancel := context.WithTimeout(context.Background(), time.Millisecond)
	defer cancel()
	bounded, done := operationContext(ctx, sampleTarget())
	defer done()
	a, _ := ctx.Deadline()
	b, _ := bounded.Deadline()
	if !a.Equal(b) {
		t.Fatal("caller deadline lost")
	}
}
