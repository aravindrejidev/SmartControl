use std::time::Duration;

/// All time constants of a session in one place.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// Controller sends `ping` this often.
    pub ping_interval: Duration,
    /// No frame from the peer for this long means the connection is dead.
    pub dead_after: Duration,
    /// Limit for each handshake step.
    pub handshake_timeout: Duration,
    /// Limit for opening the TCP connection.
    pub connect_timeout: Duration,
    /// First reconnect delay.
    pub backoff_base: Duration,
    /// Reconnect delays never exceed this.
    pub backoff_max: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            ping_interval: Duration::from_secs(3),
            dead_after: Duration::from_secs(9),
            handshake_timeout: Duration::from_secs(5),
            connect_timeout: Duration::from_secs(5),
            backoff_base: Duration::from_millis(500),
            backoff_max: Duration::from_secs(15),
        }
    }
}

impl Timing {
    /// Short timings so integration tests finish quickly.
    pub fn for_tests() -> Self {
        Self {
            ping_interval: Duration::from_millis(50),
            dead_after: Duration::from_millis(500),
            handshake_timeout: Duration::from_secs(1),
            connect_timeout: Duration::from_secs(1),
            backoff_base: Duration::from_millis(20),
            backoff_max: Duration::from_millis(200),
        }
    }
}
