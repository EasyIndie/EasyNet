# Bundled IP country database

`geoip-country-ipv4.bin.gz` is a compact, sorted IPv4 range → ISO 3166-1 alpha-2
country database used by `core/src/geo.rs` for offline server and subscription
node flags.

- Upstream: [`sapics/ip-location-db` `user-country-ipv4.csv`](https://github.com/sapics/ip-location-db/releases/download/latest/user-country-ipv4.csv)
- License: [PDDL 1.0](https://opendatacommons.org/licenses/pddl/1.0/) (public domain dedication; no attribution required)
- Snapshot date: 2026-12-20
- Upstream SHA-256: `0d7baf884200f5fb50f9955e778fab94b2ffde2b2544f8e4d6bbe345a7e2eb10`
- Binary format: gzip of repeated `varint(start_delta) varint(end-start) 2-byte country code`;
  deltas are relative to the previous range end + 1.
- Generated file SHA-256: `a6447a1404663a8dc444f157c77a8db4516e623182bcbdf349ae30cc618968b5`
