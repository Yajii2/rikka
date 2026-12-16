use std::path::Path;

use anyhow::Result;

use crate::committed;

const BINDINGS: &[&str] = &[
    "//sdk/bindings/c:generated",
    "//sdk/bindings/cpp:generated",
    "//sdk/bindings/csharp:generated",
    "//sdk/bindings/go:generated",
    "//sdk/bindings/java:generated",
    "//sdk/bindings/python:generated",
    "//sdk/bindings/rust:generated",
];

pub(crate) fn regenerate(workspace: &Path) -> Result<()> {
    committed::refresh(workspace, BINDINGS)
}
