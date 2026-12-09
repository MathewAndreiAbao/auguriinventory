setup:
    rustup target add wasm32-unknown-unknown
    cargo install trunk --version 0.21.14 --locked

dev:
    trunk serve crates/web/index.html

test:
    cargo test --workspace

lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings

build:
    trunk build crates/web/index.html --release

db-reset:
    supabase db reset

db-migrate:
    supabase db push

deploy:
    vercel deploy
