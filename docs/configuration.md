# Configuration Guide

Configuration lives at `~/.config/banyux/quick-action/config.json` (permissions `0600`, `schema_version = 1`), and usage history lives at `~/.local/share/banyux/quick-action/history.json`.

## Example `config.json`

```json
{
  "schema_version": 1,
  "theme": "dark",
  "shortcut_accelerator": "<Ctrl><Alt>space",
  "enabled_categories": [
    "application",
    "file",
    "folder",
    "system",
    "settings",
    "custom",
    "workflow"
  ],
  "file_search": {
    "roots": [
      "/home/user/Documents",
      "/home/user/Downloads",
      "/home/user/Projects"
    ],
    "max_depth": 4,
    "max_entries": 4000,
    "include_hidden": false
  },
  "favorites": [
    "sys.banyux-control-center",
    "wf.os.health-snapshot"
  ],
  "custom_actions": [
    {
      "id": "open-banyux-project",
      "name": "Open BANYUX Workspace",
      "description": "Open BANYUX OS folder in file manager",
      "executable": "xdg-open",
      "args": ["/home/user/Projects"],
      "working_dir": "/home/user/Projects",
      "keywords": ["dev", "code"],
      "shortcut_hint": null,
      "enabled": true,
      "favorite": true
    }
  ],
  "registered_workflows": [
    {
      "id": "my-report",
      "name": "Custom MukutistSh Report",
      "description": "Runs personal .mkti workflow",
      "script_path": "/home/user/.config/banyux/quick-action/my_report.mkti",
      "args": [],
      "timeout_secs": 30,
      "expected_sha256": null,
      "enabled": true
    }
  ]
}
```

If `config.json` becomes malformed, Quick Action automatically preserves a backup at `config.json.corrupt` and falls back cleanly to safe defaults.
