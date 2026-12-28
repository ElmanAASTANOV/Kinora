//! Kinora: a media server for the home network, small enough for a Raspberry Pi Zero W.
mod door;
mod library;
mod mp4;
mod names;
mod nfo;
mod pictures;
mod server;
mod upload;

use anyhow::{Context, Result, bail};
use std::{env, path::{Path, PathBuf}, time::Duration};

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let word = |i: usize| args.get(i).and_then(|a| a.to_str());
    match word(0) {
        // the program starts itself like this to make one picture
        Some("picture") if args.len() == 7 => {
            let number = |i| word(i).and_then(|n| n.parse::<u64>().ok()).context("not a number");
            let (w, h, tone) = pictures::make(Path::new(&args[1]), number(2)?, number(3)?, Path::new(&args[4]), &[number(5)? as u32, number(6)? as u32])?;
            println!("{w} {h} {tone}");
            Ok(())
        }
        None => serve(),
        Some("--version") => { println!("kinora {}", env!("CARGO_PKG_VERSION")); Ok(()) }
        _ => bail!("Kinora takes its settings from the environment:\n  KINORA_MOVIES    folder with the movies (./movies)\n  KINORA_DATA      folder for the database and the pictures (./data)\n  KINORA_PASSWORD  whoever knows it may upload; without it, uploading is off\n  PORT             where to listen (4700)"),
    }
}

fn serve() -> Result<()> {
    let folder = |name: &str, other: &str| env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| other.into());
    let port = env::var("PORT").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| "4700".into());
    let Ok(port) = port.parse::<u16>() else { bail!("PORT is not a port number: {port}") };
    // the whole path, so that a message says where Kinora looks
    let movies = std::path::absolute(folder("KINORA_MOVIES", "movies"))?;
    let chosen = env::var_os("KINORA_MOVIES").is_some_and(|v| !v.is_empty());
    // the port first: a second Kinora must not touch the files of the one that runs
    let listener = server::listen(port)?;
    let lib = library::Library::open(movies, folder("KINORA_DATA", "data"))?;
    if !lib.movies.exists() {
        // a folder that somebody chose may lie on a disk that isn't plugged in: a new one would fill the memory card instead
        if chosen { eprintln!("The movie folder {} is not there. Create it, or plug in its disk; Kinora then finds it by itself.", lib.movies.display()) }
        else { std::fs::create_dir_all(&lib.movies).with_context(|| format!("cannot create {}", lib.movies.display()))? }
    }
    println!("Kinora shows {} at http://{}:{port}", lib.movies.display(), host());
    lib.refresh(Duration::ZERO);
    let password = env::var("KINORA_PASSWORD").ok().filter(|p| !p.is_empty());
    if password.is_none() { println!("Uploading is off. To turn it on, start Kinora with KINORA_PASSWORD.") }
    let door = door::Door::new(password, &lib.data)?;
    server::run(server::App { lib, door, uploads: Default::default() }, listener)
}

fn host() -> String {
    let name = std::fs::read_to_string("/etc/hostname").unwrap_or_default();
    if name.trim().is_empty() { "localhost".into() } else { format!("{}.local", name.trim()) }
}
