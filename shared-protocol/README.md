# shared-protocol

Rust crate `sc-protocol`: wire types, envelope, frame codec, protocol version constant.
Pure data and encoding. No sockets, no async, no Android.

```
shared-protocol/
├── Cargo.toml
├── src/
│   ├── lib.rs          # PROTOCOL_VERSION, re-exports
│   ├── envelope.rs     # Envelope, Body
│   ├── frame.rs        # length-prefixed frame encode/decode, blob chunks
│   ├── session.rs      # hello, auth, pairing, ping, bye, error
│   ├── state.rs        # TvState, MediaSession, VolumeState, ...
│   ├── event.rs        # TvEvent, CommandStatus (TV -> Phone)
│   ├── command.rs      # Command and action enums (Phone -> TV)
│   └── hex_bytes.rs    # serde helper: bytes as hex strings
├── fixtures/v1/        # one JSON example per message type
└── tests/fixtures.rs   # parses every fixture, checks roundtrip and coverage
```

The authoritative description is [docs/PROTOCOL.md](../docs/PROTOCOL.md).
Adding a message type means adding a fixture, or the `fixtures` test fails.
