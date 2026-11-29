# sc-transport

`FrameReader` / `FrameWriter` over any async byte stream (TCP in production, in-memory pipes in tests),
TCP `connect` with timeout and `TCP_NODELAY`. Reading is cancel-safe, so it can sit inside `select!`.
