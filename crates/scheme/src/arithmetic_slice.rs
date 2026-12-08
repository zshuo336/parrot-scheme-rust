//! Cooperative polling for arithmetic whose state is owned by a pending VM instruction.
use core::future::{Future, poll_fn};
use core::pin::pin;
use core::task::{Context, Poll, Waker};

const WORD_OPERATIONS: usize = 16_384;

pub(crate) struct ArithmeticSlice {
    remaining: usize,
}

impl ArithmeticSlice {
    pub fn new() -> Self {
        Self {
            remaining: WORD_OPERATIONS,
        }
    }

    pub async fn account(&mut self, work: usize) {
        if work < self.remaining {
            self.remaining -= work;
            return;
        }
        self.remaining = WORD_OPERATIONS;
        let mut yielded = false;
        poll_fn(|_| {
            if yielded {
                Poll::Ready(())
            } else {
                yielded = true;
                Poll::Pending
            }
        })
        .await
    }
}

// Synchronous callers (e.g. a standalone datum reader) own the full operation.
// Neither this driver nor the VM uses a background executor or a separate thread.
pub(crate) fn finish<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
}
