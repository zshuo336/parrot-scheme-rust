use parrot_scheme_rust::{Datum, Error, ErrorKind, Limits, Number, RunState, Vm};

// 此例是 Parrot Actor 的语言侧适配合同，不依赖或修改正在更新的 Parrot 仓库。
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut vm = Vm::new(Limits {
        heap_objects: 4096,
        heap_bytes: 1 << 20,
        instructions: 1_000_000,
        ..Limits::default()
    })?;
    vm.register("sensor-read", |args| {
        if !args.is_empty() {
            return Err(Error::new(ErrorKind::Arity, "sensor-read 无参数"));
        }
        Ok(Datum::Number(Number::integer(42)))
    })?;
    vm.start("(define (sample n sum) (if (= n 0) sum (sample (- n 1) (+ sum (sensor-read))))) (sample 100 0)")?;
    loop {
        match vm.run_slice(128)? {
            #[cfg(feature = "std")]
            RunState::Waiting { .. } => { /* 在宿主完成消息或到期后重新调度。 */ }
            RunState::Yielded => { /* Actor 在此处理邮箱，并再次排队调度；收到停止消息时调用 vm.cancel()。 */
            }
            RunState::Complete(result) => {
                assert_eq!(result.values, vec!["4200"]);
                println!("{}", result.values[0]);
                break;
            }
        }
    }
    Ok(())
}
