use parrot_scheme_rust::{Cancellation, DatumInput, Limits, Result, StreamDatumReader};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocate(bytes: usize) {
    PEAK.fetch_max(LIVE.fetch_add(bytes, Relaxed) + bytes, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() { allocate(layout.size()); }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(p, layout) };
    }
    unsafe fn realloc(&self, p: *mut u8, old: Layout, bytes: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, old, bytes) };
        if !q.is_null() {
            LIVE.fetch_sub(old.size(), Relaxed);
            allocate(bytes);
        }
        q
    }
}
#[global_allocator]
static ALLOCATOR: Meter = Meter;

#[derive(Clone, Copy)]
enum Shape { Comment, Symbol, Sequence }

struct Input {
    kind: Shape,
    length: usize,
    taken: usize,
    peeks: usize,
}
impl Input {
    fn at(&self, i: usize) -> Option<char> {
        let n = self.length;
        match self.kind {
            Shape::Comment if i == 0 => Some(';'),
            Shape::Comment if i <= n => Some('界'),
            Shape::Comment if i == n + 1 => Some('\n'),
            Shape::Comment if i == n + 2 => Some('7'),
            Shape::Symbol if i < n => Some('界'),
            Shape::Sequence if i < 2 * n => Some(if i % 2 == 0 { '界' } else { ' ' }),
            _ => None,
        }
    }
}
impl DatumInput for &mut Input {
    fn peek(&mut self, ahead: usize) -> Result<Option<char>> {
        self.peeks += 1;
        Ok(self.at(self.taken + ahead))
    }
    fn take(&mut self) -> Result<Option<char>> {
        let next = self.at(self.taken);
        self.taken += usize::from(next.is_some());
        Ok(next)
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let label = args.next().unwrap();
    let n: usize = args.next().unwrap().parse().unwrap();
    let (kind, datums, scalars) = match label.as_str() {
        "comment" => (Shape::Comment, 1, n + 3),
        "symbol" => (Shape::Symbol, 1, n),
        "sequence" => (Shape::Sequence, n, n * 2),
        _ => panic!("unknown shape"),
    };
    let mut input = Input { kind, length: n, taken: 0, peeks: 0 };
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    {
        let mut reader = StreamDatumReader::new("stream.ss", &mut input, Limits::default(), Cancellation::default()).unwrap();
        for i in 0..datums {
            let datum = reader.read_next().unwrap().unwrap();
            let (byte, length, line, column) = match kind {
                Shape::Comment => (3 * n + 2, 1, 2, 1),
                Shape::Symbol => (0, 3 * n, 1, 1),
                Shape::Sequence => (4 * i, 3, 1, 2 * i + 1),
            };
            let span = datum.span;
            assert_eq!((span.start_byte, span.end_byte, span.line, span.column), (byte, byte + length, line, column));
        }
        assert!(reader.read_next().unwrap().is_none());
    }
    let nanos = start.elapsed().as_nanos();
    let peak = PEAK.load(Relaxed) - baseline;
    assert_eq!(input.taken, scalars);
    assert_eq!(LIVE.load(Relaxed), baseline);
    println!("{label}\t{n}\t{datums}\t{scalars}\t{}\t{peak}\t{nanos}", input.peeks);
}
