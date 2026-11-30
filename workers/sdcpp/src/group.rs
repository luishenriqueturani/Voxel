//! Isola o `sd-cli` num grupo próprio e mata o grupo (filho HIP incluso).

use std::process::{Child, Command};
use std::time::Duration;

/// O filho vira líder do próprio grupo. Os netos herdam esse grupo.
pub(crate) fn isolate(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    let _ = command.process_group(0);
}

/// O kernel devolve `ETXTBSY` se o `exec` cair no mesmo inode ainda mapeado.
pub(crate) fn spawn(command: &mut Command) -> Result<Child, String> {
    let mut last = String::from("não foi possível iniciar o processo");
    for _ in 0..25 {
        match command.spawn() {
            Ok(child) => return Ok(child),
            Err(error) if error.raw_os_error() == Some(26) => {
                last = error.to_string();
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Err(last)
}

/// O líder já saiu ou ficou zumbi: netos ainda podem segurar o stdout.
pub(crate) fn leader_finished(pid: u32) -> bool {
    let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return true;
    };
    let Some((_, rest)) = stat.rsplit_once(')') else {
        return false;
    };
    rest.split_whitespace().next() == Some("Z")
}

/// `SIGKILL` no líder e no resto do grupo. `pgid` 0 é ignorado para não atingir a sessão atual.
pub(crate) fn kill(pgid: u32) {
    if pgid == 0 {
        return;
    }
    let _ = Command::new("kill")
        .args(["-9", "--", &pgid.to_string()])
        .stderr(std::process::Stdio::null())
        .status();
    let _ = Command::new("kill")
        .args(["-9", "--", &format!("-{pgid}")])
        .stderr(std::process::Stdio::null())
        .status();
}

/// Mata o grupo no `Drop`. Precisa cair **antes** do `wait` do líder, senão o
/// PID vira de outro processo e o `SIGKILL` no grupo acerta teste/job alheio.
#[must_use]
pub(crate) struct Guard {
    pgid: u32,
}

impl Guard {
    pub(crate) fn new(pgid: u32) -> Self {
        Self { pgid }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        kill(self.pgid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_pgid_zero_nao_mata_a_sessao() {
        kill(0);
        drop(Guard::new(0));
    }

    #[test]
    fn o_pid_inexistente_ja_terminou() {
        assert!(leader_finished(u32::MAX));
    }
}
