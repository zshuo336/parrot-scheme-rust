use crate::SourceSpan;
use alloc::{string::String, vec::Vec};

/// 仅保存过程名称和精确源码版本，不持有VM帧或Scheme环境。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallFrame {
    pub procedure: String,
    pub span: SourceSpan,
}

/// 从最内层开始的不可变调用快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CallTrace {
    pub(crate) frames: Vec<CallFrame>,
    pub(crate) truncated: bool,
    pub(crate) named_bodies: u64,
}
impl CallTrace {
    pub const LIMIT: usize = 64;
    pub fn frames(&self) -> &[CallFrame] {
        &self.frames
    }
    /// 序号对应的帧是否位于具名过程体中。标识符本身可以与内置帧标签同名。
    pub fn is_named_body(&self, index: usize) -> bool {
        index < Self::LIMIT && self.named_bodies & (1u64 << index) != 0
    }
    pub fn truncated(&self) -> bool {
        self.truncated
    }
}
