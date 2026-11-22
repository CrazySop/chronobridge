#![forbid(unsafe_code)]

use core_ports::DecodedFrameHeader;

pub trait FrameInterceptor: Send + Sync {
    fn inspect(&self, header: &DecodedFrameHeader) -> bool;
}
