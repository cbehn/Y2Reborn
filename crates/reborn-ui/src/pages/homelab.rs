//! Settings → Home Lab: hub, status diagnostics, cron jobs, and QR setup.
use super::*;

pub(crate) const HOMELAB_STATUS: &str = "status";
pub(crate) const HOMELAB_CRON: &str = "cron";
pub(crate) const HOMELAB_SETUP: &str = "setup";
pub(crate) const HOMELAB_TAILSCALE: &str = "tailscale";
pub(crate) const HOMELAB_TAILSCALE_QR: &str = "tailscale_qr";
pub(crate) const HOMELAB_SSH: &str = "ssh";
pub(crate) const HOMELAB_SSH_QR: &str = "ssh_qr";
pub(crate) const HOMELAB_NAVIDROME: &str = "navidrome";
pub(crate) const HOMELAB_NAVIDROME_PROMPT: &str = "navidrome_prompt";
pub(crate) const HOMELAB_NAVIDROME_FORCE_WARN: &str = "navidrome_force_warn";
pub(crate) const HOMELAB_RADIO: &str = "radio";

/// Short value summary shown on the Settings root row.
pub(super) fn summary(m: &AppModel) -> String {
    let hl = &m.platform.homelab;
    if !hl.observed {
        return String::new();
    }
    if hl.status.travel_mode {
        return "Travel Mode".to_owned();
    }
    if hl.status.tailscale_connected {
        return "Tailscale".to_owned();
    }
    hl.status.wifi_state.clone()
}

/// Short value summary for Settings → Tailscale.
pub(super) fn tailscale_summary(m: &AppModel) -> String {
    let hl = &m.platform.homelab;
    if hl.tailscale_observed {
        let ts = &hl.tailscale;
        if ts.connected {
            return if ts.ip.is_empty() {
                "Connected".into()
            } else {
                ts.ip.clone()
            };
        }
        return match ts.state.as_str() {
            "NeedsLogin" => "Sign In".into(),
            "NeedsMachineAuth" => "Pending".into(),
            "Travel Mode" => "Travel Mode".into(),
            "Stopped" => "Off".into(),
            other if !other.is_empty() => other.to_owned(),
            _ => "Off".into(),
        };
    }
    if hl.observed && hl.status.tailscale_connected {
        return hl.status.tailscale_ip.clone();
    }
    String::new()
}

/// Short value summary for Settings → SSH.
pub(super) fn ssh_summary(m: &AppModel) -> String {
    let hl = &m.platform.homelab;
    if !hl.ssh_observed {
        return String::new();
    }
    if hl.ssh.running {
        if hl.ssh.active_sessions > 0 {
            return format!("On ({})", hl.ssh.active_sessions);
        }
        return "On".into();
    }
    "Off".into()
}

/// Short value summary for Settings → Home Lab → Navidrome Sync.
pub(super) fn navidrome_summary(m: &AppModel) -> String {
    let hl = &m.platform.homelab;
    if !hl.navidrome_observed {
        return String::new();
    }
    let nv = &hl.navidrome;
    if nv.progress.state == "running" {
        return "Syncing".into();
    }
    if !nv.configured {
        return "Setup".into();
    }
    if !nv.last_sync.timestamp.is_empty() && !nv.last_sync.ok {
        return "Attention".into();
    }
    "Ready".into()
}

/// Short value summary for Settings → Home Lab → Radio.
pub(super) fn radio_summary(m: &AppModel) -> String {
    let hl = &m.platform.homelab;
    if !hl.radio_observed {
        return String::new();
    }
    let count = hl.radio.stations.len();
    if count == 0 {
        "Setup".into()
    } else if count == 1 {
        "1 stn".into()
    } else {
        format!("{count} stn")
    }
}

/// Build the `Screen::HomeLab` page for the active navigation filter.
pub(super) fn page(ui: &Ui, m: &AppModel) -> Page {
    match m.navigation.filter.as_str() {
        HOMELAB_STATUS => status_page(m),
        HOMELAB_CRON => cron_page(m),
        HOMELAB_SETUP => setup_page(m),
        HOMELAB_TAILSCALE => tailscale_page(ui, m),
        HOMELAB_TAILSCALE_QR => tailscale_qr_page(m),
        HOMELAB_SSH => ssh_page(ui, m),
        HOMELAB_SSH_QR => ssh_qr_page(m),
        HOMELAB_NAVIDROME => navidrome_page(m),
        HOMELAB_NAVIDROME_PROMPT => navidrome_prompt_page(m),
        HOMELAB_NAVIDROME_FORCE_WARN => navidrome_force_warn_page(),
        HOMELAB_RADIO => radio_page(m),
        _ => hub_page(m),
    }
}

fn hub_page(m: &AppModel) -> Page {
    let hl = &m.platform.homelab;
    let status_val = if !hl.observed {
        "Inspect".to_owned()
    } else if hl.status.travel_mode {
        "Offline".to_owned()
    } else if hl.status.tailscale_connected {
        "Tailscale".to_owned()
    } else {
        hl.status.wifi_state.clone()
    };
    Page::rows(vec![
        row("Home Lab Status", "homelab_status", status_val).with_kind(RowKind::Chevron),
        row("Navidrome Sync", "homelab_navidrome", navidrome_summary(m))
            .with_kind(RowKind::Chevron),
        row("Tailscale", "homelab_tailscale", tailscale_summary(m)).with_kind(RowKind::Chevron),
        row("SSH", "homelab_ssh", ssh_summary(m)).with_kind(RowKind::Chevron),
        row("Travel / Offline Mode", "homelab_travel", "")
            .with_kind(RowKind::Toggle(hl.status.travel_mode)),
        row("Home Lab Setup", "homelab_setup", "QR Code").with_kind(RowKind::Chevron),
    ])
}

fn status_page(m: &AppModel) -> Page {
    let hl = &m.platform.homelab;
    let cron_val = if hl.cron_jobs.is_empty() {
        String::new()
    } else {
        let on = hl.cron_jobs.iter().filter(|j| j.enabled).count();
        format!("{on}/{} on", hl.cron_jobs.len())
    };
    if !hl.observed {
        return Page {
            hero: Some(Hero {
                title: "Checking Home Lab…".into(),
                body: "Reading Wi-Fi, Tailscale, storage, and services.".into(),
            }),
            rows: vec![
                row("Refresh", "homelab_status_refresh", ""),
                row("Cron Jobs", "homelab_cron", cron_val).with_kind(RowKind::Chevron),
                row("Radio Settings", "homelab_radio", radio_summary(m))
                    .with_kind(RowKind::Chevron),
            ],
            ..Default::default()
        };
    }
    let st = &hl.status;
    let wifi = if st.wifi_ssid.is_empty() {
        st.wifi_state.clone()
    } else if st.wifi_ip.is_empty() {
        st.wifi_ssid.clone()
    } else {
        format!("{} ({})", st.wifi_ssid, st.wifi_ip)
    };
    let tailscale = if st.tailscale_connected {
        format!("Connected ({})", st.tailscale_ip)
    } else if st.tailscale_installed {
        "Off / Disconnected".into()
    } else {
        "Not Installed".into()
    };
    let sd = if st.sd_mounted {
        format!(
            "{} free / {} total (Music {}, Gift {})",
            human_bytes(st.sd_free_bytes),
            human_bytes(st.sd_total_bytes),
            human_bytes(st.sd_music_bytes),
            human_bytes(st.sd_gift_bytes + st.sd_vault_bytes)
        )
    } else {
        "No SD card mounted".into()
    };
    let clock = if st.clock_valid {
        format!("Valid ({})", st.timezone)
    } else {
        format!("Waiting NTP ({})", st.timezone)
    };
    let power = format!(
        "{}% · {} ({})",
        st.battery_percent, st.charging_state, st.usb_mode
    );
    let subwave = if st.subwave.configured {
        format!("{} ({} stn)", st.subwave.state, st.subwave_stations)
    } else {
        st.subwave.state.clone()
    };
    Page {
        facts: vec![
            ("Wi-Fi".into(), wifi),
            ("Tailscale".into(), tailscale),
            ("Navidrome".into(), st.navidrome.state.clone()),
            ("SUB/WAVE".into(), subwave),
            ("Podcasts".into(), st.audiobookshelf.state.clone()),
            ("SD Storage".into(), sd),
            ("Power / USB".into(), power),
            ("Clock".into(), clock),
        ],
        rows: vec![
            row("Refresh Status", "homelab_status_refresh", ""),
            row("Cron Jobs", "homelab_cron", cron_val).with_kind(RowKind::Chevron),
            row("Radio Settings", "homelab_radio", radio_summary(m)).with_kind(RowKind::Chevron),
        ],
        ..Default::default()
    }
}

fn cron_page(m: &AppModel) -> Page {
    let jobs = &m.platform.homelab.cron_jobs;
    if jobs.is_empty() {
        return Page::rows(vec![
            disabled(
                row("No cron jobs in /data/cron/root", "homelab_cron_empty", ""),
                false,
            ),
            row("Refresh", "homelab_cron_refresh", ""),
        ]);
    }
    let mut rows: Vec<Item> = jobs
        .iter()
        .map(|job| {
            Item::new(&job.label, format!("cron_toggle:{}", job.line))
                .with_secondary(&job.schedule)
                .with_kind(RowKind::Toggle(job.enabled))
        })
        .collect();
    rows.push(row("Refresh", "homelab_cron_refresh", ""));
    Page::rows(rows)
}

fn setup_page(m: &AppModel) -> Page {
    let body = match &m.platform.homelab.setup {
        Some(s) if s.state == "listening" => format!("Code {} · {}", s.code, s.message),
        Some(s) => s.message.clone(),
        None => "Starting setup server…".into(),
    };
    Page {
        hero: Some(Hero {
            title: "Home Lab Setup".into(),
            body,
        }),
        rows: vec![row("Cancel", "back", "")],
        ..Default::default()
    }
}

fn tailscale_page(ui: &Ui, m: &AppModel) -> Page {
    let hl = &m.platform.homelab;
    if !hl.tailscale_observed {
        return Page {
            hero: Some(Hero {
                title: "Checking Tailscale…".into(),
                body: "Reading tailscaled status.".into(),
            }),
            rows: vec![row("Refresh", "ts_refresh", "")],
            ..Default::default()
        };
    }
    let ts = &hl.tailscale;
    if !ts.installed {
        return Page {
            hero: Some(Hero {
                title: "Tailscale Not Installed".into(),
                body: "Install a Y2Allen image containing tailscaled.".into(),
            }),
            rows: vec![row("Refresh", "ts_refresh", "")],
            ..Default::default()
        };
    }

    let wifi_online = matches!(
        ui.wifi.status,
        WifiStatus::Connected(_) | WifiStatus::NoInternet(_)
    ) || hl.status.wifi_state == "Online";
    let mut facts = vec![("Status".into(), ts.message.clone())];
    if !ts.ip.is_empty() {
        facts.push(("Tailscale IP".into(), ts.ip.clone()));
    }
    if !ts.hostname.is_empty() {
        facts.push(("Hostname".into(), ts.hostname.clone()));
    }
    if !ts.tailnet.is_empty() {
        facts.push(("Tailnet".into(), ts.tailnet.clone()));
    }
    if !ts.user.is_empty() {
        facts.push(("Account".into(), ts.user.clone()));
    }

    let mut rows = vec![disabled(
        row("Tailscale", "ts_toggle", "").with_kind(RowKind::Toggle(ts.enabled)),
        !hl.status.travel_mode,
    )];

    if ts.connected {
        rows.push(row("Log Out", "ts_logout", ""));
    } else {
        let login_label = if ts.state == "NeedsMachineAuth" {
            "Show Sign-In QR"
        } else {
            "Log In"
        };
        let login_val = if wifi_online { "" } else { "Needs Wi-Fi" };
        rows.push(disabled(
            row(login_label, "ts_login", login_val).with_kind(RowKind::Chevron),
            wifi_online && !hl.status.travel_mode,
        ));
        if ts.daemon_running && ts.state != "Stopped" {
            rows.push(row("Log Out", "ts_logout", ""));
        }
    }
    rows.push(row("Refresh", "ts_refresh", ""));
    Page {
        facts,
        rows,
        ..Default::default()
    }
}

fn tailscale_qr_page(m: &AppModel) -> Page {
    let ts = &m.platform.homelab.tailscale;
    let body = if ts.auth_url.is_empty() {
        "Requesting Tailscale sign-in URL…".into()
    } else {
        ts.auth_url.clone()
    };
    Page {
        hero: Some(Hero {
            title: "Tailscale Sign In".into(),
            body,
        }),
        rows: vec![row("Cancel", "ts_qr_cancel", "")],
        ..Default::default()
    }
}

fn ssh_page(ui: &Ui, m: &AppModel) -> Page {
    let hl = &m.platform.homelab;
    if !hl.ssh_observed {
        return Page {
            hero: Some(Hero {
                title: "Checking SSH…".into(),
                body: "Reading network SSH state.".into(),
            }),
            rows: vec![row("Refresh", "ssh_refresh", "")],
            ..Default::default()
        };
    }
    let ssh = &hl.ssh;
    let has_net = !ssh.tailscale_ip.is_empty()
        || !ssh.lan_ip.is_empty()
        || matches!(
            ui.wifi.status,
            WifiStatus::Connected(_) | WifiStatus::NoInternet(_)
        )
        || hl.status.wifi_state == "Online"
        || hl.status.tailscale_connected;
    let mut facts = vec![
        ("Status".into(), ssh.message.clone()),
        ("Authorized Keys".into(), ssh.authorized_keys.to_string()),
    ];
    if !ssh.tailscale_ip.is_empty() {
        facts.push(("Tailscale IP".into(), ssh.tailscale_ip.clone()));
    }
    if !ssh.lan_ip.is_empty() {
        facts.push(("Wi-Fi IP".into(), ssh.lan_ip.clone()));
    }
    if ssh.running {
        facts.push(("Active Sessions".into(), ssh.active_sessions.to_string()));
    }
    if !ssh.host_fingerprint.is_empty() {
        facts.push(("Host Key".into(), ssh.host_fingerprint.clone()));
    }

    let auto_off_val = if ssh.auto_off_enabled {
        format!("{} min", ssh.auto_off_minutes)
    } else {
        "Off".into()
    };
    let can_toggle = ssh.running || (has_net && !hl.status.travel_mode);
    let mut rows = vec![
        disabled(
            row("SSH (Key-Only)", "ssh_toggle", "").with_kind(RowKind::Toggle(ssh.running)),
            can_toggle,
        ),
        row("Auto-Off Idle Timer", "ssh_auto_off", auto_off_val),
        disabled(
            row("Show Pairing QR", "ssh_pair_qr", "").with_kind(RowKind::Chevron),
            has_net && !hl.status.travel_mode,
        ),
    ];
    if ssh.authorized_keys > 0 {
        rows.push(row("Clear Authorized Keys", "ssh_clear_keys", ""));
    }
    rows.push(row("Refresh", "ssh_refresh", ""));
    Page {
        facts,
        rows,
        ..Default::default()
    }
}

fn ssh_qr_page(m: &AppModel) -> Page {
    let body = match &m.platform.homelab.setup {
        Some(s) if s.state == "listening" => format!("Code {} · {}", s.code, s.message),
        Some(s) => s.message.clone(),
        None => "Starting SSH pairing server…".into(),
    };
    Page {
        hero: Some(Hero {
            title: "SSH Key Pairing".into(),
            body,
        }),
        rows: vec![row("Close", "ssh_qr_close", "")],
        ..Default::default()
    }
}

fn navidrome_page(m: &AppModel) -> Page {
    let hl = &m.platform.homelab;
    if !hl.navidrome_observed {
        return Page {
            hero: Some(Hero {
                title: "Checking Navidrome…".into(),
                body: "Reading storage budget and sync settings.".into(),
            }),
            rows: vec![row("Refresh", "nav_refresh", "")],
            ..Default::default()
        };
    }
    let nv = &hl.navidrome;
    let planning = m.platform.busy == Some(PlatformTask::HomeLabNavidromePlan);
    let starting = matches!(m.platform.busy, Some(PlatformTask::HomeLabNavidromeSync(_)));
    let running = nv.progress.state == "running";
    let status_val = if planning {
        "Planning sync (contacting Navidrome)…".into()
    } else if starting {
        "Starting sync…".into()
    } else if running {
        if nv.progress.total > 0 {
            format!(
                "{} ({}/{})",
                nv.progress.message, nv.progress.current, nv.progress.total
            )
        } else {
            nv.progress.message.clone()
        }
    } else if !nv.configured {
        "Not configured — use Home Lab Setup (QR)".into()
    } else if hl.status.travel_mode {
        "Travel Mode (Paused)".into()
    } else {
        nv.url.clone()
    };

    let b = &nv.budget;
    let storage_val = if b.sd_mounted {
        format!(
            "T1 {} · T2 {} · Pod {} · Gift {} · Buf {}",
            human_bytes(b.current_tier1_bytes),
            human_bytes(b.current_tier2_bytes),
            human_bytes(b.podcasts_bytes),
            human_bytes(b.gift_bytes),
            human_bytes(b.buffer_bytes),
        )
    } else {
        "No SD card mounted".into()
    };

    let last_val = if nv.last_sync.message.is_empty() {
        "Never synced".into()
    } else {
        nv.last_sync.message.clone()
    };

    let mut facts = vec![
        ("Status".into(), status_val),
        ("Storage".into(), storage_val),
        (
            "Tier 2 Est.".into(),
            format!("~{} hrs ({})", nv.tier2_est_hours, nv.tier2_quality_label),
        ),
        ("Last Sync".into(), last_val),
    ];
    if !nv.notice.is_empty() {
        facts.push(("Notice".into(), nv.notice.clone()));
    }

    let mut rows = Vec::new();
    if running {
        rows.push(row("Cancel Sync", "nav_cancel", ""));
    } else if nv.configured {
        let sync_val = if planning {
            "Planning…"
        } else if starting {
            "Starting…"
        } else {
            ""
        };
        rows.push(disabled(
            row("Sync Now", "nav_sync_now", sync_val).with_kind(RowKind::Chevron),
            !hl.status.travel_mode && !planning && !starting,
        ));
    } else {
        rows.push(
            row("Open Home Lab Setup", "homelab_setup", "QR Code").with_kind(RowKind::Chevron),
        );
    }
    rows.push(
        row("Auto-Sync on Charge", "nav_auto_charge", "")
            .with_kind(RowKind::Toggle(nv.auto_sync_on_charge)),
    );
    rows.push(
        row("Auto Downgrade & Evict", "nav_auto_evict", "")
            .with_kind(RowKind::Toggle(nv.auto_downgrade_evict)),
    );
    rows.push(
        row("Sync Play Counts", "nav_scrobble", "").with_kind(RowKind::Toggle(nv.scrobble_enabled)),
    );
    rows.push(
        row("Two-Way Star Sync", "nav_star_sync", "")
            .with_kind(RowKind::Toggle(nv.star_sync_enabled)),
    );
    rows.push(row(
        "Tier 1 Lossless Split",
        "nav_tier1_pct",
        format!("{}%", nv.tier1_percent),
    ));
    rows.push(row(
        "Tier 2 Quality",
        "nav_tier2_qual",
        format!("{} (~{}h)", nv.tier2_quality_label, nv.tier2_est_hours),
    ));
    rows.push(row("Refresh", "nav_refresh", ""));

    Page {
        facts,
        rows,
        ..Default::default()
    }
}

fn navidrome_prompt_page(m: &AppModel) -> Page {
    let nv = &m.platform.homelab.navidrome;
    let plan = &nv.plan;
    let (title, rows) = match plan.failure_state.as_str() {
        "confirm_needed" => (
            "Confirm Sync",
            vec![
                row("Proceed", "nav_sync_normal", ""),
                row("Cancel", "back", ""),
            ],
        ),
        "quota_full" => (
            "Storage Full",
            vec![
                row("Allow Once & Sync", "nav_sync_allow_once", ""),
                row("Enable Auto & Sync", "nav_sync_enable_auto", ""),
                row("Cancel", "back", ""),
            ],
        ),
        "pinned_overflow" | "storage_overflow" => {
            let mut r = vec![row("OK", "back", "")];
            if plan.forced_can_fit {
                r.push(
                    row("Forced Aggressive Downgrade & Evict", "nav_force_warn", "")
                        .with_kind(RowKind::Chevron),
                );
            }
            ("Can't Fit", r)
        }
        "auth_proxy_blocked" => (
            "Auth / Proxy Blocked",
            vec![
                row("Open Home Lab Setup (QR)", "homelab_setup", "").with_kind(RowKind::Chevron),
                row("Cancel", "back", ""),
            ],
        ),
        "server_unreachable" => {
            let mut r = vec![row("Retry", "nav_sync_now", "")];
            if !nv.tailscale_connected {
                r.push(row("Open Tailscale", "homelab_tailscale", "").with_kind(RowKind::Chevron));
            }
            r.push(row("Cancel", "back", ""));
            ("Server Unreachable", r)
        }
        _ => (
            "Storage Low / Paused",
            vec![row("Retry", "nav_sync_now", ""), row("OK", "back", "")],
        ),
    };
    Page {
        hero: Some(Hero {
            title: title.into(),
            body: plan.message.clone(),
        }),
        rows,
        ..Default::default()
    }
}

fn navidrome_force_warn_page() -> Page {
    Page {
        hero: Some(Hero {
            title: "Forced Aggressive Cleanup?".into(),
            body: "Normal rules will be broken and results are unpredictable: may downgrade \
                   pinned lossless playlists and aggressively evict older tracks. Gift Vault \
                   is never touched."
                .into(),
        }),
        rows: vec![
            row("Confirm Forced Sync", "nav_sync_force", ""),
            row("Cancel", "back", ""),
        ],
        ..Default::default()
    }
}

fn radio_page(m: &AppModel) -> Page {
    let radio = &m.platform.homelab.radio;
    let mut facts = Vec::new();
    if radio.stations.is_empty() {
        facts.push(("Stations".into(), "None configured".into()));
    } else {
        for (i, st) in radio.stations.iter().enumerate() {
            let label = if st.name.is_empty() {
                format!("Station {}", i + 1)
            } else {
                st.name.clone()
            };
            facts.push((label, st.url.clone()));
        }
    }
    Page {
        facts,
        rows: vec![
            row("Auto-Reconnect on Dropout", "radio_auto_reconnect", "")
                .with_kind(RowKind::Toggle(radio.auto_reconnect)),
            row("Configure Stations (QR)", "homelab_setup_radio", "Phone")
                .with_kind(RowKind::Chevron),
        ],
        ..Default::default()
    }
}
