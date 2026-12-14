// ai_config.rs — AI 配置持久化(~/.config/office-rs2/ai_profiles.json,权限 600)
// 不依赖 serde derive,手工读写 serde_json::Value。

use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub name: String,
    pub provider: i32, // 0 Claude 1 Gemini 2 GPT 3 DeepSeek 4 其他
    pub endpoint: String,
    pub key: String,
    pub model: String,
    pub vision: bool, // 允许作为辅助识图模型(缺省按服务商+模型能力取值)
}

/// 生图配置(与 roe-agent 的 ImageGenConfig 字段一一对应;kind 空按 dashscope)
#[derive(Clone, Default)]
pub struct ImageGen {
    pub enabled: bool,
    pub kind: String,
    pub endpoint: String,
    pub key: String,
    pub model: String,
}

impl std::fmt::Debug for ImageGen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageGen")
            .field("enabled", &self.enabled)
            .field("kind", &self.kind)
            .field("endpoint", &self.endpoint)
            .field("key", &if self.key.trim().is_empty() { "<empty>" } else { "***" })
            .field("model", &self.model)
            .finish()
    }
}

impl ImageGen {
    /// 缺字段/缺整个对象都向后兼容为未启用
    pub fn from_value(v: Option<&Value>) -> Self {
        match v {
            Some(o) => ImageGen {
                enabled: o.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                kind: s(o, "kind"),
                endpoint: s(o, "endpoint"),
                key: s(o, "key"),
                model: s(o, "model"),
            },
            None => ImageGen::default(),
        }
    }

    pub fn to_value(&self) -> Value {
        json!({
            "enabled": self.enabled, "kind": self.kind, "endpoint": self.endpoint,
            "key": self.key, "model": self.model,
        })
    }

    /// 转 agent-bridge 的生图配置;不可用时返回 None(此时不注册工具、不拼提示词)
    pub fn to_agent(&self) -> Option<agent_bridge::ImageGenConfig> {
        if !self.is_usable() { return None; }
        Some(agent_bridge::ImageGenConfig {
            enabled: true,
            kind: self.kind.trim().to_string(),
            endpoint: self.endpoint.trim().to_string(),
            key: self.key.trim().to_string(),
            model: self.model.trim().to_string(),
        })
    }

    /// 启用且 endpoint、key、model 都非空才算可用
    pub fn is_usable(&self) -> bool {
        self.enabled
            && !self.endpoint.trim().is_empty()
            && !self.key.trim().is_empty()
            && !self.model.trim().is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct AiConfig {
    pub profiles: Vec<Profile>,
    pub active: i32,
    pub hf_cache_dir: String,
    pub language: i32,
    pub theme: i32,
    pub image_gen: ImageGen,
}

impl Default for AiConfig {
    fn default() -> Self {
        AiConfig { profiles: vec![], active: -1, hf_cache_dir: String::new(), language: -1, theme: 0, image_gen: ImageGen::default() }
    }
}

/// 配置根目录选择(纯函数,便于测试):XDG_CONFIG_HOME > HOME/.config > APPDATA > USERPROFILE/.config。
/// Windows 默认没有 HOME,靠 APPDATA/USERPROFILE 兜底;Linux 行为不变。
pub(crate) fn pick_config_base(
    xdg: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
    appdata: Option<std::ffi::OsString>,
    userprofile: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    let nonempty = |v: Option<std::ffi::OsString>| v.filter(|s| !s.is_empty());
    if let Some(v) = nonempty(xdg) { return Some(PathBuf::from(v)); }
    if let Some(v) = nonempty(home) { return Some(PathBuf::from(v).join(".config")); }
    if let Some(v) = nonempty(appdata) { return Some(PathBuf::from(v)); }
    nonempty(userprofile).map(|v| PathBuf::from(v).join(".config"))
}

pub fn config_path() -> Option<PathBuf> {
    let base = pick_config_base(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
        std::env::var_os("APPDATA"),
        std::env::var_os("USERPROFILE"),
    )?;
    Some(base.join("office-rs2").join("ai_profiles.json"))
}

/// 界面语言下标：>=0 用用户选的；<0（从没选过）跟随系统：zh 开头=0 简体中文，其余=1 English
pub fn effective_language(saved: i32) -> i32 {
    if saved >= 0 { return saved; }
    for k in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(k) {
            let v = v.trim().to_lowercase();
            if v.is_empty() || v == "c" || v == "posix" { continue; }
            if v.starts_with("zh") {
                let t = v.replace('-', "_");
                return if t.starts_with("zh_tw") || t.starts_with("zh_hk") || t.starts_with("zh_mo") || t.contains("hant") { 7 } else { 0 };
            }
            return 1;
        }
    }
    0
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}
fn n(v: &Value, k: &str) -> i32 {
    v.get(k).and_then(|x| x.as_i64()).unwrap_or(0) as i32
}

impl AiConfig {
    pub fn load() -> Self {
        let path = match config_path() { Some(p) => p, None => return Self::default() };
        let text = match std::fs::read_to_string(&path) { Ok(t) => t, Err(_) => return Self::default() };
        let root: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("[AI-CONFIG] 解析失败,使用空配置: {}", e);
                return Self::default();
            }
        };
        Self::from_value(&root)
    }

    /// 从 JSON 根对象构造(纯函数,便于测试)
    pub fn from_value(root: &Value) -> Self {
        let profiles: Vec<Profile> = root
            .get("profiles")
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .map(|p| Profile {
                        name: s(p, "name"),
                        provider: n(p, "provider"),
                        endpoint: s(p, "endpoint"),
                        key: s(p, "key"),
                        model: s(p, "model"),
                        vision: p.get("vision").and_then(|x| x.as_bool()).unwrap_or_else(|| Self::vision_capable(n(p, "provider"), &s(p, "model"))),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut active = root.get("active").and_then(|x| x.as_i64()).unwrap_or(-1) as i32;
        if active < 0 || active as usize >= profiles.len() { active = -1; }
        AiConfig {
            profiles,
            active,
            hf_cache_dir: s(&root, "hf_cache_dir"),
            language: root.get("language").and_then(|x| x.as_i64()).map(|v| v as i32).unwrap_or(-1),
            theme: n(&root, "theme"),
            image_gen: ImageGen::from_value(root.get("image_gen")),
        }
    }

    /// 激活项转 Agent 配置;未配置完整时返回 None
    pub fn to_agent_config(&self) -> Option<agent_bridge::AgentConfig> {
        if !self.is_configured() { return None; }
        let p = self.profiles.get(self.active as usize)?;
        Some(agent_bridge::AgentConfig {
            provider: p.provider,
            endpoint: p.endpoint.clone(),
            key: p.key.clone(),
            model: p.model.clone(),
            image_gen: self.image_gen.to_agent(),
            vision: self.vision_config(),
        })
    }

    /// 能否作为辅助识图模型,按各家官方文档逐项登记(同时决定勾选的默认值):
    /// - GPT(2) / 其他(4): OpenAI 兼容 chat/completions 图片格式
    /// - DeepSeek(3): 仅 deepseek-flash(及旧名 deepseek-v4-flash-vision-exp),其余模型不假设支持
    /// - Claude(0) / Gemini(1): 原生接口(roe-agent 按 VisionKind 分别拼请求),默认视为支持
    pub fn vision_capable(provider: i32, model: &str) -> bool {
        let m = model.trim().to_ascii_lowercase();
        match provider {
            0 | 1 | 2 | 4 => true,
            3 => m.starts_with("deepseek-flash") || m == "deepseek-v4-flash-vision-exp",
            _ => false,
        }
    }

    /// 识图请求的 base 规整:Claude 补 /v1,Gemini 补 /v1beta(设置页默认地址不带版本段);已带版本段的原样保留
    fn vision_base(provider: i32, endpoint: &str) -> String {
        let ep = endpoint.trim().trim_end_matches('/');
        match provider {
            0 => {
                if ep.is_empty() { "https://api.anthropic.com/v1".to_string() }
                else if ep.ends_with("/messages") || ep.contains("/v1") { ep.to_string() }
                else { format!("{ep}/v1") }
            }
            1 => {
                if ep.is_empty() { "https://generativelanguage.googleapis.com/v1beta".to_string() }
                else if ep.ends_with(":generateContent") || ep.contains("/v1") { ep.to_string() }
                else { format!("{ep}/v1beta") }
            }
            _ => ep.to_string(),
        }
    }

    /// 单个 Profile 能否作为识图模型:已勾选、服务商+模型支持、key/model 非空、其他类型需 endpoint
    fn profile_vision(p: &Profile) -> Option<agent_bridge::VisionConfig> {
        if !p.vision || !Self::vision_capable(p.provider, &p.model) { return None; }
        let key = p.key.trim();
        let model = p.model.trim();
        if key.is_empty() || model.is_empty() { return None; }
        let mut endpoint = p.endpoint.trim().to_string();
        match p.provider {
            2 => { if endpoint.is_empty() { endpoint = "https://api.openai.com/v1".to_string(); } }
            3 => { if endpoint.is_empty() { endpoint = "https://api.deepseek.com".to_string(); } }
            4 => { if endpoint.is_empty() { return None; } }
            0 | 1 => { endpoint = Self::vision_base(p.provider, &endpoint); }
            _ => return None,
        }
        let kind = match p.provider {
            0 => roe_agent::tool_media::VisionKind::Anthropic,
            1 => roe_agent::tool_media::VisionKind::Gemini,
            _ => roe_agent::tool_media::VisionKind::OpenAi,
        };
        Some(agent_bridge::VisionConfig { endpoint, key: key.to_string(), model: model.to_string(), kind })
    }

    /// 辅助识图配置:当前使用项已勾选且合格就用它,否则取列表里第一个勾选且合格的(不合格的跳过)
    pub fn vision_config(&self) -> Option<agent_bridge::VisionConfig> {
        if self.active >= 0 {
            if let Some(v) = self.profiles.get(self.active as usize).and_then(Self::profile_vision) {
                return Some(v);
            }
        }
        self.profiles.iter().find_map(Self::profile_vision)
    }

    /// 第一个勾选识图的 Profile 下标,没有为 -1(过渡期给单选 UI 用)
    pub fn vision_selected_index(&self) -> i32 {
        self.profiles.iter().position(|p| p.vision).map(|i| i as i32).unwrap_or(-1)
    }

    /// 有激活项,且 Key、模型名都非空
    pub fn is_configured(&self) -> bool {
        if self.active < 0 { return false; }
        match self.profiles.get(self.active as usize) {
            Some(p) => !p.key.trim().is_empty() && !p.model.trim().is_empty(),
            None => false,
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = config_path().ok_or("找不到配置目录(HOME/APPDATA/USERPROFILE 均未设置)")?;
        let dir = path.parent().ok_or("配置路径异常")?;
        std::fs::create_dir_all(dir).map_err(|e| format!("创建配置目录失败: {}", e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        }
        let profs: Vec<Value> = self
            .profiles
            .iter()
            .map(|p| json!({
                "name": p.name, "provider": p.provider, "endpoint": p.endpoint,
                "key": p.key, "model": p.model, "vision": p.vision,
            }))
            .collect();
        let root = json!({
            "version": 1,
            "active": self.active,
            "hf_cache_dir": self.hf_cache_dir,
            "language": self.language,
            "theme": self.theme,
            "image_gen": self.image_gen.to_value(),
            "profiles": profs,
        });
        let text = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;

        // 先写临时文件(创建即 600),再原子改名
        let tmp = path.with_extension("json.tmp");
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).map_err(|e| format!("写入失败: {}", e))?;
        f.write_all(text.as_bytes()).map_err(|e| format!("写入失败: {}", e))?;
        f.sync_all().ok();
        drop(f);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, &path).map_err(|e| format!("保存失败: {}", e))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_base_priority_and_windows_fallback() {
        let o = |s: &str| Some(std::ffi::OsString::from(s));
        assert_eq!(pick_config_base(o("/x"), o("/h"), o("/a"), o("/u")), Some(PathBuf::from("/x")));
        assert_eq!(pick_config_base(None, o("/h"), o("/a"), o("/u")), Some(PathBuf::from("/h/.config")));
        assert_eq!(pick_config_base(o(""), None, o("/a"), o("/u")), Some(PathBuf::from("/a")));
        assert_eq!(pick_config_base(None, None, None, o("/u")), Some(PathBuf::from("/u/.config")));
        assert_eq!(pick_config_base(None, None, None, None), None);
    }

    #[test]
    fn old_json_without_image_gen_is_disabled() {
        let v: Value = serde_json::from_str(
            r#"{"version":1,"active":0,"profiles":[{"name":"a","provider":3,"endpoint":"","key":"k","model":"m"}]}"#,
        ).unwrap();
        let c = AiConfig::from_value(&v);
        assert_eq!(c.profiles.len(), 1);
        assert!(!c.image_gen.enabled);
        assert!(!c.image_gen.is_usable());
        assert!(c.image_gen.key.is_empty());
    }

    #[test]
    fn image_gen_roundtrip() {
        let g = ImageGen {
            enabled: true,
            kind: "dashscope".into(),
            endpoint: "https://ws-x.cn-beijing.maas.aliyuncs.com/api/v1/services/aigc/multimodal-generation/generation".into(),
            key: "sk-secret".into(),
            model: "qwen-image-2.1-pro".into(),
        };
        let mut c = AiConfig::default();
        c.image_gen = g.clone();
        let root = json!({ "image_gen": c.image_gen.to_value() });
        let back = AiConfig::from_value(&root);
        assert!(back.image_gen.enabled);
        assert_eq!(back.image_gen.kind, g.kind);
        assert_eq!(back.image_gen.endpoint, g.endpoint);
        assert_eq!(back.image_gen.key, g.key);
        assert_eq!(back.image_gen.model, g.model);
        assert!(back.image_gen.is_usable());
    }

    #[test]
    fn partial_image_gen_is_not_usable() {
        let v: Value = serde_json::from_str(r#"{"image_gen":{"enabled":true,"model":"m"}}"#).unwrap();
        let c = AiConfig::from_value(&v);
        assert!(c.image_gen.enabled);
        assert!(!c.image_gen.is_usable());
    }

    #[test]
    fn image_gen_debug_hides_key() {
        let g = ImageGen { enabled: true, key: "sk-secret".into(), ..Default::default() };
        let d = format!("{:?}", g);
        assert!(!d.contains("sk-secret"));
        assert!(d.contains("***"));
    }
}

#[cfg(test)]
mod vision_cfg_tests {
    use super::*;

    fn prof(provider: i32, endpoint: &str, key: &str, model: &str, vision: bool) -> Profile {
        Profile { name: "p".into(), provider, endpoint: endpoint.into(), key: key.into(), model: model.into(), vision }
    }

    fn cfg_with(profiles: Vec<Profile>, active: i32) -> AiConfig {
        AiConfig { profiles, active, ..AiConfig::default() }
    }

    #[test]
    fn old_json_without_field_is_unset() {
        let v: Value = serde_json::from_str(r#"{"profiles":[]}"#).unwrap();
        let c = AiConfig::from_value(&v);
        assert!(c.vision_config().is_none());
        assert_eq!(c.vision_selected_index(), -1);
    }

    #[test]
    fn missing_field_defaults_by_provider_and_model() {
        let v: Value = serde_json::from_str(r#"{"profiles":[
            {"name":"a","provider":0,"key":"k","model":"m"},
            {"name":"b","provider":1,"key":"k","model":"m"},
            {"name":"c","provider":2,"key":"k","model":"m"},
            {"name":"d","provider":3,"key":"k","model":"deepseek-flash"},
            {"name":"e","provider":3,"key":"k","model":"deepseek-pro"},
            {"name":"f","provider":4,"endpoint":"https://x/v1","key":"k","model":"m"}]}"#).unwrap();
        let c = AiConfig::from_value(&v);
        let flags: Vec<bool> = c.profiles.iter().map(|p| p.vision).collect();
        assert_eq!(flags, vec![true, true, true, true, false, true]);
    }

    #[test]
    fn explicit_false_is_kept() {
        let v: Value = serde_json::from_str(r#"{"profiles":[
            {"name":"a","provider":4,"endpoint":"https://x/v1","key":"k","model":"m","vision":false}]}"#).unwrap();
        let c = AiConfig::from_value(&v);
        assert!(!c.profiles[0].vision);
        assert!(c.vision_config().is_none());
    }

    #[test]
    fn legacy_index_field_is_ignored() {
        let v: Value = serde_json::from_str(r#"{"vision_profile_index":0,"profiles":[
            {"name":"a","provider":3,"key":"k","model":"deepseek-pro"}]}"#).unwrap();
        let c = AiConfig::from_value(&v);
        assert!(!c.profiles[0].vision);
        assert!(c.vision_config().is_none());
    }

    #[test]
    fn unchecked_profile_is_ignored() {
        let c = cfg_with(vec![prof(4, "https://x/v1", "k", "m", false)], 0);
        assert!(c.vision_config().is_none());
    }

    #[test]
    fn active_checked_profile_is_preferred() {
        let c = cfg_with(vec![
            prof(4, "https://first/v1", "k", "m", true),
            prof(4, "https://active/v1", "k", "m", true),
        ], 1);
        assert_eq!(c.vision_config().unwrap().endpoint, "https://active/v1");
    }

    #[test]
    fn falls_back_to_first_checked_when_active_unchecked() {
        let c = cfg_with(vec![
            prof(3, "https://api.deepseek.com", "k", "deepseek-pro", false),
            prof(4, "https://v/v1", "k", "m", true),
        ], 0);
        assert_eq!(c.vision_config().unwrap().endpoint, "https://v/v1");
    }

    #[test]
    fn invalid_checked_profile_is_skipped() {
        let c = cfg_with(vec![
            prof(3, "https://api.deepseek.com", "k", "deepseek-pro", true),
            prof(4, "https://ok/v1", "k", "m", true),
        ], 0);
        assert_eq!(c.vision_config().unwrap().endpoint, "https://ok/v1");
    }

    #[test]
    fn provider2_empty_endpoint_defaults_openai() {
        let c = cfg_with(vec![prof(2, "", "k", "m", true)], -1);
        assert_eq!(c.vision_config().unwrap().endpoint, "https://api.openai.com/v1");
    }

    #[test]
    fn deepseek_flash_is_usable_with_default_endpoint() {
        let c = cfg_with(vec![prof(3, "", "k", "deepseek-flash", true)], 0);
        let v = c.vision_config().unwrap();
        assert_eq!(v.endpoint, "https://api.deepseek.com");
        assert_eq!(v.model, "deepseek-flash");
        let c2 = cfg_with(vec![prof(3, "", "k", "deepseek-v4-flash-vision-exp", true)], 0);
        assert!(c2.vision_config().is_some());
    }

    #[test]
    fn rejected_cases() {
        let c = cfg_with(vec![prof(0, "https://api.anthropic.com", "k", "m", true)], 0).vision_config().expect("Claude 支持识图");
        assert_eq!(c.kind, roe_agent::tool_media::VisionKind::Anthropic);
        assert_eq!(c.endpoint, "https://api.anthropic.com/v1");
        assert_eq!(cfg_with(vec![prof(0, "", "k", "m", true)], 0).vision_config().unwrap().endpoint, "https://api.anthropic.com/v1");
        let g = cfg_with(vec![prof(1, "https://generativelanguage.googleapis.com", "k", "gemini-2.5-flash", true)], 0).vision_config().expect("Gemini 支持识图");
        assert_eq!(g.kind, roe_agent::tool_media::VisionKind::Gemini);
        assert_eq!(g.endpoint, "https://generativelanguage.googleapis.com/v1beta");
        assert_eq!(AiConfig::vision_base(1, "https://x.com/v1beta/"), "https://x.com/v1beta");
        assert!(cfg_with(vec![prof(3, "", "k", "deepseek-pro", true)], 0).vision_config().is_none(), "DeepSeek 非 flash 模型");
        assert!(cfg_with(vec![prof(4, "https://x/v1", " ", "m", true)], 0).vision_config().is_none(), "key 空");
        assert!(cfg_with(vec![prof(4, "https://x/v1", "k", "", true)], 0).vision_config().is_none(), "model 空");
        assert!(cfg_with(vec![prof(4, "", "k", "m", true)], 0).vision_config().is_none(), "其他无 endpoint");
    }

    #[test]
    fn selected_index_is_first_flag() {
        let c = cfg_with(vec![
            prof(4, "https://a/v1", "k", "m", false),
            prof(4, "https://b/v1", "k", "m", true),
            prof(4, "https://c/v1", "k", "m", true),
        ], 0);
        assert_eq!(c.vision_selected_index(), 1);
    }
}
