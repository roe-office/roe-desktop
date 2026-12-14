//! Agent 运行配置（由前台设置页的激活 profile 转换而来）。
//! Debug 手写脱敏：AgentAction 会被 eprintln!("{:?}") 打印，Key 绝不能进日志。

use std::fmt;

/// 生图配置(与 roe-agent 同一类型,Debug 已脱敏 key)
pub use roe_agent::tool_media::ImageGenConfig;

/// 辅助识图配置(OpenAI 兼容 chat/completions,Debug 已脱敏 key)
pub use roe_agent::tool_media::VisionConfig;

#[derive(Clone)]
pub struct AgentConfig {
    /// 0 Claude 1 Gemini 2 GPT 3 DeepSeek 4 其他（与 ai_config::Profile.provider 一致）
    pub provider: i32,
    pub endpoint: String,
    pub key: String,
    pub model: String,
    /// 生图配置;None 或 enabled=false 时不注册 generate_image(仅无头模式使用)
    pub image_gen: Option<ImageGenConfig>,
    /// 辅助识图配置;None 时不注册 inspect_image、提示词保持“看不到图片”(仅无头模式使用)
    pub vision: Option<VisionConfig>,
}

impl fmt::Debug for AgentConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AgentConfig")
            .field("provider", &self.provider)
            .field("endpoint", &self.endpoint)
            .field("key", &if self.key.trim().is_empty() { "<empty>" } else { "***" })
            .field("model", &self.model)
            .field("image_gen", &self.image_gen)
            .field("vision", &self.vision)
            .finish()
    }
}
