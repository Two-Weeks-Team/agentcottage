use std::io::{BufRead, Write};

pub(crate) const SCHEMA: &str = "agentcottage.h1.stream-development.v1";

pub(crate) fn serve(_input: &mut impl BufRead, _output: &mut impl Write) -> Result<(), String> {
    Err("streamed inquiry is not implemented".into())
}
