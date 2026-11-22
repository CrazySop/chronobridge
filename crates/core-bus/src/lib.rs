#![forbid(unsafe_code)]

use core_ports::DecodedFrameHeader;
use tokio::sync::broadcast;

#[derive(Clone)]
pub struct TelemetryFrameBus {
    tx: broadcast::Sender<DecodedFrameHeader>,
}

impl TelemetryFrameBus {
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity.max(16));
        Self { tx }
    }

    pub fn publish(&self, hdr: DecodedFrameHeader) -> usize {
        self.tx.send(hdr).unwrap_or(0)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DecodedFrameHeader> {
        self.tx.subscribe()
    }
}
