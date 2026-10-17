package main

import (
	"io"
	"os"
	"os/signal"
	"strconv"
	"syscall"

	"github.com/EasyIndie/EasyNet/controller/internal/inventory"
)

const usage = "easynet-controller --version | --state-dir ABSOLUTE init | target list | target add --expected-generation N | target update ID --expected-generation N | target remove ID --expected-generation N\n"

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
func main() {
	// Report an output failure after a possible commit, including a closed fd 1 pipe.
	signal.Ignore(syscall.SIGPIPE)
	os.Exit(run(os.Args[1:], os.Stdout, os.Stderr))
}
