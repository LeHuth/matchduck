//! Run existing desktop commands in a private, local packaging session over stdin.
use matchduck_core::Session;
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args_os()
        .nth(1)
        .ok_or("Pass a staging data folder")?;
    let session = Session::open(dir.into())?;
    for line in io::stdin().lock().lines() {
        let request: Value = serde_json::from_str(&line?)?;
        let command = request["command"].as_str().ok_or("Missing command")?;
        let result = match session.handle(command, request["args"].clone()) {
            Ok(data) => json!({"result":data}),
            Err(err) => json!({"error":err.to_string()}),
        };
        println!("{result}");
    }
    Ok(())
}
