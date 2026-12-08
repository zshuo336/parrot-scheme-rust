use parrot_scheme_rust::{Error, ErrorKind, SourceSpan};

fn revision(span: &SourceSpan) -> String {
    let mut out = span.to_string();
    if let Some(source) = &span.source {
        out.push_str("@sha256:");
        out.push_str(&source.sha256);
    }
    out
}
pub(crate) fn render(error: &Error, source_first: bool) -> String {
    let mut out = match (source_first, &error.span) {
        (true, Some(span)) => {
            let message = if error.kind == ErrorKind::Uncaught && error.condition.is_some() {
                "Unhandled Scheme exception"
            } else {
                error.message.as_str()
            };
            format!("{span} [{}] {message}\n", error.kind.code())
        }
        _ => format!("{error} [{}]\n", error.kind.code()),
    };
    if let Some(span) = &error.span {
        out.push_str(&format!("源码 {}\n", revision(span)));
        out.push_str(&expansions(span));
    }
    let calls = error.call_trace();
    for (index, frame) in calls.frames().iter().enumerate() {
        let suffix = if calls.is_named_body(index) {
            " [body]"
        } else {
            ""
        };
        out.push_str(&format!(
            "调用 #{index} {}{suffix} {}\n",
            frame.procedure,
            revision(&frame.span)
        ));
    }
    if calls.truncated() {
        out.push_str("调用显示已截断；最多显示64个保留调用帧\n");
    }
    out
}
pub(crate) fn expansions(span: &SourceSpan) -> String {
    let mut out = String::new();
    if let Ok(trace) = parrot_scheme_rust::expansion_trace(span, 65) {
        for event in trace.events().iter().take(64) {
            out.push_str(&format!(
                "展开 {} 调用 {} 定义 {}\n",
                event.keyword,
                revision(&event.invocation),
                revision(&event.definition)
            ));
        }
        if trace.len() > 64 {
            out.push_str("展开显示已截断；嵌入接口可继续读取完整来源图\n");
        }
    }
    out
}
