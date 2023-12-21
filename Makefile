SHELL := /bin/zsh
CARGO ?= cargo
NPM ?= npm
DOT ?= dot
BIN := target/release/grid-logic
ifdef SSL_CERT_FILE
export CARGO_HTTP_CAINFO := $(SSL_CERT_FILE)
endif

.PHONY: bootstrap doctor build test demo bench acceptance verify docs release solve count generate verify-proof check-prose

bootstrap:
	$(CARGO) fetch
	if [ -f web/package.json ]; then cd web && $(NPM) ci; fi

doctor:
	@echo "=== Grid Logic Toolchain Doctor ==="
	@rustc --version
	@cargo --version
	@node --version
	@npm --version
	@dot -V
	@git --version
	@gh --version || true

build:
	if [ -f web/package.json ]; then cd web && $(NPM) run build; fi
	$(CARGO) build --release --workspace

test:
	$(CARGO) test --workspace
	if [ -f web/package.json ]; then cd web && $(NPM) test -- --run; fi

solve: build
	$(BIN) solve $(ARGS)

count: build
	$(BIN) count $(ARGS)

generate: build
	$(BIN) generate $(ARGS)

verify-proof: build
	$(BIN) verify-proof $(ARGS)

demo: build
	$(BIN) demo --out evidence/demo-diagonal-killer

bench: build
	$(BIN) bench --out evidence/benchmarks

acceptance: build
	$(CARGO) run --release -p gl-acceptance -- run --out evidence/acceptance-bundle

verify: build
	$(CARGO) run --release -p gl-acceptance -- verify --bundle evidence/acceptance-bundle

docs:
	@for f in docs/diagrams/*.dot; do \
		[ -e "$$f" ] || continue; \
		$(DOT) -Tsvg "$$f" -o "$${f%.dot}.svg"; \
		$(DOT) -Tpng "$$f" -o "$${f%.dot}.png"; \
	done
	@$(MAKE) check-prose

check-prose:
	@python3 -c 'import pathlib, sys; bad=[]; skip={"node_modules","target",".git","dist"}; \
	[bad.append(str(p)) for p in list(pathlib.Path(".").rglob("*.md"))+list(pathlib.Path("crates").rglob("*.rs"))+list(pathlib.Path("web/src").rglob("*.ts*")) if p.is_file() and not (skip & set(p.parts)) and "\u2014" in p.read_text(encoding="utf-8", errors="ignore")]; \
	sys.exit("Em dash found in: "+", ".join(bad) if bad else 0)'

release: check-prose test acceptance verify docs
	@echo "Release gates verified."
