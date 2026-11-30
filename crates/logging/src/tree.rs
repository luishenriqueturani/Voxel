//! Isola o filho num grupo próprio e mata o grupo inteiro no encerramento.

use std::process::Command;

#[cfg(test)]
use std::time::{Duration, Instant};

#[cfg(test)]
const GROUP_WAIT: Duration = Duration::from_secs(2);
#[cfg(test)]
const GROUP_POLL: Duration = Duration::from_millis(50);

/// O filho vira líder do próprio grupo. Os netos herdam esse grupo.
pub(crate) fn isolate(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    let _ = command.process_group(0);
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

/// Espera o grupo esvaziar depois do `SIGKILL`.
#[cfg(test)]
pub(crate) fn wait_gone(pgid: u32) {
    if pgid == 0 {
        return;
    }
    let deadline = Instant::now() + GROUP_WAIT;
    let target = format!("-{pgid}");
    while Instant::now() < deadline {
        let alive = Command::new("kill")
            .args(["-0", "--", &target])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if !alive {
            return;
        }
        std::thread::sleep(GROUP_POLL);
    }
}

/// Mata o grupo e espera os membros sumirem.
#[cfg(test)]
pub(crate) fn reap(pgid: u32) {
    kill(pgid);
    wait_gone(pgid);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::path::Path;
    use std::process::Stdio;

    fn process_alive(pid: u32) -> bool {
        Path::new(&format!("/proc/{pid}")).exists()
    }

    #[test]
    fn o_pgid_zero_nao_mata_a_sessao() {
        kill(0);
        wait_gone(0);
        reap(0);
    }

    #[test]
    fn o_reap_mata_o_neto_do_grupo() {
        let mut command = Command::new("sh");
        command
            .arg("-c")
            .arg("sleep 30 & echo $!; wait")
            .stdout(Stdio::piped());
        isolate(&mut command);
        let mut child = command.spawn().expect("grupo de teste");
        let pgid = child.id();
        let stdout = child.stdout.take().expect("stdout");
        let mut line = String::new();
        BufReader::new(stdout)
            .read_line(&mut line)
            .expect("pid do neto");
        let neto: u32 = line.trim().parse().expect("pid numérico");
        assert!(
            process_alive(neto),
            "o neto precisa estar vivo antes do reap"
        );
        reap(pgid);
        let _ = child.wait();
        let deadline = Instant::now() + Duration::from_secs(2);
        while process_alive(neto) {
            assert!(
                Instant::now() < deadline,
                "o neto {neto} ainda está vivo depois de matar o grupo"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
