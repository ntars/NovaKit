// SPDX-License-Identifier: Apache-2.0

//! NovaKit 的业务核心：不依赖 tauri，不知道「前端」存在（手册 18.2 第三条不许）。

pub mod confirm;
pub mod contracts;
pub mod error;
pub mod fs;
pub mod proc;
pub mod settings;
