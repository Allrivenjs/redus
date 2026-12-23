.PHONY: build test install uninstall

build:
	go build -o bin/redus ./cmd/redus
	cargo build --release --locked --manifest-path panel/Cargo.toml
	install -m755 panel/target/release/redus-panel bin/redus-panel

test:
	go vet ./... && go test ./...
	cargo test --locked --manifest-path panel/Cargo.toml

install:
	./scripts/install.sh

uninstall:
	./scripts/uninstall.sh
