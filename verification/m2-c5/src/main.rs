use std::env;
use std::path::Path;
use std::process::ExitCode;

use m2_c5::comp1::{
    check_from_paths as check_comp1_from_paths, generate_from_paths as generate_comp1_from_paths,
};
use m2_c5::{check_from_paths, generate_from_paths};

const USAGE: &str = "usage:\n  m2-c5 generate <input.json> <output.json>\n  m2-c5 check <input.json> <expected.json>\n  m2-c5 generate-comp1 <input.json> <output.json>\n  m2-c5 check-comp1 <input.json> <expected.json>";

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let command = args.next().ok_or_else(|| USAGE.to_string())?;
    match command.as_str() {
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        "generate" => {
            let fixture = args.next().ok_or_else(|| USAGE.to_string())?;
            let output = args.next().ok_or_else(|| USAGE.to_string())?;
            if args.next().is_some() {
                return Err(USAGE.to_string());
            }
            let (fixture_sha, output_sha) =
                generate_from_paths(Path::new(&fixture), Path::new(&output))
                    .map_err(|e| e.to_string())?;
            println!("fixture_sha256={fixture_sha}");
            println!("output_sha256={output_sha}");
            Ok(())
        }
        "check" => {
            let fixture = args.next().ok_or_else(|| USAGE.to_string())?;
            let expected = args.next().ok_or_else(|| USAGE.to_string())?;
            if args.next().is_some() {
                return Err(USAGE.to_string());
            }
            match check_from_paths(Path::new(&fixture), Path::new(&expected)) {
                Ok((fixture_sha, output_sha)) => {
                    println!("fixture_sha256={fixture_sha}");
                    println!("output_sha256={output_sha}");
                    println!("result=match");
                    Ok(())
                }
                Err(error) => Err(error.to_string()),
            }
        }
        "generate-comp1" => {
            let fixture = args.next().ok_or_else(|| USAGE.to_string())?;
            let output = args.next().ok_or_else(|| USAGE.to_string())?;
            if args.next().is_some() {
                return Err(USAGE.to_string());
            }
            let (fixture_sha, output_sha) =
                generate_comp1_from_paths(Path::new(&fixture), Path::new(&output))
                    .map_err(|e| e.to_string())?;
            println!("fixture_sha256={fixture_sha}");
            println!("output_sha256={output_sha}");
            Ok(())
        }
        "check-comp1" => {
            let fixture = args.next().ok_or_else(|| USAGE.to_string())?;
            let expected = args.next().ok_or_else(|| USAGE.to_string())?;
            if args.next().is_some() {
                return Err(USAGE.to_string());
            }
            match check_comp1_from_paths(Path::new(&fixture), Path::new(&expected)) {
                Ok((fixture_sha, output_sha)) => {
                    println!("fixture_sha256={fixture_sha}");
                    println!("output_sha256={output_sha}");
                    println!("result=match");
                    Ok(())
                }
                Err(error) => Err(error.to_string()),
            }
        }
        other => Err(format!("unknown command `{other}`\n{USAGE}")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
