# Action Registry & MukutistSh Workflows

## 1. Built-in System & Quick Settings Actions

| Action ID | Category | Confirmation | Execution Semantics |
|---|---|---|---|
| `sys.banyux-control-center` | `System` | None | Launches `banyux-control-center` detached |
| `sys.open-terminal` | `System` | None | Launches detected desktop terminal emulator |
| `sys.open-file-manager` | `System` | None | Opens `$HOME` in detected file manager |
| `sys.lock-screen` | `System` | None | Runs `loginctl lock-session` (`AppliedDirectly`) |
| `sys.logout` | `System` | **Required** | Runs `loginctl terminate-user $USER` |
| `sys.reboot` | `System` | **Required** | Runs `systemctl reboot` |
| `sys.shutdown` | `System` | **Required** | Runs `systemctl poweroff` |
| `set.power-balanced` / `saver` / `performance` | `Settings` | None | `AppliedDirectly` via `powerprofilesctl` when present; otherwise `OpenedSettingsPage` (`banyux-control-center` / `gnome-control-center power`) or `Unavailable` |
| `set.wifi` / `bluetooth` / `sound` / `display` / `appearance` | `Settings` | None | `OpenedSettingsPage` via desktop settings panel (`Unavailable` if none installed) |

---

## 2. Built-in Polyglot MukutistSh (`.mkti`) OS Workflows

All `@c`, `@cpp`, `@go`, and `@rust` blocks are precompiled into `/usr/lib/banyux-quick-action/precompiled/` during packaging so target Linux systems do **not** require `gcc`, `g++`, `go`, or `rustc`:

1. `wf.os.health-snapshot` (`system_snapshot.mkti` — `@c` + `@python`): Kernel `sysinfo(2)` & `statvfs(3)` probe formatted into a live RAM/load/disk summary.
2. `wf.os.port-inspector` (`listening_ports.mkti` — `@go` + `@sh`): Rootless `/proc/net/tcp` & `/proc/net/tcp6` listening socket inspector.
3. `wf.os.storage-audit` (`home_storage_brief.mkti` — `@cpp` + `@sql`): Bounded `lstat` scan of `~/Downloads`, `~/.cache`, and Trash logged to `~/.local/share/banyux/quick-action/workflow_audit.db`.
4. `wf.os.tuner-status` (`banyux_ecosystem_bridge.mkti` — `@sh` + `@rust`): Summarizes installed BANYUX tools, active `cpufreq` driver/governor, and `vm.swappiness`.
