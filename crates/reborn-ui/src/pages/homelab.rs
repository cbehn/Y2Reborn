//! Settings → Home Lab: hub, status diagnostics, cron jobs, and QR setup.
use super::*;

pub(crate) const HOMELAB_STATUS: &str = "status";
pub(crate) const HOMELAB_CRON: &str = "cron";
pub(crate) const HOMELAB_SETUP: &str = "setup";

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

/// Build the `Screen::HomeLab` page for the active navigation filter.
pub(super) fn page(m: &AppModel) -> Page {
    match m.navigation.filter.as_str() {
        HOMELAB_STATUS => status_page(m),
        HOMELAB_CRON => cron_page(m),
        HOMELAB_SETUP => setup_page(m),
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
