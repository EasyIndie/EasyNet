package main

import (
	"context"
	"encoding/json"
	"io"
	"os"
	"os/signal"
	"strconv"
	"syscall"
	"time"

	"github.com/EasyIndie/EasyNet/controller/internal/inventory"
	"github.com/EasyIndie/EasyNet/controller/internal/sshtransport"
)

const usage = "easynet-controller --version | --state-dir ABSOLUTE init | target list | target add --expected-generation N | target update ID --expected-generation N | target remove ID --expected-generation N | ssh observe ID --expected-generation N [--timeout D] | ssh probe ID --expected-generation N --credential-ref REF --expected-host-key-sha256 SHA256:PIN --confirm-host-key --agent-socket ABSOLUTE --agent-key-sha256 SHA256:PIN --allow-agent-confirmation [--timeout D]\n"

func run(args []string, out, errOut io.Writer) int { return runInput(args, os.Stdin, out, errOut) }
func runInput(args []string, in io.Reader, out, errOut io.Writer) int {
	if len(args) == 1 && args[0] == "--version" {
		if _, e := io.WriteString(out, "easynet-controller development\n"); e != nil {
			return 1
		}
		return 0
	}
	fail := func(err error) int { _, _ = io.WriteString(errOut, inventory.Code(err)+"\n"); return 1 }
	bad := func() int { _, _ = io.WriteString(errOut, usage); return 2 }
	if len(args) < 3 || args[0] != "--state-dir" {
		return bad()
	}
	path := args[1]
	command := args[2:]
	if len(command) > 0 && command[0] == "ssh" {
		return runSSH(path, command[1:], out, errOut)
	}
	var snapshot inventory.Snapshot
	var err error
	mutation := false
	switch {
	case len(command) == 1 && command[0] == "init":
		mutation = true
		snapshot, err = inventory.Init(path)
	case len(command) == 2 && command[0] == "target" && command[1] == "list":
		snapshot, err = inventory.List(path)
	default:
		if len(command) < 4 || command[0] != "target" {
			return bad()
		}
		action := command[1]
		id := ""
		offset := 2
		if action == "update" || action == "remove" {
			if len(command) < 5 {
				return bad()
			}
			id = command[2]
			offset = 3
			if !inventory.ValidID(id) {
				return fail(inventory.Invalid)
			}
		} else if action != "add" {
			return bad()
		}
		if len(command) != offset+2 || command[offset] != "--expected-generation" {
			return bad()
		}
		number := command[offset+1]
		expected, e := strconv.ParseInt(number, 10, 64)
		if e != nil || expected < 0 || expected > inventory.MaxGeneration || strconv.FormatInt(expected, 10) != number {
			return fail(inventory.Invalid)
		}
		var target inventory.Target
		if action != "remove" {
			target, e = inventory.DecodeTarget(in)
			if e != nil {
				return fail(e)
			}
			if action == "add" {
				id = target.ID
			}
		}
		mutation = true
		snapshot, err = inventory.Mutate(path, action, id, target, expected)
	}
	if err != nil {
		return fail(err)
	}
	data, err := snapshot.Canonical()
	if err != nil {
		if mutation {
			return fail(inventory.CommitUnknown)
		}
		return fail(err)
	}
	data = append(data, '\n')
	n, err := out.Write(data)
	if err != nil || n != len(data) {
		if mutation {
			return fail(inventory.CommitUnknown)
		}
		return fail(inventory.Storage)
	}
	return 0
}

// Signals are installed only for SSH. Inventory stdin retains its normal Ctrl-C behavior.
func runSSH(path string, args []string, out, errOut io.Writer) int {
	fail := func(e error) int { _, _ = io.WriteString(errOut, sshtransport.Code(e)+"\n"); return 1 }
	if len(args) < 2 || (args[0] != "observe" && args[0] != "probe") || !inventory.ValidID(args[1]) {
		return fail(sshtransport.Invalid)
	}
	action, id := args[0], args[1]
	flags := map[string]string{}
	bools := map[string]bool{"--confirm-host-key": true, "--allow-agent-confirmation": true}
	for i := 2; i < len(args); i++ {
		k := args[i]
		if _, ok := flags[k]; ok {
			return fail(sshtransport.Invalid)
		}
		switch k {
		case "--expected-generation", "--timeout":
		case "--credential-ref", "--expected-host-key-sha256", "--confirm-host-key", "--agent-socket", "--agent-key-sha256", "--allow-agent-confirmation":
			if action != "probe" {
				return fail(sshtransport.Invalid)
			}
		default:
			return fail(sshtransport.Invalid)
		}
		if bools[k] {
			flags[k] = "true"
		} else {
			i++
			if i >= len(args) {
				return fail(sshtransport.Invalid)
			}
			flags[k] = args[i]
		}
	}
	number, ok := flags["--expected-generation"]
	if !ok {
		return fail(sshtransport.Invalid)
	}
	gen, e := strconv.ParseInt(number, 10, 64)
	if e != nil || gen < 0 || gen > inventory.MaxGeneration || strconv.FormatInt(gen, 10) != number {
		return fail(sshtransport.Invalid)
	}
	timeout := sshtransport.DefaultTimeout
	if v, ok := flags["--timeout"]; ok {
		timeout, e = time.ParseDuration(v)
		if e != nil || timeout <= 0 || timeout > sshtransport.MaxTimeout {
			return fail(sshtransport.Invalid)
		}
	}
	if action == "probe" {
		for _, k := range []string{"--credential-ref", "--expected-host-key-sha256", "--confirm-host-key", "--agent-socket", "--agent-key-sha256", "--allow-agent-confirmation"} {
			if flags[k] == "" {
				return fail(sshtransport.Invalid)
			}
		}
	}
	target, e := sshtransport.Bind(path, id, gen, timeout)
	if e != nil {
		return fail(e)
	}
	ctx, cancel := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	defer cancel()
	var result any
	if action == "observe" {
		result, e = sshtransport.Observe(ctx, target)
	} else {
		result, e = sshtransport.Probe(ctx, sshtransport.ProbeRequest{Target: target, CredentialRef: flags["--credential-ref"], ExpectedHostKeySHA256: flags["--expected-host-key-sha256"], ConfirmHostKey: flags["--confirm-host-key"] == "true", AgentSocket: flags["--agent-socket"], AgentKeySHA256: flags["--agent-key-sha256"], AllowAgentConfirmation: flags["--allow-agent-confirmation"] == "true"})
	}
	if e != nil {
		return fail(e)
	}
	data, e := json.Marshal(result)
	if e != nil {
		if action == "probe" {
			return fail(sshtransport.Unknown)
		}
		return fail(sshtransport.Output)
	}
	data = append(data, '\n')
	n, e := out.Write(data)
	if e != nil || n != len(data) {
		if action == "probe" {
			return fail(sshtransport.Unknown)
		}
		return fail(sshtransport.Output)
	}
	return 0
}

func main() {
	// Report an output failure after a possible commit, including a closed fd 1 pipe.
	signal.Ignore(syscall.SIGPIPE)
	os.Exit(run(os.Args[1:], os.Stdout, os.Stderr))
}
