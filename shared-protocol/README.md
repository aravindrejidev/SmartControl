# shared-protocol

Rust crate `sc-protocol`: wire types, envelope, frame codec, protocol version constant.
Pure data and encoding. No sockets, no async, no Android.

Planned layout (Step 1):

```
shared-protocol/
├── Cargo.toml
├── src/
│   ├── lib.rs          # PROTOCOL_VERSION, re-exports
│   ├── envelope.rs     # Envelope, Body
│   ├── frame.rs        # length-prefixed frame encode/decode, blob chunks
│   ├── session.rs      # hello, auth, pairing, ping, bye, error
│   ├── state.rs        # TvState, MediaSession, VolumeState, ...
│   ├── event.rs        # TvEvent (TV -> Phone)
│   └── command.rs      # Command and its action enums (Phone -> TV)
├── fixtures/v1/        # one JSON example per message type
└── spec/               # reserved for generated schema output
```

The authoritative description is [docs/PROTOCOL.md](../docs/PROTOCOL.md).
