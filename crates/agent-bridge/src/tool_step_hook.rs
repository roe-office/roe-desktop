//! 工具步骤可视化 hook:on_tool_call 记起点并发 ToolStepStarted,
//! on_tool_result 算耗时与成败并发 ToolStepFinished。只观察,始终放行/Keep。
//! 配对键用 internal_call_id(并行调用可区分)。summary 只取脚本首行/路径,不回显整段脚本。
//! 始终挂载(add_hook 按值传入)。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use rig_agent::agent::{
    AgentHook, HookContext, ToolCall, ToolCallAction, ToolResultAction, ToolResultEvent,
};

use crate::event::AgentUiEvent;

const SUMMARY_MAX_CHARS: usize = 60;

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let head: String = s.chars().take(max).collect();
        format!("{head}…")
    }
}

/// 从工具参数 JSON 中取一行简短摘要(首个非空行,截断);取不到返回空串。
pub(crate) fn summarize_args(args: &str) -> String {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(args) else {
        return String::new();
    };
    for key in ["script", "code", "path", "virtual_path", "name", "filename"] {
        if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
            let line = s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
            if !line.is_empty() {
                return truncate_chars(line, SUMMARY_MAX_CHARS);
            }
        }
    }
    String::new()
}

pub struct ToolStepHook {
    starts: Mutex<HashMap<String, Instant>>,
    emit: Arc<dyn Fn(AgentUiEvent) + Send + Sync>,
}

impl ToolStepHook {
    pub fn new<F>(emit: F) -> Self
    where
        F: Fn(AgentUiEvent) + Send + Sync + 'static,
    {
        Self { starts: Mutex::new(HashMap::new()), emit: Arc::new(emit) }
    }
}

impl AgentHook for ToolStepHook {
    async fn on_tool_call(&self, _ctx: &HookContext, event: ToolCall<'_>) -> ToolCallAction {
        if let Ok(mut m) = self.starts.lock() {
            m.insert(event.internal_call_id.to_string(), Instant::now());
        }
        (self.emit)(AgentUiEvent::ToolStepStarted {
            step_id: event.internal_call_id.to_string(),
            tool_name: event.tool_name.to_string(),
            summary: summarize_args(event.args),
        });
        ToolCallAction::Run
    }

    async fn on_tool_result(
        &self,
        _ctx: &HookContext,
        event: ToolResultEvent<'_>,
    ) -> ToolResultAction {
        let elapsed_ms = self
            .starts
            .lock()
            .ok()
            .and_then(|mut m| m.remove(event.internal_call_id))
            .map(|t| t.elapsed().as_millis() as u64)
            .unwrap_or(0);
        let ok = event.raw_result.is_success();
        (self.emit)(AgentUiEvent::ToolStepFinished {
            step_id: event.internal_call_id.to_string(),
            tool_name: event.tool_name.to_string(),
            ok,
            elapsed_ms,
            summary: if ok { "ok".to_string() } else { "失败".to_string() },
        });
        ToolResultAction::Keep
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_takes_first_nonblank_line() {
        let a = r#"{"script":"\n  let x = 1;\nlet y = 2;"}"#;
        assert_eq!(summarize_args(a), "let x = 1;");
    }

    #[test]
    fn long_line_truncated_with_ellipsis() {
        let long = "a".repeat(100);
        let a = format!(r#"{{"script":"{long}"}}"#);
        let s = summarize_args(&a);
        assert_eq!(s.chars().count(), SUMMARY_MAX_CHARS + 1);
        assert!(s.ends_with('…'));
    }

    #[test]
    fn path_and_fallbacks() {
        assert_eq!(summarize_args(r#"{"path":"/exports/a.xlsx"}"#), "/exports/a.xlsx");
        assert_eq!(summarize_args(r#"{"foo":1}"#), "");
        assert_eq!(summarize_args("not json"), "");
    }

    #[test]
    fn multibyte_truncation_is_char_safe() {
        let long = "字".repeat(80);
        let a = format!(r#"{{"script":"{long}"}}"#);
        assert_eq!(summarize_args(&a).chars().count(), SUMMARY_MAX_CHARS + 1);
    }
}
