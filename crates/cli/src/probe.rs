use parrot_scheme_rust::Vm;
fn hex(text: &str) -> String {
    text.as_bytes().iter().map(|b| format!("{b:02x}")).collect()
}
fn main() {
    let path = std::env::args().nth(1).expect("测试程序路径");
    let source = std::fs::read_to_string(path).expect("读取测试程序");
    let mut vm = Vm::default();
    match vm.eval_named("differential.ss", &source) {
        Ok(result) => {
            println!("O\t{}", hex(&result.output));
            for v in result.values {
                println!("V\t{}", hex(&v));
            }
            println!(
                "S\t{}",
                result.exit_status.map_or("none".into(), |v| v.to_string())
            );
        }
        Err(e) => {
            println!("O\t{}", hex(vm.captured_output()));
            println!("E\t{}", e.kind.code());
        }
    }
}
