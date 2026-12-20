//! 보안 검사를 명령줄에서 돌려 보는 예제예요. 결과를 JSON으로 찍어요.
//!
//! ```sh
//! cargo run -p skillslib-core --example security_scan -- <폴더 또는 파일>
//! ```
//!
//! 원본(mcp-firewall)의 `scan <경로> --json --offline` 출력과 비교해서 포팅이 같은지 볼 때 써요.

use skillslib_core::security;
use std::path::Path;

fn main() {
    let Some(target) = std::env::args().nth(1) else {
        eprintln!("usage: security_scan <path>");
        std::process::exit(2);
    };
    match security::scan_path(Path::new(&target), None) {
        Ok(report) => println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default()),
        Err(e) => {
            eprintln!("{target}: {e}");
            std::process::exit(1);
        }
    }
}
