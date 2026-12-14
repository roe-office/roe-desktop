//! Agent 工作区物理根目录的唯一来源。
//!
//! runtime(后台 task 打开工作区)与 UI 的"项目目录"按钮必须调用同一个函数,
//! 否则按钮打开的目录和 Agent 写入的目录会不一致。

use std::path::PathBuf;

/// `$HOME/.office-rs2/agent_workspace`;`HOME` 不可用时回退到当前目录下同名相对路径。
pub fn agent_workspace_root() -> PathBuf {
    // Windows 默认没有 HOME,回退 USERPROFILE;都没有才用当前目录
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".office-rs2")
        .join("agent_workspace")
}

/// 用户 skill 目录:`<agent_workspace>/skills`。放在工作区下,用户从"项目目录"按钮就能看到并清理;
/// 模型的文件工具(list/read_text_file/write_*)都有目录白名单,碰不到它,只能经 load_skill / create_skill 访问。
pub fn skills_dir() -> PathBuf {
    agent_workspace_root().join("skills")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skills_dir_is_inside_workspace() {
        let p = skills_dir();
        assert!(p.ends_with(".office-rs2/agent_workspace/skills"), "实际路径: {}", p.display());
        assert!(p.starts_with(agent_workspace_root()));
    }

    #[test]
    fn root_ends_with_office_rs2_agent_workspace() {
        let p = agent_workspace_root();
        assert!(p.ends_with(".office-rs2/agent_workspace"), "实际路径: {}", p.display());
    }
}
