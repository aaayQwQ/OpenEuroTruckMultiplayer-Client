//! OETM client entry point.
//! OETM 客户端程序入口。

mod app;
mod config;

fn main() -> eframe::Result<()> {
    app::run()
}
