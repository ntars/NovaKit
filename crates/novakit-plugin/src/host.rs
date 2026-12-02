// SPDX-License-Identifier: Apache-2.0

use crate::{PluginManifest, PluginRequest, PluginResponse, Result};
use std::io::{BufRead, BufReader, Write as _};
use std::process::Command;

/// 插件宿主：加载、调用、卸载插件。
pub struct PluginHost {
    plugins_dir: String,
}

impl PluginHost {
    /// 创建插件宿主，指定插件目录。
    pub fn new(plugins_dir: &str) -> Self {
        Self {
            plugins_dir: plugins_dir.to_string(),
        }
    }

    /// 加载插件清单。
    pub fn load_manifest(&self, name: &str) -> Result<PluginManifest> {
        if name.is_empty() {
            return Err(crate::plugin_missing("插件名为空".to_string()));
        }

        let manifest_path = format!("{}/{}/manifest.json", self.plugins_dir, name);
        let content = std::fs::read_to_string(&manifest_path)
            .map_err(|_| crate::plugin_missing(format!("请安装插件: {}", name)))?;
        let manifest: PluginManifest = serde_json::from_str(&content)
            .map_err(crate::serde_error)?;

        Ok(manifest)
    }

    /// 列出已安装的插件。
    pub fn list_plugins(&self) -> Result<Vec<String>> {
        let entries = std::fs::read_dir(&self.plugins_dir)
            .map_err(|_| crate::plugin_missing("插件目录不存在".to_string()))?;

        let mut plugins = Vec::new();
        for entry in entries {
            match entry {
                Ok(e) => {
                    if e.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                        let manifest_path = e.path().join("manifest.json");
                        if manifest_path.exists() {
                            plugins.push(e.file_name().to_string_lossy().to_string());
                        }
                    }
                }
                Err(_) => {} // 跳过无法读取的条目
            }
        }

        Ok(plugins)
    }

    /// 调用插件方法（通过子进程 stdin/stdout 通信）。
    pub fn invoke(&self, name: &str, method: &str) -> Result<String> {
        if name.is_empty() || method.is_empty() {
            return Err(crate::plugin_protocol("参数为空".to_string()));
        }
        // 加载 manifest 并检查权限（默认全拒：未声明的能力一律拒绝）
        let manifest = self.load_manifest(name)?;
        // 检查 method 是否在声明的权限中（未声明 → 拒绝）
        if !manifest.permissions.iter().any(|p| p == method) {
            return Err(crate::permission_denied());
        }
        let plugin_path = format!("{}/{}/plugin", self.plugins_dir, name);
        if !std::path::PathBuf::from(&plugin_path).exists() {
            return Err(crate::plugin_missing(format!("插件 {} 未安装", name)));
        }
        let request = PluginRequest { method: method.to_string(), params: None };
        let request_json = serde_json::to_string(&request).map_err(crate::serde_error)?;
        let mut child = Command::new(&plugin_path)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped()).spawn()
            .map_err(|e| crate::plugin_protocol(format!("启动插件失败: {e}")))?;
        let stdout = child.stdout.take().ok_or_else(|| {
            crate::plugin_protocol("无法获取插件 stdout".to_string())
        })?;
        // 发送请求到 stdin
        { let stdin = child.stdin.as_mut().unwrap();
            writeln!(stdin, "{}", request_json)
                .map_err(|e| crate::plugin_protocol(format!("发送请求失败: {e}")))?;
        }
        let response_text = Self::read_response(stdout)?;
        let _ = child.wait();
        Self::parse_response(&response_text)
    }

    /// 从插件 stdout 读取响应文本。
    fn read_response(stdout: std::process::ChildStdout) -> Result<String> {
        let reader = BufReader::new(stdout);
        let mut response_text = String::new();
        for line in reader.lines() {
            let line = line.map_err(|e| crate::plugin_protocol(format!("读取失败: {e}")))?;
            if !response_text.is_empty() { response_text.push('\n'); }
            response_text.push_str(&line);
        }
        Ok(response_text)
    }

    /// 解析插件响应 JSON。
    fn parse_response(text: &str) -> Result<String> {
        if text.is_empty() { return Err(crate::plugin_protocol("插件无响应".to_string())); }
        let response: PluginResponse = serde_json::from_str(text)
            .map_err(|e| crate::plugin_protocol(format!("解析响应失败: {e}")))?;
        if response.success { Ok(response.data.unwrap_or_default()) } else {
            Err(crate::plugin_protocol(
                response.error.unwrap_or_else(|| "未知错误".to_string())))
        }
    }

    /// 卸载插件（删除目录）。
    pub fn uninstall(&self, name: &str) -> Result<()> {
        if name.is_empty() {
            return Err(crate::plugin_missing("插件名为空".to_string()));
        }

        let plugin_path = format!("{}/{}", self.plugins_dir, name);
        
        // 检查插件是否存在
        if !std::path::PathBuf::from(&plugin_path).exists() {
            return Err(crate::plugin_missing(format!("插件 {} 未安装", name)));
        }

        // 删除整个插件目录
        std::fs::remove_dir_all(&plugin_path)
            .map_err(|e| crate::plugin_missing(format!("卸载插件失败: {e}")))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_host_new() {
        let host = PluginHost::new("/tmp/plugins");
        assert_eq!(host.plugins_dir, "/tmp/plugins");
    }

    #[test]
    fn test_load_manifest_empty() {
        let host = PluginHost::new("/tmp/plugins");
        let result = host.load_manifest("");
        assert!(result.is_err());
    }

    #[test]
    fn test_invoke_empty() {
        let host = PluginHost::new("/tmp/plugins");
        let result = host.invoke("", "test");
        assert!(result.is_err());
    }

    #[test]
    fn test_echo_plugin_lifecycle() {
        let tmp = std::env::temp_dir();
        let plugins_dir = format!("{}/test-echo-plugin", tmp.display());

        // 清理旧数据
        let _ = fs::remove_dir_all(&plugins_dir);

        // 创建插件目录结构
        let plugin_dir = format!("{}/echo", plugins_dir);
        fs::create_dir_all(&plugin_dir).unwrap();

        // 创建 manifest.json（声明 echo 能力）
        let manifest = r#"{
            "name": "echo",
            "version": "1.0.0",
            "description": "Echo plugin for testing",
            "author": "test",
            "permissions": ["echo"]
        }"#;
        fs::write(format!("{}/manifest.json", plugin_dir), manifest).unwrap();

        // 创建 echo 插件脚本（bash）- 读取一行 JSON，回显 method
        let script = r#"#!/usr/bin/env bash
read -r line
method=$(echo "$line" | python3 -c "import sys,json;print(json.loads(sys.stdin.read()).get('method',''))" 2>/dev/null)
if [ -z "$method" ]; then
    echo '{"success":false,"error":"invalid request"}'
else
    echo "{\"success\":true,\"data\":\"echoed:$method\"}"
fi
"#;
        let script_path = format!("{}/plugin", plugin_dir);
        fs::write(&script_path, script).unwrap();
        std::fs::set_permissions(&script_path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

        let host = PluginHost::new(&plugins_dir);

        // 测试加载 manifest
        let manifest = host.load_manifest("echo").expect("应能加载 manifest");
        assert_eq!(manifest.name, "echo");

        // 测试列出插件
        let plugins = host.list_plugins().expect("应能列出插件");
        assert!(plugins.contains(&"echo".to_string()));

        // 测试调用插件（通过子进程）- 使用声明的权限名 "echo"
        let result = host.invoke("echo", "echo");
        assert!(result.is_ok());
        let response = result.unwrap();
        assert_eq!(response, "echoed:echo");

        // 测试卸载后进程不残留
        host.uninstall("echo").expect("应能卸载");

        // 验证卸载后无法再调用
        let result = host.invoke("echo", "test");
        assert!(result.is_err());

        // 验证清单中不再存在
        let plugins = host.list_plugins().expect("应能列出插件");
        assert!(!plugins.contains(&"echo".to_string()));

        // 清理测试目录
        let _ = fs::remove_dir_all(&plugins_dir);
    }

    #[test]
    fn test_uninstall_nonexistent() {
        let host = PluginHost::new("/tmp/plugins");
        let result = host.uninstall("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_permission_denied_unauthorized() {
        let tmp = std::env::temp_dir();
        let plugins_dir = format!("{}/test-perm-plugin", tmp.display());

        // 清理旧数据
        let _ = fs::remove_dir_all(&plugins_dir);

        // 创建插件目录结构
        let plugin_dir = format!("{}/echo", plugins_dir);
        fs::create_dir_all(&plugin_dir).unwrap();

        // 创建 manifest.json（只声明 echo，不声明 other）
        let manifest = r#"{
            "name": "echo",
            "version": "1.0.0",
            "description": "Echo plugin for testing",
            "author": "test",
            "permissions": ["echo"]
        }"#;
        fs::write(format!("{}/manifest.json", plugin_dir), manifest).unwrap();

        // 创建 echo 插件脚本（bash）- 读取一行 JSON，回显 method
        let script = r#"#!/usr/bin/env bash
read -r line
method=$(echo "$line" | python3 -c "import sys,json;print(json.loads(sys.stdin.read()).get('method',''))" 2>/dev/null)
if [ -z "$method" ]; then
    echo '{"success":false,"error":"invalid request"}'
else
    echo "{\"success\":true,\"data\":\"echoed:$method\"}"
fi
"#;
        let script_path = format!("{}/plugin", plugin_dir);
        fs::write(&script_path, script).unwrap();
        std::fs::set_permissions(&script_path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

        let host = PluginHost::new(&plugins_dir);

        // 测试：声明的能力（echo）→ 成功
        let result = host.invoke("echo", "echo");
        assert!(result.is_ok());

        // 测试：未声明的能力（other）→ 拒绝
        let result = host.invoke("echo", "other");
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().code, 2001);

        // 清理
        let _ = fs::remove_dir_all(&plugins_dir);
    }

    #[test]
    fn test_list_plugins_empty() {
        let tmp = std::env::temp_dir();
        let plugins_dir = format!("{}/test-empty-plugins", tmp.display());

        // 创建空目录
        fs::create_dir_all(&plugins_dir).unwrap();

        let host = PluginHost::new(&plugins_dir);
        let plugins = host.list_plugins().expect("应能列出空目录");
        assert!(plugins.is_empty());

        // 清理
        let _ = fs::remove_dir_all(&plugins_dir);
    }
}
