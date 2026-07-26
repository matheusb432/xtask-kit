# Run the example web application.
run *args:
    cargo run --manifest-path "{{ justfile_directory() }}/Cargo.toml" -p xtk-web-example -- {{ args }}

# Test the example web application.
test *args:
    @set -- {{ args }}
    @if [ "${1:-}" = "--" ]; then shift; fi
    cargo test --manifest-path "{{ justfile_directory() }}/Cargo.toml" -p xtk-web-example -- "$@"
