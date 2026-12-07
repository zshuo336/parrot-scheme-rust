use parrot_scheme_rust::{Limits, ResourceLimits, Vm};

fn hex(text: &str) -> String {
    text.as_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let path = std::env::args().nth(1).expect("测试程序路径");
    let source = std::fs::read_to_string(path).expect("读取测试程序");
    let limits = Limits {
        resources: ResourceLimits {
            allocation_bytes: 64 << 30,
            work_units: 20_000_000_000,
            ..ResourceLimits::default()
        },
        instructions: 2_000_000_000,
        heap_objects: 8_000_000,
        heap_bytes: 512 << 20,
        gc_interval: 100_000,
        ..Limits::default()
    };
    let mut vm = Vm::new(limits).unwrap();
    match vm.eval(&source) {
        Ok(result) => {
            println!("O\t{}", hex(&result.output));
            for value in result.values {
                println!("V\t{}", hex(&value));
            }
            println!("S\tnone");
        }
        Err(error) => {
            println!("O\t{}", hex(vm.captured_output()));
            println!("E\t{}", error.kind.code());
        }
    }
}
