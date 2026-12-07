use crate::config::Config;
use crate::package::models::{Package, PackageSource};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    Install,
    Remove,
    Update,
    CleanCache,
    InstallYay,
    InstallFlatpak,
    AddFlathub,
}

#[derive(Debug)]
pub struct OperationOutput {
    pub success: bool,
    pub log: Vec<String>,
    /// Known only when every requested command completed successfully.
    pub completed_packages: Option<usize>,
}

#[derive(Debug, Clone)]
struct CommandSpec {
    program: String,
    args: Vec<String>,
}

impl CommandSpec {
    fn new(program: impl Into<String>, args: &[&str]) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        }
    }
}

pub fn execute(
    kind: OperationKind,
    packages: &[Package],
    remove_dependencies: bool,
    config: &Config,
) -> OperationOutput {
    if kind == OperationKind::InstallYay {
        return install_yay();
    }

    let commands = commands_for(kind, packages, remove_dependencies, config);
    let mut output = OperationOutput {
        success: true,
        log: Vec::new(),
        completed_packages: None,
    };
    for command in commands {
        match run_interactive(&command.program, &command.args) {
            Ok((status, mut log)) => {
                output.log.append(&mut log);
                if !status.success() {
                    output.success = false;
                    break;
                }
            }
            Err(error) => {
                output.success = false;
                output.log.push(format!("Could not start command: {error}"));
                break;
            }
        }
    }
    if output.success {
        output.completed_packages = Some(match kind {
            OperationKind::Install | OperationKind::Remove => packages.len(),
            _ => 0,
        });
    }
    output
}

fn commands_for(
    kind: OperationKind,
    packages: &[Package],
    remove_dependencies: bool,
    config: &Config,
) -> Vec<CommandSpec> {
    match kind {
        OperationKind::Install => install_commands(packages, &config.aur_helper_path),
        OperationKind::Remove => remove_commands(packages, remove_dependencies),
        OperationKind::Update => vec![CommandSpec::new(
            &config.aur_helper_path,
            &crate::system::updates::command_args(),
        )],
        OperationKind::CleanCache => vec![CommandSpec::new("sudo", &["paccache", "-r"])],
        OperationKind::InstallFlatpak => {
            vec![CommandSpec::new("sudo", &["pacman", "-S", "flatpak"])]
        }
        OperationKind::AddFlathub => vec![CommandSpec::new(
            "flatpak",
            &[
                "remote-add",
                "--user",
                "--if-not-exists",
                "flathub",
                "https://dl.flathub.org/repo/flathub.flatpakrepo",
            ],
        )],
        OperationKind::InstallYay => Vec::new(),
    }
}

fn install_commands(packages: &[Package], aur_helper: &str) -> Vec<CommandSpec> {
    let official = names_for(packages, PackageSource::Official);
    let aur = names_for(packages, PackageSource::Aur);
    let local = packages
        .iter()
        .filter(|package| package.source == PackageSource::Local)
        .map(|package| package.command_reference().to_owned())
        .collect::<Vec<_>>();
    let mut commands = Vec::new();
    if !official.is_empty() {
        let mut args = vec!["pacman".to_owned(), "-S".to_owned(), "--".to_owned()];
        args.extend(official);
        commands.push(CommandSpec::new("sudo", &string_refs(&args)));
    }
    if !aur.is_empty() {
        let mut args = vec!["-S".to_owned()];
        if !aur.is_empty() {
            args.push("--aur".to_owned());
        }
        args.push("--".to_owned());
        args.extend(aur);
        commands.push(CommandSpec::new(aur_helper, &string_refs(&args)));
    }
    if !local.is_empty() {
        let mut args = vec!["pacman".to_owned(), "-U".to_owned(), "--".to_owned()];
        args.extend(local);
        commands.push(CommandSpec::new("sudo", &string_refs(&args)));
    }
    for package in packages
        .iter()
        .filter(|package| package.source == PackageSource::Flatpak)
    {
        let remote = package
            .repository
            .split(',')
            .next()
            .unwrap_or_default()
            .trim();
        commands.push(CommandSpec::new(
            "flatpak",
            &["install", "--", remote, package.command_reference()],
        ));
    }
    commands
}

fn remove_commands(packages: &[Package], remove_dependencies: bool) -> Vec<CommandSpec> {
    let mut arch = names_for(packages, PackageSource::Official);
    arch.extend(names_for(packages, PackageSource::Aur));
    let mut commands = Vec::new();
    if !arch.is_empty() {
        let mut args = vec!["pacman".to_owned()];
        args.push(if remove_dependencies { "-Rs" } else { "-R" }.to_owned());
        args.push("--".to_owned());
        args.extend(arch);
        commands.push(CommandSpec::new("sudo", &string_refs(&args)));
    }
    let has_flatpak = packages
        .iter()
        .any(|package| package.source == PackageSource::Flatpak);
    for package in packages
        .iter()
        .filter(|package| package.source == PackageSource::Flatpak)
    {
        commands.push(CommandSpec::new(
            "flatpak",
            &["uninstall", "--", package.command_reference()],
        ));
    }
    if has_flatpak && remove_dependencies {
        // Flatpak's unused-runtime cleanup is a distinct transaction, not an
        // option that can be combined with explicitly selected application refs.
        commands.push(CommandSpec::new("flatpak", &["uninstall", "--unused"]));
    }
    commands
}

fn names_for(packages: &[Package], source: PackageSource) -> Vec<String> {
    packages
        .iter()
        .filter(|package| package.source == source)
        .map(|package| package.name.clone())
        .collect()
}

fn string_refs(values: &[String]) -> Vec<&str> {
    values.iter().map(String::as_str).collect()
}

/// stdin remains attached to the real TTY, so sudo and package managers can ask
/// questions normally. Output is forwarded immediately and also kept in memory.
fn run_interactive(program: &str, args: &[String]) -> io::Result<(ExitStatus, Vec<String>)> {
    run_interactive_at(program, args, None)
}

fn run_interactive_at(
    program: &str,
    args: &[String],
    directory: Option<&Path>,
) -> io::Result<(ExitStatus, Vec<String>)> {
    println!("\n$ {program} {}", args.join(" "));
    io::stdout().flush()?;
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(directory) = directory {
        command.current_dir(directory);
    }
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let out = thread::spawn(move || forward_output(stdout, false));
    let err = thread::spawn(move || forward_output(stderr, true));
    let status = child.wait()?;
    let mut log = out.join().unwrap_or_default();
    log.extend(err.join().unwrap_or_default());
    log.insert(0, format!("$ {program} {}", args.join(" ")));
    log.push(format!("Process status: {status}"));
    Ok((status, log))
}

/// Forward chunks instead of waiting for newlines: confirmation prompts often
/// do not end with a newline and must remain visible while the child waits.
fn forward_output(mut reader: impl Read, stderr: bool) -> Vec<String> {
    let mut captured = Vec::new();
    let mut buffer = [0_u8; 4096];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                let chunk = &buffer[..count];
                captured.extend_from_slice(chunk);
                let result = if stderr {
                    let mut output = io::stderr().lock();
                    output.write_all(chunk).and_then(|()| output.flush())
                } else {
                    let mut output = io::stdout().lock();
                    output.write_all(chunk).and_then(|()| output.flush())
                };
                if result.is_err() {
                    break;
                }
            }
            Err(error) => {
                captured.extend_from_slice(format!("\nOutput error: {error}\n").as_bytes());
                break;
            }
        }
    }
    String::from_utf8_lossy(&captured)
        .lines()
        .map(str::to_owned)
        .collect()
}

fn install_yay() -> OperationOutput {
    let mut output = OperationOutput {
        success: false,
        log: Vec::new(),
        completed_packages: None,
    };
    // Building in a fresh user-owned directory ensures makepkg never runs as root
    // and prevents an existing PKGBUILD from being silently reused.
    let directory = std::env::temp_dir().join(format!("raven-yay-{}", std::process::id()));
    if directory.exists() {
        let _ = fs::remove_dir_all(&directory);
    }
    if let Err(error) = fs::create_dir(&directory) {
        output.log.push(error.to_string());
        return output;
    }
    let source = directory.join("yay");
    let steps = [
        (
            "git",
            vec![
                "clone".to_owned(),
                "https://github.com/Jguer/yay.git".to_owned(),
                source.to_string_lossy().into_owned(),
            ],
        ),
        (
            "less",
            vec![source.join("PKGBUILD").to_string_lossy().into_owned()],
        ),
        ("makepkg", vec!["-s".to_owned()]),
    ];
    for (program, args) in steps {
        let result = if program == "makepkg" {
            run_interactive_in(program, &args, &source)
        } else {
            run_interactive(program, &args)
        };
        match result {
            Ok((status, mut log)) if status.success() => output.log.append(&mut log),
            Ok((status, mut log)) => {
                output.log.append(&mut log);
                output.log.push(format!("Step failed: {status}"));
                return output;
            }
            Err(error) => {
                output.log.push(format!("{program}: {error}"));
                return output;
            }
        }
    }
    let artifacts = match package_artifacts(&source) {
        Ok(paths) if !paths.is_empty() => paths,
        Ok(_) => {
            output
                .log
                .push("makepkg did not produce a .pkg.tar.zst package".into());
            return output;
        }
        Err(error) => {
            output.log.push(error.to_string());
            return output;
        }
    };
    let mut args = vec!["pacman".to_owned(), "-U".to_owned(), "--".to_owned()];
    args.extend(
        artifacts
            .iter()
            .map(|path| path.to_string_lossy().into_owned()),
    );
    match run_interactive("sudo", &args) {
        Ok((status, mut log)) => {
            output.success = status.success();
            output.completed_packages = status.success().then_some(1);
            output.log.append(&mut log);
        }
        Err(error) => output.log.push(error.to_string()),
    }
    output
}

fn package_artifacts(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(directory)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().ends_with(".pkg.tar.zst"))
        })
        .collect::<Vec<_>>();
    paths.sort();
    Ok(paths)
}

fn run_interactive_in(
    program: &str,
    args: &[String],
    directory: &Path,
) -> io::Result<(ExitStatus, Vec<String>)> {
    println!("\n$ cd {}", directory.display());
    run_interactive_at(program, args, Some(directory))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, source: PackageSource) -> Package {
        Package::new(name, source)
    }

    #[test]
    fn install_commands_keep_arguments_separate_and_sources_distinct() {
        let packages = vec![
            package("official package", PackageSource::Official),
            package("aur", PackageSource::Aur),
        ];
        let commands = install_commands(&packages, "yay");
        assert_eq!(commands[0].program, "sudo");
        assert_eq!(commands[0].args, ["pacman", "-S", "--", "official package"]);
        assert_eq!(commands[1].args, ["-S", "--aur", "--", "aur"]);
    }

    #[test]
    fn update_is_one_full_yay_transaction() {
        let commands = commands_for(OperationKind::Update, &[], false, &Config::default());
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].args, ["-Syu"]);
    }

    #[test]
    fn removal_never_uses_forced_dependency_flags() {
        let commands = remove_commands(&[package("demo", PackageSource::Official)], true);
        assert_eq!(commands[0].args, ["pacman", "-Rs", "--", "demo"]);
        assert!(!commands[0].args.iter().any(|arg| arg.contains("dd")));
    }

    #[test]
    fn flatpak_commands_use_real_application_ids_and_optional_cleanup() {
        let mut package = package("Discord", PackageSource::Flatpak);
        package.reference = Some("com.discordapp.Discord".into());
        package.repository = "flathub".into();
        let install = install_commands(&[package.clone()], "yay");
        assert_eq!(
            install[0].args,
            ["install", "--", "flathub", "com.discordapp.Discord"]
        );
        let remove = remove_commands(&[package], true);
        assert_eq!(
            remove[0].args,
            ["uninstall", "--", "com.discordapp.Discord"]
        );
        assert_eq!(remove[1].args, ["uninstall", "--unused"]);
    }

    #[test]
    fn failed_child_process_is_reported_without_hiding_output() {
        let (status, log) = run_interactive("false", &[]).unwrap();
        assert!(!status.success());
        assert!(log.iter().any(|line| line.contains("Process status")));
    }
}
