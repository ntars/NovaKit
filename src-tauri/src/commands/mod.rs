// SPDX-License-Identifier: Apache-2.0

//! `#[tauri::command]` 的唯一落点。每个文件对应一个域，命令名与 `contracts/ipc.json` 一一对应。
//!
//! 纪律（手册 18.2）：命令体只做三件事——解析参数、调 core、封装返回；
//! 业务逻辑写进 `novakit-core`，前端不知道 Tauri 存在。

pub mod about;
pub mod clipboard;
pub mod components;
pub mod diag;
pub mod dev_calc;
pub mod dev_http;
pub mod dev_password;
pub mod file;
pub mod image;
pub mod job;
pub mod media;
pub mod pdf;
pub mod ping;
pub mod settings;
pub mod sys;
pub mod text;
pub mod text_color;
pub mod text_qr;
pub mod text_textkit;
pub mod text_timestamp;
pub mod tool;
