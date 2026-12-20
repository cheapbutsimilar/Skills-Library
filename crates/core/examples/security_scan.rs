//! 보안 검사를 명령줄에서 돌려 보는 예제예요. 결과를 JSON으로 찍어요.
//!
//! ```sh
//! cargo run -p skillslib-core --example security_scan -- <폴더 또는 파일>
//! ```
//!
//! 원본(mcp-firewall)의 `scan <경로> --json --offline` 출력과 비교해서 포팅이 같은지 볼 때 써요.
//! 뒤에 `ko`나 `en`을 붙이면 앱 화면에 보내는 모양(그 언어로 푼 결과)으로 찍어요.

use skillslib_core::security::{self, l10n};
use std::path::Path;

fn main() {
    let Some(target) = std::env::args().nth(1) else {
        eprintln!("usage: security_scan <path> [ko|en]");
        std::process::exit(2);
    };
    match security::scan_path(Path::new(&target), None) {
        Ok(report) => {
            let report = match std::env::args().nth(2).as_deref() {
                Some("ko") => l10n::localize(&report, false),
                Some("en") => l10n::localize(&report, true),
                _ => report,
            };
            println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
        }
        Err(e) => {
            eprintln!("{target}: {e}");
            std::process::exit(1);
        }
    }
}
