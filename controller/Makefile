GO ?= go
GOFMT ?= gofmt

export GOENV=off
export GOTOOLCHAIN=local
export GOWORK=off
export GOPROXY=off
export GOSUMDB=off
export CGO_ENABLED=1

.PHONY: check fmt-check test

check: fmt-check test

fmt-check:
	@files="$$( $(GOFMT) -l cmd internal )" || exit $$?; test -z "$$files"

test:
	$(GO) test -mod=readonly -tags sqlite_omit_load_extension -timeout 60s ./...
