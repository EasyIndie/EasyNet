# Core fuzzing

```sh
cargo install cargo-fuzz --locked
cd core/fuzz
cargo fuzz run parse_profile
```

The target exercises URL resolution and all subscription parser formats
(sing-box JSON, Clash YAML subset, URI/Base64 URI). It is excluded from the
normal workspace build so CI does not need libFuzzer.
