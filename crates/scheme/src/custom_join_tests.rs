use super::*;
use crate::RunState;
use alloc::vec;

#[test]
fn join_rejects_cycles_and_improper_or_mixed_chunks() {
    use crate::custom_join::ChunkJoin;
    let mut vm = Vm::default();
    let empty = vm.heap.alloc(Object::Bytevector(Vec::new(), true)).unwrap();
    let cell = vm
        .heap
        .alloc(Object::Pair(empty.clone(), Value::Nil, true))
        .unwrap();
    vm.heap
        .replace(&cell, Object::Pair(empty.clone(), cell.clone(), true))
        .unwrap();
    assert!(
        matches!(ChunkJoin::start(&mut vm,cell.clone(),false), Err(e) if e.kind == ErrorKind::Type)
    );
    vm.heap
        .replace(&cell, Object::Pair(empty.clone(), empty.clone(), true))
        .unwrap();
    assert!(
        matches!(ChunkJoin::start(&mut vm,cell.clone(),false), Err(e) if e.kind == ErrorKind::Type)
    );
    vm.heap
        .replace(&cell, Object::Pair(empty, Value::Nil, true))
        .unwrap();
    assert!(
        matches!(ChunkJoin::start(&mut vm,cell,true), Err(e) if e.kind == ErrorKind::Assertion)
    );
}

#[test]
fn join_scans_multiple_blocks_of_nodes_and_counts_empty_chunks() {
    use crate::custom_join::ChunkJoin;
    let mut vm = Vm::default();
    let mut list = Value::Nil;
    let mut expected = Vec::new();
    for i in 0..137u8 {
        let values = if i % 3 == 0 {
            Vec::new()
        } else {
            expected.push(i);
            vec![i]
        };
        let chunk = vm.heap.alloc(Object::Bytevector(values, true)).unwrap();
        list = vm.heap.alloc(Object::Pair(chunk, list, true)).unwrap();
    }
    let Action::Return(output) = ChunkJoin::start(&mut vm, list, false).unwrap() else {
        panic!("idle VM")
    };
    let Object::Bytevector(bytes, true) = vm.heap.get(&output[0]).unwrap() else {
        panic!("expected bytes")
    };
    assert_eq!(bytes, &expected);
}

#[test]
fn public_custom_reader_yields_during_join_and_preserves_result_after_gc() {
    for textual in [true, false] {
        let mut vm = Vm::default();
        let (ctor, set, read, sample, len, value) = if textual {
            (
                "make-custom-textual-input-port",
                "string-set!",
                "get-string-n",
                "(char->integer (string-ref s i))",
                "string-length",
                "(integer->char index)",
            )
        } else {
            (
                "make-custom-binary-input-port",
                "bytevector-u8-set!",
                "get-bytevector-n",
                "(bytevector-u8-ref s i)",
                "bytevector-length",
                "index",
            )
        };
        let program = alloc::format!(
            r#"(let* ((index 0)
          (p ({ctor} "chunks" (lambda (buf start n) (set! index (+ 1 index))
             ({set} buf start {value}) n) #f #f #f))
          (s ({read} p 2053))) (cons ({len} s)
            (map (lambda (i) {sample}) '(0 1023 1024 2047 2048 2052))))"#
        );
        for cancel in [false, true] {
            vm.start(&program).unwrap();
            let mut dispatches = 0;
            loop {
                if vm
                    .native_work
                    .as_ref()
                    .is_some_and(|w| w.name() == "%custom-join")
                {
                    dispatches += 1;
                    if matches!(dispatches, 1 | 5 | 13) {
                        vm.try_collect_garbage().unwrap();
                        if cancel && dispatches == 13 {
                            vm.cancel();
                            assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
                            assert_eq!(vm.eval("42").unwrap().values, ["42"]);
                            break;
                        }
                    }
                }
                if let RunState::Complete(result) = vm.run_slice(1).unwrap() {
                    assert_eq!(result.values, ["(2053 1 0 2 0 3 0)"]);
                    assert!(
                        !cancel && dispatches >= 9,
                        "join dispatched {dispatches} times"
                    );
                    break;
                }
            }
        }
    }
}
