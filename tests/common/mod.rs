use std::{path::Path, process::Command};

pub fn ie_command(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ie"));
    command.current_dir(dir).env_clear();
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    command
}
