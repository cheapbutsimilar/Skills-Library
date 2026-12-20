# Test fixtures

`malicious/` contains **inert, deliberately malicious-looking samples** used to test the
detection engines. They are never executed by the test suite (mcp-firewall only reads files),
all hosts are reserved or invalid (`*.invalid`, `example.com`, documentation IP ranges) and
no sample contains a working payload. Do not run them.

`benign/` contains clean samples that must always be reported as `SAFE`.

---

Copied unchanged from [mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall) v0.1.0 (`test/fixtures`, MIT).
Skills Library reads them in `crates/core/src/security/tests.rs` to check that its Rust port of the
scan engines gives the same verdicts as the original.
