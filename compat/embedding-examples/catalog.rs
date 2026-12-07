use parrot_scheme_rust::{Datum, Error, ErrorKind, NativeFunction, NativeLibrary, Vm};
use std::collections::BTreeMap;

fn main() -> parrot_scheme_rust::Result<()> {
    let prices = BTreeMap::from([("tea", 125), ("cup", 80)]);
    let unit_price = NativeFunction::new(1, 1, move |context, arguments| {
        let Datum::String(sku) = context.export(&arguments[0])? else {
            return Err(Error::new(ErrorKind::Assertion, "商品编号应为字符串"));
        };
        let price = match prices.get(sku.as_str()) {
            Some(&amount) => context.integer(amount)?,
            None => context.import(&Datum::Boolean(false))?,
        };
        Ok(vec![price])
    })?;
    let catalog = NativeLibrary::new(
        "shop catalog",
        vec![1],
        BTreeMap::from([("unit-price".into(), unit_price)]),
    )?;
    let mut vm = Vm::default();
    vm.add_native_library(catalog)?;
    let quote = vm.eval_named(
        "quote.ss",
        r#"(import (rnrs) (shop catalog (1)))
(define (quote-line sku quantity)
  (let ((price (unit-price sku)))
    (if price (* price quantity) 'unknown)))
(list (quote-line "tea" 2) (quote-line "cup" 3) (quote-line "box" 1)
      (guard (c ((assertion-violation? c) 'invalid-sku)) (unit-price 42)))"#,
    )?;
    assert_eq!(quote.values, ["(250 240 unknown invalid-sku)"]);
    println!("{}", quote.values[0]);
    Ok(())
}
