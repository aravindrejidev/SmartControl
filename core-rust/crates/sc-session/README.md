# sc-session

Everything between "we have a byte stream" and "we exchange messages":

| Module | Purpose |
|---|---|
| `state` | `ConnectionState`, `DisconnectReason` (what the UI shows) |
| `timing` | Heartbeat, timeout and backoff constants (`Timing::default()` = 3 s ping, 9 s dead, 0.5-15 s backoff) |
| `backoff` | Exponential delays with +/-20% jitter |
| `handshake` | `hello` / `hello_ack` for both roles |
| `link` | One task per connection: reads, writes, heartbeat, silence watchdog. Callers use `LinkHandle` and a channel, never the socket |

Pairing arrives in Step 4; discovery is provided by Kotlin through a trait added then.
