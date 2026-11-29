// SPDX-License-Identifier: Apache-2.0

//! 进程层：外部程序一律经 [`runner::Runner`]，禁裸 `std::process::Command`（手册 688）。

pub mod cancel;
pub mod runner;
