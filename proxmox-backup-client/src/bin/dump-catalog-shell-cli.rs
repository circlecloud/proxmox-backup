use anyhow::Error;

#[cfg(unix)]
fn main() -> Result<(), Error> {
    use proxmox_router::cli::*;
    use proxmox_schema::format::*;

    use pbs_client::catalog_shell::catalog_shell_cli;

    match catalog_shell_cli() {
        CommandLineInterface::Nested(map) => {
            let usage = generate_nested_usage("", &map, DocumentationFormat::ReST);
            println!("{}", usage);
        }
        _ => unreachable!(),
    }

    Ok(())
}

#[cfg(not(unix))]
fn main() -> Result<(), Error> {
    eprintln!("catalog shell CLI is not supported on this platform");
    std::process::exit(1);
}
