//! Medição local de uso de recursos do próprio navegador (Linux).
//!
//! Lê `/proc` e `/sys`. Nada é gravado nem enviado a lugar nenhum. As medidas
//! são aproximadas: veja as notas na janela "Uso de recursos".

use std::collections::HashMap;
use std::fs;
use std::time::Instant;

/// Ticks de CPU por segundo (USER_HZ). É 100 na prática em Linux. Valor
/// provisório: ler o valor real exigiria `sysconf`, ou seja, código `unsafe`.
const CLOCK_TICKS_PER_SEC: f64 = 100.0;

/// Campos que usamos de `/proc/<pid>/stat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcStat {
    pub ppid: u32,
    pub cpu_ticks: u64,
}

/// Resultado de uma medição.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Usage {
    pub processes: usize,
    pub rss_kib: u64,
    /// PSS do navegador: páginas compartilhadas são rateadas entre processos.
    pub pss_kib: u64,
    /// `None` na primeira medição (precisa de duas amostras).
    pub cpu_percent: Option<f64>,
    /// Uso global da GPU, se o kernel expuser.
    pub gpu_percent: Option<u8>,
}

/// Interpreta o conteúdo de `/proc/<pid>/stat`.
///
/// O nome do processo (campo 2) fica entre parênteses e pode conter espaços e
/// parênteses, então a análise começa depois do último `)`.
pub fn parse_stat(raw: &str) -> Option<ProcStat> {
    let rest = raw.get(raw.rfind(')')? + 1..)?;
    let mut fields = rest.split_whitespace();
    let _state = fields.next()?; // campo 3
    let ppid = fields.next()?.parse().ok()?; // campo 4
    let mut fields = fields.skip(9); // campos 5 a 13
    let utime: u64 = fields.next()?.parse().ok()?; // campo 14
    let stime: u64 = fields.next()?.parse().ok()?; // campo 15
    Some(ProcStat {
        ppid,
        cpu_ticks: utime + stime,
    })
}

/// Extrai `VmRSS` (em KiB) de `/proc/<pid>/status`. Threads do kernel não têm.
pub fn parse_vmrss_kib(status: &str) -> Option<u64> {
    status.lines().find_map(|line| {
        let value = line.strip_prefix("VmRSS:")?;
        value.split_whitespace().next()?.parse().ok()
    })
}

/// Lê PSS de `/proc/<pid>/smaps_rollup`, em KiB.
pub fn parse_pss_kib(smaps_rollup: &str) -> Option<u64> {
    smaps_rollup.lines().find_map(|line| {
        let value = line.strip_prefix("Pss:")?;
        value.split_whitespace().next()?.parse().ok()
    })
}

/// Devolve `root` e todos os seus descendentes, dado o mapa pid -> ppid.
pub fn collect_tree(root: u32, parents: &HashMap<u32, u32>) -> Vec<u32> {
    let mut tree = vec![root];
    let mut index = 0;
    while index < tree.len() {
        let current = tree[index];
        index += 1;
        for (&pid, &ppid) in parents {
            if ppid == current && !tree.contains(&pid) {
                tree.push(pid);
            }
        }
    }
    tree
}

/// Formata KiB como MiB ou GiB.
pub fn format_kib(kib: u64) -> String {
    let mib = kib as f64 / 1024.0;
    if mib >= 1024.0 {
        format!("{:.2} GiB", mib / 1024.0)
    } else {
        format!("{mib:.0} MiB")
    }
}

fn read_all_stats() -> HashMap<u32, ProcStat> {
    let mut map = HashMap::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return map;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        if let Ok(raw) = fs::read_to_string(entry.path().join("stat")) {
            if let Some(stat) = parse_stat(&raw) {
                map.insert(pid, stat);
            }
        }
    }
    map
}

fn read_rss_kib(pid: u32) -> u64 {
    fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|status| parse_vmrss_kib(&status))
        .unwrap_or(0)
}

fn read_pss_kib(pid: u32) -> u64 {
    fs::read_to_string(format!("/proc/{pid}/smaps_rollup"))
        .ok()
        .and_then(|data| parse_pss_kib(&data))
        .unwrap_or(0)
}

/// Uso global da GPU, quando o driver expõe `gpu_busy_percent` (comum em AMD).
/// Em outros casos devolve `None`; não há forma genérica de medir.
fn read_gpu_busy_percent() -> Option<u8> {
    let entries = fs::read_dir("/sys/class/drm").ok()?;
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            if !name.starts_with("card") || name.contains('-') {
                return None;
            }
            let raw = fs::read_to_string(entry.path().join("device/gpu_busy_percent")).ok()?;
            raw.trim().parse::<u8>().ok()
        })
        .max()
}

/// Medidor com estado, para calcular CPU a partir de duas amostras.
pub struct Sampler {
    root: u32,
    last: Option<(Instant, u64)>,
}

impl Sampler {
    pub fn new() -> Self {
        Self {
            root: std::process::id(),
            last: None,
        }
    }

    pub fn sample(&mut self) -> Usage {
        let stats = read_all_stats();
        let parents: HashMap<u32, u32> = stats.iter().map(|(&pid, s)| (pid, s.ppid)).collect();
        let tree = collect_tree(self.root, &parents);

        let rss_kib = tree.iter().map(|&pid| read_rss_kib(pid)).sum();
        let pss_kib = tree.iter().map(|&pid| read_pss_kib(pid)).sum();
        let total_ticks: u64 = tree
            .iter()
            .filter_map(|pid| stats.get(pid))
            .map(|s| s.cpu_ticks)
            .sum();

        let now = Instant::now();
        let cpu_percent = self.last.and_then(|(then, ticks_then)| {
            let elapsed = now.duration_since(then).as_secs_f64();
            if elapsed <= 0.0 {
                return None;
            }
            let delta = total_ticks.saturating_sub(ticks_then) as f64;
            Some(delta / CLOCK_TICKS_PER_SEC / elapsed * 100.0)
        });
        self.last = Some((now, total_ticks));

        Usage {
            processes: tree.len(),
            rss_kib,
            pss_kib,
            cpu_percent,
            gpu_percent: read_gpu_busy_percent(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_stat_reads_ppid_and_cpu_ticks() {
        let raw = "4242 (Web Content) S 4000 4242 4242 0 -1 4194560 100 0 0 0 150 50 0 0 20 0 1 0 100 1000000 500";
        assert_eq!(
            parse_stat(raw),
            Some(ProcStat {
                ppid: 4000,
                cpu_ticks: 200
            })
        );
    }

    #[test]
    fn parse_stat_handles_parentheses_in_process_name() {
        let raw = "7 (x) S 99 (y) R 1 7 7 0 -1 0 0 0 0 0 10 5 0 0";
        assert_eq!(
            parse_stat(raw),
            Some(ProcStat {
                ppid: 1,
                cpu_ticks: 15
            })
        );
    }

    #[test]
    fn parse_stat_rejects_malformed_input() {
        assert_eq!(parse_stat("garbage"), None);
        assert_eq!(parse_stat("1 (a) S 0 1"), None);
        assert_eq!(parse_stat(""), None);
    }

    #[test]
    fn parse_vmrss_reads_kib() {
        let status = "Name:\tfoo\nVmPeak:\t  999 kB\nVmRSS:\t  12345 kB\nThreads:\t3\n";
        assert_eq!(parse_vmrss_kib(status), Some(12345));
    }

    #[test]
    fn parse_vmrss_is_none_without_vmrss() {
        assert_eq!(parse_vmrss_kib("Name:\tkthreadd\nState:\tS\n"), None);
    }

    #[test]
    fn parse_pss_reads_kib() {
        assert_eq!(
            parse_pss_kib("Rss: 2048 kB\nPss: 1536 kB\nShared_Clean: 512 kB\n"),
            Some(1536)
        );
    }

    #[test]
    fn parse_pss_is_none_without_pss() {
        assert_eq!(parse_pss_kib("Rss: 2048 kB\n"), None);
    }

    #[test]
    fn collect_tree_returns_root_and_descendants_only() {
        let parents: HashMap<u32, u32> = [(10, 1), (11, 10), (12, 11), (13, 10), (20, 1)]
            .into_iter()
            .collect();
        let mut tree = collect_tree(10, &parents);
        tree.sort_unstable();
        assert_eq!(tree, vec![10, 11, 12, 13]);
    }

    #[test]
    fn format_kib_uses_mib_and_gib() {
        assert_eq!(format_kib(2048), "2 MiB");
        assert_eq!(format_kib(1_048_576), "1.00 GiB");
    }
}
