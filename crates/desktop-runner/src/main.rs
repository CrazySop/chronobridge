#![forbid(unsafe_code)]

use bytes::Bytes;
use core_bus::TelemetryFrameBus;
use core_memory::BoundedSlabWindow;
use core_ports::DecodedFrameHeader;
use core_stream_bridge::parse_http206_range;

#[tokio::main]
async fn main() {
    let payload = Bytes::from_static(b"chronobridge-zero-copy-transport-window-payload");
    let slab = BoundedSlabWindow::new(payload.clone(), 4096);
    let bus = TelemetryFrameBus::new(64);
    let mut rx = bus.subscribe();

    let spec = parse_http206_range(b"bytes=0-11", payload.len() as u64).expect("valid range");
    let view = slab.zero_copy_slice(spec).expect("valid slab slice");

    bus.publish(DecodedFrameHeader {
        flags: 0x80,
        stream_id: 7,
        byte_offset: spec.start,
    });

    let evt = rx.recv().await.expect("frame bus event");
    println!(
        "stream={} offset={} slice={:?}",
        evt.stream_id,
        evt.byte_offset,
        std::str::from_utf8(&view).unwrap_or("")
    );
}
