// Command easynet-controller manages the user's own VPS from their computer:
// inventory, SSH trust, read-only preflight, remote deployment of the existing
// Bash tool, client config fetch and a local client engine.
package main

import (
	"bufio"
	"bytes"
	"context"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"os/signal"
	"path/filepath"
	"regexp"
	"strings"
	"syscall"
	"text/tabwriter"

	"github.com/EasyIndie/EasyNet/controller/internal/deploy"
	"github.com/EasyIndie/EasyNet/controller/internal/engine"
	"github.com/EasyIndie/EasyNet/controller/internal/inventory"
	"github.com/EasyIndie/EasyNet/controller/internal/remote"
	"github.com/EasyIndie/EasyNet/controller/internal/state"
)

const version = "0.1.0-dev"

const usage = `usage: easynet-controller [--state-dir DIR] COMMAND

Servers
  server add NAME --host HOST [--port 22] [--user root]
  server list
  server remove NAME
  server trust NAME [--fingerprint SHA256:...] [--yes]
  server check NAME                 read-only preflight

Deploy and operate (runs the EasyNet Bash tool on the server as root)
  deploy NAME --env FILE --profile compat|balanced|strict [--source DIR] [--yes]
  status NAME
  logs NAME [SERVICE]
  restart NAME SERVICE|all

Client
  profile fetch NAME                fetch generated client configs
  connect NAME [--engine sing-box] [--port 7890]

State defaults to ~/Library/Application Support/EasyNet (override: $EASYNET_HOME).
`

type app struct {
	in          *bufio.Reader
	out, errOut io.Writer
	dirs        state.Dirs
	ctx         context.Context
}

func main() {
	ctx, cancel := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	code := run(ctx, os.Args[1:], os.Stdin, os.Stdout, os.Stderr)
	cancel()
	os.Exit(code)
}

func run(ctx context.Context, args []string, in io.Reader, out, errOut io.Writer) int {
	if len(args) == 1 && (args[0] == "--version" || args[0] == "version") {
		fmt.Fprintln(out, "easynet-controller", version)
		return 0
	}
	stateFlag := ""
	if len(args) >= 2 && args[0] == "--state-dir" {
		stateFlag, args = args[1], args[2:]
	}
	if len(args) == 0 || args[0] == "help" || args[0] == "-h" || args[0] == "--help" {
		fmt.Fprint(out, usage)
		return 0
	}
	dirs, err := state.Resolve(stateFlag)
	if err != nil {
		fmt.Fprintln(errOut, "error:", err)
		return 2
	}
	a := &app{in: bufio.NewReader(in), out: out, errOut: errOut, dirs: dirs, ctx: ctx}
	if err := a.dispatch(args); err != nil {
		var u usageError
		if errors.As(err, &u) {
			fmt.Fprintf(errOut, "error: %s\n\n%s", u, usage)
			return 2
		}
		fmt.Fprintln(errOut, "error:", describe(err))
		return 1
	}
	return 0
}

type usageError string

func (u usageError) Error() string { return string(u) }

func (a *app) dispatch(args []string) error {
	cmd, rest := args[0], args[1:]
	sub := ""
	if (cmd == "server" || cmd == "profile") && len(rest) > 0 {
		sub, rest = rest[0], rest[1:]
	}
	switch cmd + " " + sub {
	case "server add":
		return a.serverAdd(rest)
	case "server list":
		return a.serverList(rest)
	case "server remove":
		return a.serverRemove(rest)
	case "server trust":
		return a.serverTrust(rest)
	case "server check":
		return a.serverCheck(rest)
	case "deploy ":
		return a.deploy(rest)
	case "status ", "logs ", "restart ":
		return a.ops(cmd, rest)
	case "profile fetch":
		return a.profileFetch(rest)
	case "connect ":
		return a.connect(rest)
	}
	return usageError("unknown command: " + strings.TrimSpace(cmd+" "+sub))
}

// parse splits "NAME [flags] [extra...]" and parses flags with fs.
func parse(fs *flag.FlagSet, args []string) (string, []string, error) {
	fs.SetOutput(io.Discard)
	if len(args) == 0 || strings.HasPrefix(args[0], "-") {
		return "", nil, usageError(fs.Name() + ": missing server NAME")
	}
	name := args[0]
	if !inventory.ValidID(name) {
		return "", nil, usageError("invalid NAME (letters, digits, - and _; must start with a letter)")
	}
	if err := fs.Parse(args[1:]); err != nil {
		return "", nil, usageError(fs.Name() + ": " + err.Error())
	}
	return name, fs.Args(), nil
}

// ---- inventory ----

func (a *app) snapshot() (inventory.Snapshot, error) {
	path := a.dirs.Inventory()
	if _, err := os.Lstat(path); errors.Is(err, os.ErrNotExist) {
		if err := a.dirs.EnsureRoot(); err != nil {
			return inventory.Snapshot{}, err
		}
		return inventory.Init(path)
	}
	return inventory.List(path)
}

func (a *app) server(name string) (inventory.Target, error) {
	s, err := a.snapshot()
	if err != nil {
		return inventory.Target{}, err
	}
	for _, t := range s.Targets {
		if t.ID == name {
			return t, nil
		}
	}
	return inventory.Target{}, fmt.Errorf("no server named %q (see `server list`)", name)
}

func (a *app) serverAdd(args []string) error {
	fs := flag.NewFlagSet("server add", flag.ContinueOnError)
	host := fs.String("host", "", "")
	port := fs.Int("port", 22, "")
	user := fs.String("user", "root", "")
	name, extra, err := parse(fs, args)
	if err != nil {
		return err
	}
	if *host == "" || len(extra) > 0 {
		return usageError("server add NAME --host HOST [--port N] [--user U]")
	}
	t := inventory.Target{ID: name, Kind: "ExistingServer", SSH: inventory.SSH{Host: *host, Port: *port, User: *user}, CredentialRef: "cred_agent"}
	if *user == "root" {
		t.Privilege = inventory.Privilege{Mode: "effective-root"}
	} else {
		t.Privilege = inventory.Privilege{Mode: "sudo", SudoPolicy: "noninteractive-root"}
	}
	if t.Validate() != nil {
		return errors.New("invalid server: HOST must be a DNS name or IPv4 address, port 1-65535, USER a POSIX login name")
	}
	s, err := a.snapshot()
	if err != nil {
		return err
	}
	if _, err := inventory.Mutate(a.dirs.Inventory(), "add", name, t, s.Generation); err != nil {
		return err
	}
	fmt.Fprintf(a.out, "added %s (%s@%s:%d)\nnext: easynet-controller server trust %s\n", name, *user, *host, *port, name)
	return nil
}

func (a *app) serverList(args []string) error {
	if len(args) != 0 {
		return usageError("server list takes no arguments")
	}
	s, err := a.snapshot()
	if err != nil {
		return err
	}
	if len(s.Targets) == 0 {
		fmt.Fprintln(a.out, "no servers yet: easynet-controller server add NAME --host HOST")
		return nil
	}
	w := tabwriter.NewWriter(a.out, 0, 2, 2, ' ', 0)
	fmt.Fprintln(w, "NAME\tHOST\tPORT\tUSER\tPROFILE")
	for _, t := range s.Targets {
		prof := "-"
		if (engine.Profile{Dir: a.dirs.Profile(t.ID)}).Has(engine.SingBox) {
			prof = "fetched"
		}
		fmt.Fprintf(w, "%s\t%s\t%d\t%s\t%s\n", t.ID, t.SSH.Host, t.SSH.Port, t.SSH.User, prof)
	}
	return w.Flush()
}

func (a *app) serverRemove(args []string) error {
	fs := flag.NewFlagSet("server remove", flag.ContinueOnError)
	name, extra, err := parse(fs, args)
	if err != nil {
		return err
	}
	if len(extra) > 0 {
		return usageError("server remove NAME")
	}
	if _, err := a.server(name); err != nil {
		return err
	}
	s, err := a.snapshot()
	if err != nil {
		return err
	}
	if _, err := inventory.Mutate(a.dirs.Inventory(), "remove", name, inventory.Target{}, s.Generation); err != nil {
		return err
	}
	fmt.Fprintf(a.out, "removed %s from the inventory (the server itself is untouched)\n", name)
	return nil
}

// ---- SSH ----

func endpoint(t inventory.Target) remote.Endpoint {
	return remote.Endpoint{Host: t.SSH.Host, Port: t.SSH.Port, User: t.SSH.User}
}

func useSudo(t inventory.Target) bool { return t.Privilege.Mode == "sudo" }

func (a *app) trust() remote.Trust { return remote.Trust{Path: a.dirs.KnownHosts()} }

func (a *app) confirm(question string) bool {
	fmt.Fprintf(a.out, "%s [y/N] ", question)
	line, _ := a.in.ReadString('\n')
	line = strings.ToLower(strings.TrimSpace(line))
	return line == "y" || line == "yes"
}

func (a *app) serverTrust(args []string) error {
	fs := flag.NewFlagSet("server trust", flag.ContinueOnError)
	want := fs.String("fingerprint", "", "")
	yes := fs.Bool("yes", false, "")
	name, extra, err := parse(fs, args)
	if err != nil {
		return err
	}
	if len(extra) > 0 {
		return usageError("server trust NAME [--fingerprint SHA256:...] [--yes]")
	}
	t, err := a.server(name)
	if err != nil {
		return err
	}
	ep := endpoint(t)
	key, err := remote.FetchHostKey(a.ctx, ep)
	if err != nil {
		return fmt.Errorf("could not read host key from %s: %w", ep.Addr(), err)
	}
	fp := remote.Fingerprint(key)
	switch err := a.trust().Check(ep, key); {
	case err == nil:
		fmt.Fprintf(a.out, "%s is already trusted (%s %s)\n", name, key.Type(), fp)
		return nil
	case errors.Is(err, remote.ErrHostKeyChanged):
		return fmt.Errorf("%w\nserver now presents %s %s. If the VPS was rebuilt, remove its line from %s and trust again", remote.ErrHostKeyChanged, key.Type(), fp, a.dirs.KnownHosts())
	case !errors.Is(err, remote.ErrUntrusted):
		return err
	}
	fmt.Fprintf(a.out, "%s (%s) presents host key:\n  %s %s\n", name, ep.Addr(), key.Type(), fp)
	switch remote.UserKnownHosts(ep, key) {
	case nil:
		fmt.Fprintln(a.out, "  matches your ~/.ssh/known_hosts")
	case remote.ErrHostKeyChanged:
		fmt.Fprintln(a.out, "  WARNING: differs from the key in your ~/.ssh/known_hosts")
	default:
		fmt.Fprintln(a.out, "  not in ~/.ssh/known_hosts; compare it with your VPS provider's console")
	}
	switch {
	case *want != "":
		if *want != fp {
			return fmt.Errorf("fingerprint mismatch: expected %s, server presents %s", *want, fp)
		}
	case *yes:
	default:
		if !a.confirm("Trust this key?") {
			return errors.New("not trusted")
		}
	}
	if err := a.dirs.EnsureRoot(); err != nil {
		return err
	}
	if err := a.trust().Add(ep, key); err != nil {
		return err
	}
	fmt.Fprintf(a.out, "trusted. next: easynet-controller server check %s\n", name)
	return nil
}

func (a *app) dial(t inventory.Target) (*remote.Client, error) {
	auth, hint, closeAgent := remote.Auth()
	c, err := remote.Dial(a.ctx, endpoint(t), a.trust(), auth)
	if err != nil {
		closeAgent()
		if hint != "" && !errors.Is(err, remote.ErrUntrusted) && !errors.Is(err, remote.ErrHostKeyChanged) {
			err = fmt.Errorf("%w (%s)", err, hint)
		}
		return nil, err
	}
	return c, nil
}

func (a *app) preflight(c *remote.Client) ([]deploy.Finding, error) {
	out, err := c.Output(a.ctx, "sh -c "+remote.Quote(deploy.PreflightCmd))
	if err != nil {
		return nil, err
	}
	return deploy.Evaluate(out), nil
}

func (a *app) printFindings(fs []deploy.Finding) {
	w := tabwriter.NewWriter(a.out, 0, 2, 2, ' ', 0)
	for _, f := range fs {
		fmt.Fprintf(w, "  %s\t%s\t%s\n", strings.ToUpper(f.Status), f.Name, f.Detail)
	}
	w.Flush()
}

func (a *app) serverCheck(args []string) error {
	fs := flag.NewFlagSet("server check", flag.ContinueOnError)
	name, extra, err := parse(fs, args)
	if err != nil {
		return err
	}
	if len(extra) > 0 {
		return usageError("server check NAME")
	}
	t, err := a.server(name)
	if err != nil {
		return err
	}
	c, err := a.dial(t)
	if err != nil {
		return err
	}
	defer c.Close()
	findings, err := a.preflight(c)
	if err != nil {
		return err
	}
	fmt.Fprintf(a.out, "preflight for %s (read-only):\n", name)
	a.printFindings(findings)
	if deploy.Blocking(findings) {
		return errors.New("server is not ready for deployment")
	}
	return nil
}

// ---- deploy ----

func (a *app) deploy(args []string) error {
	fs := flag.NewFlagSet("deploy", flag.ContinueOnError)
	envPath := fs.String("env", "", "")
	profile := fs.String("profile", "", "")
	source := fs.String("source", "", "")
	yes := fs.Bool("yes", false, "")
	name, extra, err := parse(fs, args)
	if err != nil {
		return err
	}
	if len(extra) > 0 || *envPath == "" || !deploy.ValidProfile(*profile) {
		return usageError("deploy NAME --env FILE --profile compat|balanced|strict [--source DIR] [--yes]")
	}
	t, err := a.server(name)
	if err != nil {
		return err
	}
	env, err := deploy.ReadEnv(*envPath)
	if err != nil {
		return err
	}
	root := *source
	if root == "" {
		wd, _ := os.Getwd()
		if root, err = deploy.FindSource(wd); err != nil {
			return err
		}
	}
	if _, err := os.Stat(filepath.Join(root, "scripts", "deploy.sh")); err != nil {
		return fmt.Errorf("%s does not contain scripts/deploy.sh", root)
	}
	bundle, err := deploy.Bundle(root)
	if err != nil {
		return err
	}

	c, err := a.dial(t)
	if err != nil {
		return err
	}
	defer c.Close()
	findings, err := a.preflight(c)
	if err != nil {
		return err
	}
	a.printFindings(findings)
	if deploy.Blocking(findings) {
		return errors.New("preflight failed; nothing was changed on the server")
	}

	fmt.Fprintf(a.out, `
Plan for %s (%s@%s):
  profile       %s
  source        %s (rev %s, %d KB bundle)
  env keys      %s
  1. replace %s/scripts with the bundle
  2. write %s/.env (mode 600, previous kept as .env.prev)
  3. run scripts/deploy.sh as root via "easynet deploy" (installs packages, services, firewall rules; log kept on the server)
  4. fetch generated client configs into %s
`, name, t.SSH.User, endpoint(t).Addr(), *profile, root, deploy.Revision(root), len(bundle)/1024,
		strings.Join(env.Keys(), " "), deploy.InstallDir, deploy.InstallDir, a.dirs.Profile(name))
	if !*yes && !a.confirm("Apply this plan?") {
		return errors.New("cancelled; nothing was changed on the server")
	}

	sudo := useSudo(t)
	if err := a.runQuiet(c, remote.AsRoot(sudo, deploy.UploadScriptsCmd()), bytes.NewReader(bundle), "upload scripts"); err != nil {
		return err
	}
	if err := a.runQuiet(c, remote.AsRoot(sudo, deploy.UploadEnvCmd()), bytes.NewReader(env.WithProfile(*profile)), "upload .env"); err != nil {
		return err
	}
	fmt.Fprintln(a.out, "running deploy.sh on the server ...")
	code, err := c.Run(a.ctx, remote.AsRoot(sudo, deploy.RunDeployCmd()), nil, a.out, a.errOut)
	if err != nil {
		if a.ctx.Err() != nil {
			return fmt.Errorf("interrupted; deploy.sh may still be running on the server. Check with: easynet-controller logs %s deploy", name)
		}
		return fmt.Errorf("connection lost during deploy (%v); deploy.sh may still be running. Check with: easynet-controller status %s", err, name)
	}
	if code != 0 {
		return fmt.Errorf("deploy.sh exited with %d; see the output above", code)
	}
	fmt.Fprintln(a.out, "deploy finished.")
	return a.fetchProfile(c, t)
}

func (a *app) runQuiet(c *remote.Client, cmd string, stdin io.Reader, what string) error {
	var errOut bytes.Buffer
	code, err := c.Run(a.ctx, cmd, stdin, io.Discard, &errOut)
	if err != nil {
		return fmt.Errorf("%s: %w", what, err)
	}
	if code != 0 {
		return fmt.Errorf("%s failed (exit %d): %s", what, code, strings.TrimSpace(errOut.String()))
	}
	return nil
}

// ---- profile / client ----

func (a *app) fetchProfile(c *remote.Client, t inventory.Target) error {
	sudo := useSudo(t)
	envData, _ := c.Output(a.ctx, remote.AsRoot(sudo, "cat "+deploy.InstallDir+"/.env 2>/dev/null || true"))
	webRoot := deploy.ParseEnv(envData).WebRoot()
	dir := a.dirs.Profile(t.ID)
	var got []string
	for _, name := range deploy.ClientFormats {
		var out, errOut bytes.Buffer
		code, err := c.Run(a.ctx, remote.AsRoot(sudo, deploy.FetchCmd(webRoot, name)), nil, &out, &errOut)
		if err != nil {
			return err
		}
		path := filepath.Join(dir, name)
		if code == 3 {
			os.Remove(path) // drop stale copies of formats the server no longer publishes
			continue
		}
		if code != 0 {
			return fmt.Errorf("fetch %s failed (exit %d): %s", name, code, strings.TrimSpace(errOut.String()))
		}
		if err := state.WritePrivate(path, out.Bytes()); err != nil {
			return err
		}
		got = append(got, name)
	}
	if len(got) == 0 {
		return fmt.Errorf("no client configs found in %s on the server; has deploy completed?", webRoot)
	}
	fmt.Fprintf(a.out, "fetched %s into %s\nnext: easynet-controller connect %s\n", strings.Join(got, ", "), dir, t.ID)
	return nil
}

func (a *app) profileFetch(args []string) error {
	fs := flag.NewFlagSet("profile fetch", flag.ContinueOnError)
	name, extra, err := parse(fs, args)
	if err != nil {
		return err
	}
	if len(extra) > 0 {
		return usageError("profile fetch NAME")
	}
	t, err := a.server(name)
	if err != nil {
		return err
	}
	if err := a.dirs.EnsureRoot(); err != nil {
		return err
	}
	c, err := a.dial(t)
	if err != nil {
		return err
	}
	defer c.Close()
	return a.fetchProfile(c, t)
}

func (a *app) connect(args []string) error {
	fs := flag.NewFlagSet("connect", flag.ContinueOnError)
	engName := fs.String("engine", engine.Default, "")
	port := fs.Int("port", 7890, "")
	name, extra, err := parse(fs, args)
	if err != nil {
		return err
	}
	if len(extra) > 0 || *port < 1 || *port > 65535 {
		return usageError("connect NAME [--engine sing-box] [--port 7890]")
	}
	if _, err := a.server(name); err != nil {
		return err
	}
	eng, err := engine.Get(*engName)
	if err != nil {
		return err
	}
	prof := engine.Profile{Dir: a.dirs.Profile(name)}
	if !prof.Has(eng.Input()) {
		return fmt.Errorf("no %s config for %s; run: easynet-controller profile fetch %s", eng.Input(), name, name)
	}
	src, err := os.ReadFile(prof.Path(eng.Input()))
	if err != nil {
		return err
	}
	cfg, err := eng.Prepare(src, engine.Options{ListenPort: *port})
	if err != nil {
		return err
	}
	runPath := filepath.Join(prof.Dir, "run-"+eng.Name()+".json")
	if err := state.WritePrivate(runPath, cfg); err != nil {
		return err
	}
	if err := eng.Check(a.ctx, runPath); err != nil {
		return err
	}
	fmt.Fprintf(a.out, "%s running: HTTP/SOCKS5 proxy on 127.0.0.1:%d (Ctrl-C to stop)\n", eng.Name(), *port)
	return eng.Run(a.ctx, runPath, a.out, a.errOut)
}

// ---- remote ops ----

var serviceName = regexp.MustCompile(`^[A-Za-z0-9@._-]{1,64}$`)

func (a *app) ops(cmd string, args []string) error {
	fs := flag.NewFlagSet(cmd, flag.ContinueOnError)
	name, extra, err := parse(fs, args)
	if err != nil {
		return err
	}
	switch {
	case cmd == "status" && len(extra) == 0:
	case cmd == "logs" && len(extra) <= 1:
	case cmd == "restart" && len(extra) == 1:
	default:
		return usageError("status NAME | logs NAME [SERVICE] | restart NAME SERVICE|all")
	}
	for _, s := range extra {
		if !serviceName.MatchString(s) {
			return fmt.Errorf("invalid service name %q", s)
		}
	}
	t, err := a.server(name)
	if err != nil {
		return err
	}
	c, err := a.dial(t)
	if err != nil {
		return err
	}
	defer c.Close()
	code, err := c.Run(a.ctx, remote.AsRoot(useSudo(t), deploy.EasynetCmd(append([]string{cmd}, extra...)...)), nil, a.out, a.errOut)
	if err != nil {
		if a.ctx.Err() != nil {
			return nil
		}
		return err
	}
	if code != 0 {
		return fmt.Errorf("easynet %s exited with %d", cmd, code)
	}
	return nil
}

// describe turns fixed inventory error codes into actionable text.
func describe(err error) string {
	var ie inventory.Error
	if errors.As(err, &ie) {
		switch ie {
		case inventory.Unsupported:
			return "the local inventory currently supports macOS arm64 only"
		case inventory.UnsafePath:
			return "state directory permissions are unsafe (must be yours, mode 700, no ACLs, no symlinks)"
		case inventory.Conflict, inventory.Busy:
			return "inventory was changed by another process; retry"
		case inventory.Refused:
			return "already exists"
		}
		return "inventory: " + string(ie)
	}
	return err.Error()
}
