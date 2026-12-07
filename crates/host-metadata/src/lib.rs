#![cfg_attr(not(feature = "std"), no_std)]
extern crate alloc;
use alloc::{string::ToString, vec::Vec};
use parrot_scheme_rust::{
    Error, ErrorKind, NativeLibrary, Result,
    host_contract::{Effect, Kind, Schema, SchemaDescription, ThreadPolicy},
};
use serde_json::{Value, json};

/// 注册库在查询时的只读 JSON 快照。引用类型只包含公开的类型名称。
///
/// ```compile_fail,E0596
/// use parrot_scheme_host_metadata::HostMetadata;
/// fn clear_document(doc: &HostMetadata) { doc.as_json().as_object_mut().unwrap().clear(); }
/// ```
/// ```compile_fail,E0596
/// use parrot_scheme_host_metadata::HostMetadata;
/// fn clear_exports(doc: &HostMetadata) { doc.as_json()["exports"].as_array_mut().unwrap().clear(); }
/// ```
/// ```compile_fail,E0596
/// use parrot_scheme_host_metadata::HostMetadata;
/// fn clear_entry(doc: &HostMetadata) { doc.as_json()["exports"][0].as_object_mut().unwrap().clear(); }
/// ```
#[derive(Debug)]
pub struct HostMetadata(Value);

impl HostMetadata {
    /// 导出所有受宿主签名约束的函数。库中存在未声明签名的函数时返回状态错误。
    pub fn document(library: &NativeLibrary) -> Result<Self> {
        let mut entries: Vec<_> = library.declarations().collect();
        // JVM TreeMap 使用 UTF-16 码元顺序。补充平面字母与部分 BMP 字母的顺序会不同。
        entries.sort_unstable_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
        let mut exports = Vec::with_capacity(entries.len());
        for (name, declaration) in entries {
            let spec = declaration.ok_or_else(|| {
                Error::new(ErrorKind::State, "Native export has no host declaration")
            })?;
            exports.push(json!({
                "name": name,
                "capability": spec.capability,
                "effect": match spec.effect {
                    Effect::Pure => "PURE", Effect::DeviceRead => "DEVICE_READ",
                    Effect::UiRead => "UI_READ", Effect::UiWrite => "UI_WRITE",
                    Effect::StorageRead => "STORAGE_READ", Effect::StorageWrite => "STORAGE_WRITE",
                    Effect::Network => "NETWORK", Effect::Events => "EVENTS", Effect::Log => "LOG",
                },
                "threadPolicy": match spec.thread {
                    ThreadPolicy::Owner => "OWNER", ThreadPolicy::OwnerNonMain => "OWNER_NON_MAIN",
                },
                "minimumArguments": spec.minimum_arguments,
                "arguments": schemas(&spec.arguments),
                "results": schemas(&spec.results),
                "costUnits": spec.cost_units,
                "maximumWaitNanos": spec.maximum_wait.as_nanos() as u64,
            }));
        }
        Ok(Self(json!({
            "schemaVersion": 1, "library": library.name(),
            "version": library.version().iter().map(ToString::to_string).collect::<Vec<_>>(),
            "exports": exports,
        })))
    }

    /// 读取快照或使用 JSON 序列化器输出。调用者可自行克隆一份可修改的文档。
    pub fn as_json(&self) -> &Value {
        &self.0
    }
}

fn schemas(values: &[Schema]) -> Vec<Value> {
    values.iter().map(|schema| match schema.description() {
        SchemaDescription::HostReference(name) => json!({"kind":"HOST_REFERENCE","typeName":name}),
        SchemaDescription::Value(kind, limit) => json!({
            "kind": match kind {
                Kind::Any => "ANY", Kind::Boolean => "BOOLEAN", Kind::ExactInteger => "EXACT_INTEGER",
                Kind::String => "STRING", Kind::Symbol => "SYMBOL", Kind::Bytevector => "BYTEVECTOR",
                Kind::Vector => "VECTOR", Kind::Procedure => "PROCEDURE",
            },
            "limit": limit,
        }),
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{collections::BTreeMap, string::String, sync::Arc, vec};
    use core::{
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };
    use parrot_scheme_rust::{
        HostType, NativeFunction,
        host_contract::{Declaration, HostFunctionSpec},
    };

    fn registration(calls: &Arc<AtomicUsize>) -> NativeFunction {
        let admission = calls.clone();
        let body = calls.clone();
        HostFunctionSpec::new(Declaration {
            capability: "ui.read".into(),
            effect: Effect::UiRead,
            thread: ThreadPolicy::OwnerNonMain,
            minimum_arguments: 0,
            arguments: vec![Schema::new(Kind::String, 42).unwrap()],
            results: vec![Schema::reference(&HostType::<u8>::new("node").unwrap())],
            cost_units: 7,
            maximum_wait: Duration::from_secs(3),
        })
        .unwrap()
        .synchronous(
            move |_, _| {
                admission.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move |_, _| {
                body.fetch_add(1, Ordering::SeqCst);
                Ok(Vec::new())
            },
        )
        .unwrap()
    }

    #[test]
    fn metadata_reflects_registration_without_invoking_or_disclosing_host_bodies() {
        let calls = Arc::new(AtomicUsize::new(0));
        let library = NativeLibrary::new(
            "parrot test",
            vec![1],
            BTreeMap::from([("find".into(), registration(&calls))]),
        )
        .unwrap();
        let doc = HostMetadata::document(&library).unwrap();
        drop(library);
        let value = doc.as_json();
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(value["library"], "parrot test");
        assert_eq!(value["version"], json!(["1"]));
        let entry = &value["exports"][0];
        assert_eq!(entry["name"], "find");
        assert_eq!(entry["capability"], "ui.read");
        assert_eq!(entry["minimumArguments"], 0);
        assert_eq!(entry["maximumWaitNanos"], 3_000_000_000u64);
        assert_eq!(
            entry["results"],
            json!([{"kind":"HOST_REFERENCE","typeName":"node"}])
        );
        assert_eq!(
            value,
            &json!({"schemaVersion":1,"library":"parrot test","version":["1"],"exports":[{
                "name":"find","capability":"ui.read","effect":"UI_READ","threadPolicy":"OWNER_NON_MAIN",
                "minimumArguments":0,"arguments":[{"kind":"STRING","limit":42}],
                "results":[{"kind":"HOST_REFERENCE","typeName":"node"}],"costUnits":7,"maximumWaitNanos":3_000_000_000u64
            }]})
        );
    }

    #[test]
    fn metadata_orders_exports_by_java_utf16_and_keeps_version_components_exact() {
        let calls = Arc::new(AtomicUsize::new(0));
        let function = registration(&calls);
        let names = ["\u{ff21}", "\u{10400}", "alpha"];
        let exports = names
            .into_iter()
            .map(|name| (String::from(name), function.clone()))
            .collect();
        let library = NativeLibrary::new("parrot sort", vec![0, i64::MAX], exports).unwrap();
        let doc = HostMetadata::document(&library).unwrap();
        let rows = doc.as_json()["exports"].as_array().unwrap();
        let ordered: Vec<_> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
        assert_eq!(ordered, ["alpha", "\u{10400}", "\u{ff21}"]);
        assert_eq!(
            doc.as_json()["version"],
            json!(["0", "9223372036854775807"])
        );
    }

    #[test]
    fn metadata_rejects_partial_declarations_without_running_callbacks() {
        let calls = Arc::new(AtomicUsize::new(0));
        let plain =
            NativeFunction::new(0, 0, |_, _| panic!("metadata invoked a callback")).unwrap();
        let library = NativeLibrary::new(
            "parrot mixed",
            vec![1],
            BTreeMap::from([
                ("first".into(), registration(&calls)),
                ("second".into(), plain),
            ]),
        )
        .unwrap();
        assert_eq!(
            HostMetadata::document(&library).unwrap_err().kind,
            ErrorKind::State
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }
}
