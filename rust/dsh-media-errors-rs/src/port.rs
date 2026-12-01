//! The Rust port of `runtime/media/dsh-media/src/errors.js`.

#![forbid(unsafe_code)]

use serde_json::Value;

pub fn message_for_code(code: &str) -> &'static str {
    match code {
        "approval_required" => "本次费用未获批准，未提交生成请求。",
        "generation_failed" => "服务端报告生成失败；预算预留保留，实际费用以账单为准。",
        "recovery_unavailable" => {
            "没有可续查的已知视频任务；未重新提交。请检查原任务与主机媒体记录。"
        }
        "budget_exceeded" => "今日媒体预算已用完（包含未确认费用的预留），未提交请求。",
        "budget" => "媒体预算账本不可用或预留已跨日，未继续提交；请检查主机账本。",
        "submission_unknown" => {
            "提交结果未知，服务端可能已开始并收费；不会自动重试，预算预留保留。"
        }
        "remote_may_continue" => {
            "已停止本地等待；服务端未确认取消，可能继续生成并收费，预算预留保留。"
        }
        "invalid_request" => "生成参数无效，请检查模型和参数。",
        "not_configured" => "请先配置图像服务。",
        "credential" => "服务密钥不可用，请检查主机上的凭据设置。",
        "permission" => "当前会话不允许在此工作区保存图片。",
        "unsupported_backend" => "当前文件系统不支持保存生成图片。",
        "unsafe_url" => "服务地址或下载地址不受支持。",
        "network" => "无法连接生成服务，请稍后重试。",
        "timeout" => "生成超时，请检查服务端状态后再试。",
        "cancelled" => "已取消生成。",
        "rate_limit" => "服务请求过于频繁，请稍后重试。",
        "authentication" => "服务认证失败，请检查密钥和服务地址。",
        "policy" => "描述或生成结果未通过内容审核。",
        "provider" => "生成服务未能完成请求。",
        "response" => "生成服务返回了无法识别的结果。",
        "too_large" => "生成结果超过大小上限。",
        "storage" => "无法保存生成结果，请检查主机存储。",
        "metadata" => "生成结果的信息超过展示上限。",
        "cleanup_failed" => "生成未完成，部分文件未能清理，请检查主机存储。",
        _ => "生成服务未能完成请求。",
    }
}

/// Port of `fail` (`runtime/media/dsh-media/src/errors.js:39`).
pub fn fail(code: Value) -> Result<Value, String> {
    let c = code.as_str().unwrap_or("provider");
    Err(message_for_code(c).to_string())
}

/// Port of `checkAbort` (`runtime/media/dsh-media/src/errors.js:48`).
pub fn check_abort(signal: Value) -> Result<Value, String> {
    let aborted = signal
        .as_object()
        .and_then(|m| m.get("aborted"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !aborted {
        return Ok(serde_json::json!({ "$undefined": true }));
    }
    let is_timeout = signal
        .as_object()
        .and_then(|m| m.get("reason"))
        .and_then(Value::as_object)
        .and_then(|r| r.get("name"))
        .and_then(Value::as_str)
        == Some("TimeoutError");
    let code = if is_timeout { "timeout" } else { "cancelled" };
    Err(message_for_code(code).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fail_maps_known_and_unknown_codes() {
        assert_eq!(
            fail(json!("approval_required")).unwrap_err(),
            "本次费用未获批准，未提交生成请求。"
        );
        assert_eq!(
            fail(json!("nonexistent")).unwrap_err(),
            "生成服务未能完成请求。"
        );
    }

    #[test]
    fn check_abort_handles_signal_states() {
        let undef = serde_json::json!({ "$undefined": true });
        assert_eq!(check_abort(Value::Null).unwrap(), undef);
        assert_eq!(check_abort(json!({"aborted": false})).unwrap(), undef);
        assert_eq!(
            check_abort(json!({"aborted": true})).unwrap_err(),
            "已取消生成。"
        );
        assert_eq!(
            check_abort(json!({"aborted": true, "reason": {"name": "TimeoutError"}})).unwrap_err(),
            "生成超时，请检查服务端状态后再试。"
        );
    }
}
