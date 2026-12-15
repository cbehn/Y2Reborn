//! Settings → Home Lab: hub, status diagnostics, cron jobs, and QR setup.
use super::*;

pub(crate) const HOMELAB_STATUS: &str = "status";
pub(crate) const HOMELAB_CRON: &str = "cron";
pub(crate) const HOMELAB_SETUP: &str = "setup";
pub(crate) const HOMELAB_TAILSCALE: &str = "tailscale";
pub(crate) const HOMELAB_TAILSCALE_QR: &str = "tailscale_qr";
pub(crate) const HOMELAB_SSH: &str = "ssh";
pub(crate) const HOMELAB_SSH_QR: &str = "ssh_qr";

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
    let cron_val = if hl.cron_jobs.is_empty() {
        String::new()
    } else {
        let on = hl.cron_jobs.iter().filter(|j| j.enabled).count();
        format!("{on}/{} on", hl.cron_jobs.len())
    };
    Page::rows(vec![
        row("Home Lab Status", "homelab_status", status_val).with_kind(RowKind::Chevron),
        row("Tailscale", "homelab_tailscale", tailscale_summary(m)).with_kind(RowKind::Chevron),
        row("SSH", "homelab_ssh", ssh_summary(m)).with_kind(RowKind::Chevron),
        row("Travel / Offline Mode", "homelab_travel", "")
            .with_kind(RowKind::Toggle(hl.status.travel_mode)),
        row("Cron Jobs", "homelab_cron", cron_val).with_kind(RowKind::Chevron),
        row("Home Lab Setup", "homelab_setup", "QR Code").with_kind(RowKind::Chevron),
    ])
}

fn status_page(m: &AppModel) -> Page {
    let hl = &m.platform.homelab;
    if !hl.observed {
        return Page {
            hero: Some(Hero {
                title: "Checking Home Lab…".into(),
                body: "Reading Wi-Fi, Tailscale, storage, and services.".into(),
            }),
            rows: vec![row("Refresh", "homelab_status_refresh", "")],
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
        rows: vec![row("Refresh Status", "homelab_status_refresh", "")],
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
