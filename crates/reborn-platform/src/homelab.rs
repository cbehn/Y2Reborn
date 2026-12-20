//! Typed Y2Allen Home Lab IPC parsers, setup session reader, and `/data/system/timezone` bridge.

use reborn_core::platform::{
    CronJob, GiftsState, HomeLabStatus, NavidromeBudget, NavidromeLastSync, NavidromePlan,
    NavidromeProgress, NavidromeStatus, ServiceReach, SetupSession, SshStatus,
    SubwaveStationConfig, SubwaveStatus, TailscaleStatus, UnlockedDrop,
};
use serde::Deserialize;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const TIMEZONE_FILE: &str = "/data/system/timezone";
const SETUP_SESSION_FILE: &str = "/run/y2/setup-session.json";
const NAVIDROME_PROGRESS_FILE: &str = "/run/y2/navidrome-sync.json";
const SUBWAVE_CONFIG_FILE: &str = "/data/subwave/config.toml";
const CUSTOM_BOOT_SPLASH_FILE: &str = "/data/boot/splash.png";

/// Typed reply payload returned by `PlatformTask::HomeLab*` operations.
#[derive(Debug, Clone)]
pub enum HomeLabReply {
    Status(Box<HomeLabStatus>),
    TravelMode(bool),
    CronJobs(Vec<CronJob>),
    CronToggled(CronJob),
    CronRan {
        line: usize,
        ok: bool,
        exit_code: i32,
        duration_ms: u64,
    },
    Setup(SetupSession),
    Tailscale(TailscaleStatus),
    Ssh(SshStatus),
    Navidrome(Box<NavidromeStatus>),
    Radio(SubwaveStatus),
    Gifts(GiftsState),
}

/// Return `/data/boot/splash.png` if present as a regular file on `Y2DATA`.
pub fn custom_boot_splash_path() -> Option<&'static Path> {
    let p = Path::new(CUSTOM_BOOT_SPLASH_FILE);
    p.is_file().then_some(p)
}

/// Persist `seen = true` for `drop_id` via `y2-platform` on a background thread.
pub fn mark_gift_seen_async(drop_id: &str) {
    let id = drop_id.trim().to_string();
    if id.is_empty() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("y2-gift-seen".into())
        .spawn(move || {
            let _ = std::process::Command::new("/usr/sbin/y2-platform")
                .args(["homelab", "gifts", "mark-seen", &id])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        });
}

/// Read persisted IANA timezone from `/data/system/timezone` if present and non-empty.
pub fn read_system_timezone() -> Option<String> {
    read_timezone_at(Path::new(TIMEZONE_FILE))
}

fn read_timezone_at(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Atomically persist the active IANA timezone to `/data/system/timezone` (`0644`).
pub fn write_system_timezone(zone: &str) {
    let trimmed = zone.trim();
    if trimmed.is_empty() {
        return;
    }
    let path = Path::new(TIMEZONE_FILE);
    let Some(parent) = path.parent() else {
        return;
    };
    if !parent.is_dir() {
        return;
    }
    write_timezone_at(path, trimmed);
}

fn write_timezone_at(path: &Path, zone: &str) {
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let tmp = parent.join(format!(".timezone.{}.tmp", std::process::id()));
    let content = format!("{zone}\n");
    if fs::write(&tmp, content.as_bytes()).is_ok() {
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o644));
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
}

/// Read the non-blocking live setup session state from `/run/y2/setup-session.json`.
pub fn read_setup_session() -> Option<SetupSession> {
    let raw = fs::read_to_string(SETUP_SESSION_FILE).ok()?;
    let dto: SetupDto = serde_json::from_str(&raw).ok()?;
    Some(dto.into_core())
}

/// Read the non-blocking live Navidrome sync progress from `/run/y2/navidrome-sync.json`.
pub fn read_navidrome_progress() -> Option<NavidromeProgress> {
    let raw = fs::read_to_string(NAVIDROME_PROGRESS_FILE).ok()?;
    let dto: NavidromeProgressDto = serde_json::from_str(&raw).ok()?;
    Some(dto.into_core())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct WifiDto {
    state: String,
    ssid: String,
    ip: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TailscaleDto {
    installed: bool,
    connected: bool,
    ip: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PowerDto {
    battery_percent: u64,
    charging_state: String,
    usb_mode: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ClockDto {
    valid: bool,
    timezone: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct StorageDto {
    sd_mounted: bool,
    total_bytes: u64,
    free_bytes: u64,
    music_bytes: u64,
    gift_bytes: u64,
    podcasts_bytes: u64,
    vault_bytes: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ServiceDto {
    configured: bool,
    url: String,
    state: String,
    last_sync: String,
    station_count: usize,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ServicesDto {
    navidrome: ServiceDto,
    audiobookshelf: ServiceDto,
    subwave: ServiceDto,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct StatusDto {
    wifi: WifiDto,
    tailscale: TailscaleDto,
    travel_mode: bool,
    power: PowerDto,
    clock: ClockDto,
    storage: StorageDto,
    services: ServicesDto,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TravelDto {
    travel_mode: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CronJobDto {
    line: usize,
    schedule: String,
    command: String,
    label: String,
    enabled: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CronListDto {
    jobs: Vec<CronJobDto>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CronRunDto {
    line: usize,
    ok: bool,
    exit_code: i32,
    duration_ms: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SetupDto {
    state: String,
    mode: String,
    url: String,
    short_url: String,
    code: String,
    transport: String,
    encrypted: bool,
    attempts_remaining: u8,
    message: String,
    host_fingerprint: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TailscaleStatusDto {
    installed: bool,
    daemon_running: bool,
    enabled: bool,
    state: String,
    connected: bool,
    ip: String,
    hostname: String,
    tailnet: String,
    user: String,
    auth_url: String,
    message: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SshStatusDto {
    running: bool,
    tailscale_ip: String,
    lan_ip: String,
    authorized_keys: usize,
    active_sessions: usize,
    auto_off_enabled: bool,
    auto_off_minutes: u64,
    idle_remaining_secs: u64,
    host_fingerprint: String,
    message: String,
}

impl SetupDto {
    fn into_core(self) -> SetupSession {
        SetupSession {
            state: self.state,
            mode: self.mode,
            url: self.url,
            short_url: self.short_url,
            code: self.code,
            transport: self.transport,
            encrypted: self.encrypted,
            attempts_remaining: self.attempts_remaining,
            message: self.message,
            host_fingerprint: self.host_fingerprint,
        }
    }
}

impl TailscaleStatusDto {
    fn into_core(self) -> TailscaleStatus {
        TailscaleStatus {
            installed: self.installed,
            daemon_running: self.daemon_running,
            enabled: self.enabled,
            state: self.state,
            connected: self.connected,
            ip: self.ip,
            hostname: self.hostname,
            tailnet: self.tailnet,
            user: self.user,
            auth_url: self.auth_url,
            message: self.message,
        }
    }
}

impl SshStatusDto {
    fn into_core(self) -> SshStatus {
        SshStatus {
            running: self.running,
            tailscale_ip: self.tailscale_ip,
            lan_ip: self.lan_ip,
            authorized_keys: self.authorized_keys,
            active_sessions: self.active_sessions,
            auto_off_enabled: self.auto_off_enabled,
            auto_off_minutes: self.auto_off_minutes,
            idle_remaining_secs: self.idle_remaining_secs,
            host_fingerprint: self.host_fingerprint,
            message: self.message,
        }
    }
}

impl ServiceDto {
    fn into_core(self) -> ServiceReach {
        ServiceReach {
            configured: self.configured,
            url: self.url,
            state: self.state,
            last_sync: self.last_sync,
        }
    }
}

impl CronJobDto {
    fn into_core(self) -> CronJob {
        CronJob {
            line: self.line,
            schedule: self.schedule,
            command: self.command,
            label: self.label,
            enabled: self.enabled,
        }
    }
}

pub fn parse_status(value: serde_json::Value) -> Result<HomeLabStatus, String> {
    let dto: StatusDto = serde_json::from_value(value).map_err(|e| e.to_string())?;
    let subwave_stations = dto.services.subwave.station_count;
    Ok(HomeLabStatus {
        wifi_state: dto.wifi.state,
        wifi_ssid: dto.wifi.ssid,
        wifi_ip: dto.wifi.ip,
        tailscale_installed: dto.tailscale.installed,
        tailscale_connected: dto.tailscale.connected,
        tailscale_ip: dto.tailscale.ip,
        travel_mode: dto.travel_mode,
        battery_percent: dto.power.battery_percent,
        charging_state: dto.power.charging_state,
        usb_mode: dto.power.usb_mode,
        clock_valid: dto.clock.valid,
        timezone: dto.clock.timezone,
        sd_mounted: dto.storage.sd_mounted,
        sd_total_bytes: dto.storage.total_bytes,
        sd_free_bytes: dto.storage.free_bytes,
        sd_music_bytes: dto.storage.music_bytes,
        sd_gift_bytes: dto.storage.gift_bytes,
        sd_podcasts_bytes: dto.storage.podcasts_bytes,
        sd_vault_bytes: dto.storage.vault_bytes,
        navidrome: dto.services.navidrome.into_core(),
        audiobookshelf: dto.services.audiobookshelf.into_core(),
        subwave: dto.services.subwave.into_core(),
        subwave_stations,
    })
}

pub fn parse_travel(value: serde_json::Value) -> Result<bool, String> {
    let dto: TravelDto = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(dto.travel_mode)
}

pub fn parse_cron_list(value: serde_json::Value) -> Result<Vec<CronJob>, String> {
    let dto: CronListDto = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(dto.jobs.into_iter().map(CronJobDto::into_core).collect())
}

pub fn parse_cron_toggle(value: serde_json::Value) -> Result<CronJob, String> {
    let dto: CronJobDto = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(dto.into_core())
}

pub fn parse_cron_run(value: serde_json::Value) -> Result<(usize, bool, i32, u64), String> {
    let dto: CronRunDto = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok((dto.line, dto.ok, dto.exit_code, dto.duration_ms))
}

pub fn parse_setup(value: serde_json::Value) -> Result<SetupSession, String> {
    let dto: SetupDto = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(dto.into_core())
}

pub fn parse_tailscale(value: serde_json::Value) -> Result<TailscaleStatus, String> {
    let dto: TailscaleStatusDto = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(dto.into_core())
}

pub fn parse_ssh(value: serde_json::Value) -> Result<SshStatus, String> {
    let dto: SshStatusDto = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(dto.into_core())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NavidromeBudgetDto {
    sd_mounted: bool,
    total_bytes: u64,
    free_bytes: u64,
    gift_bytes: u64,
    buffer_bytes: u64,
    podcasts_bytes: u64,
    music_pool_bytes: u64,
    tier1_target_bytes: u64,
    tier2_target_bytes: u64,
    current_music_bytes: u64,
    current_tier1_bytes: u64,
    current_tier2_bytes: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NavidromeProgressDto {
    state: String,
    phase: String,
    current: usize,
    total: usize,
    bytes_done: u64,
    bytes_total: u64,
    current_track: String,
    message: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NavidromeLastSyncDto {
    timestamp: String,
    ok: bool,
    failure_state: String,
    message: String,
    added: usize,
    upgraded: usize,
    downgraded: usize,
    evicted: usize,
    deleted: usize,
    skipped: usize,
    bytes_downloaded: u64,
    notice: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NavidromePlanDto {
    failure_state: String,
    message: String,
    add: usize,
    upgrade: usize,
    downgrade: usize,
    evict: usize,
    delete: usize,
    bytes_to_download: u64,
    forced_can_fit: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NavidromeStatusDto {
    configured: bool,
    url: String,
    username: String,
    tailscale_connected: bool,
    auto_sync_on_charge: bool,
    auto_downgrade_evict: bool,
    scrobble_enabled: bool,
    star_sync_enabled: bool,
    tier1_percent: u8,
    tier2_quality: String,
    tier2_quality_label: String,
    tier2_est_hours: u64,
    tracked_count: usize,
    budget: NavidromeBudgetDto,
    progress: NavidromeProgressDto,
    last_sync: NavidromeLastSyncDto,
    notice: String,
    plan: NavidromePlanDto,
}

impl NavidromeProgressDto {
    fn into_core(self) -> NavidromeProgress {
        NavidromeProgress {
            state: self.state,
            phase: self.phase,
            current: self.current,
            total: self.total,
            bytes_done: self.bytes_done,
            bytes_total: self.bytes_total,
            current_track: self.current_track,
            message: self.message,
        }
    }
}

pub fn parse_navidrome(value: serde_json::Value) -> Result<NavidromeStatus, String> {
    let dto: NavidromeStatusDto = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(NavidromeStatus {
        configured: dto.configured,
        url: dto.url,
        username: dto.username,
        tailscale_connected: dto.tailscale_connected,
        auto_sync_on_charge: dto.auto_sync_on_charge,
        auto_downgrade_evict: dto.auto_downgrade_evict,
        scrobble_enabled: dto.scrobble_enabled,
        star_sync_enabled: dto.star_sync_enabled,
        tier1_percent: dto.tier1_percent,
        tier2_quality: dto.tier2_quality,
        tier2_quality_label: dto.tier2_quality_label,
        tier2_est_hours: dto.tier2_est_hours,
        tracked_count: dto.tracked_count,
        budget: NavidromeBudget {
            sd_mounted: dto.budget.sd_mounted,
            total_bytes: dto.budget.total_bytes,
            free_bytes: dto.budget.free_bytes,
            gift_bytes: dto.budget.gift_bytes,
            buffer_bytes: dto.budget.buffer_bytes,
            podcasts_bytes: dto.budget.podcasts_bytes,
            music_pool_bytes: dto.budget.music_pool_bytes,
            tier1_target_bytes: dto.budget.tier1_target_bytes,
            tier2_target_bytes: dto.budget.tier2_target_bytes,
            current_music_bytes: dto.budget.current_music_bytes,
            current_tier1_bytes: dto.budget.current_tier1_bytes,
            current_tier2_bytes: dto.budget.current_tier2_bytes,
        },
        progress: dto.progress.into_core(),
        last_sync: NavidromeLastSync {
            timestamp: dto.last_sync.timestamp,
            ok: dto.last_sync.ok,
            failure_state: dto.last_sync.failure_state,
            message: dto.last_sync.message,
            added: dto.last_sync.added,
            upgraded: dto.last_sync.upgraded,
            downgraded: dto.last_sync.downgraded,
            evicted: dto.last_sync.evicted,
            deleted: dto.last_sync.deleted,
            skipped: dto.last_sync.skipped,
            bytes_downloaded: dto.last_sync.bytes_downloaded,
            notice: dto.last_sync.notice,
        },
        notice: dto.notice,
        plan: NavidromePlan {
            failure_state: dto.plan.failure_state,
            message: dto.plan.message,
            add: dto.plan.add,
            upgrade: dto.plan.upgrade,
            downgrade: dto.plan.downgrade,
            evict: dto.plan.evict,
            delete: dto.plan.delete,
            bytes_to_download: dto.plan.bytes_to_download,
            forced_can_fit: dto.plan.forced_can_fit,
        },
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SubwaveStationDto {
    name: String,
    url: String,
    fallback_url: String,
}

#[derive(Deserialize)]
#[serde(default)]
struct SubwaveDto {
    auto_reconnect: bool,
    tailscale_connected: bool,
    stations: Vec<SubwaveStationDto>,
}

impl Default for SubwaveDto {
    fn default() -> Self {
        Self {
            auto_reconnect: true,
            tailscale_connected: false,
            stations: Vec::new(),
        }
    }
}

/// Parse `y2-platform homelab radio status` / `set` JSON.
pub fn parse_radio(value: serde_json::Value) -> Result<SubwaveStatus, String> {
    let dto: SubwaveDto =
        serde_json::from_value(value).map_err(|e| format!("invalid radio status: {e}"))?;
    Ok(SubwaveStatus {
        auto_reconnect: dto.auto_reconnect,
        tailscale_connected: dto.tailscale_connected,
        stations: dto
            .stations
            .into_iter()
            .filter(|s| !s.url.trim().is_empty())
            .map(|s| SubwaveStationConfig {
                name: s.name,
                url: crate::radio::normalize_http_url(&s.url),
                fallback_url: crate::radio::normalize_http_url(&s.fallback_url),
            })
            .collect(),
    })
}

/// Parse a TOML string value (handles quoted strings with escapes and strips unquoted inline comments).
fn parse_toml_string(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => return out,
                '\\' => {
                    if let Some(esc) = chars.next() {
                        match esc {
                            'n' => out.push('\n'),
                            'r' => out.push('\r'),
                            't' => out.push('\t'),
                            other => out.push(other),
                        }
                    }
                }
                other => out.push(other),
            }
        }
        return out;
    }
    trimmed.split('#').next().unwrap_or("").trim().to_owned()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct UnlockedDropDto {
    drop_id: String,
    revision: u32,
    kind: String,
    title: String,
    subtitle: String,
    liner_note: String,
    banner_path: String,
    accent_hex: String,
    unlocked_at_epoch: u64,
    unlocked_label: String,
    seen: bool,
    track_count: usize,
    playlist_path: String,
    skin_id: String,
    skin_name: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct GiftsDto {
    time_valid: bool,
    newly_unlocked: usize,
    drops: Vec<UnlockedDropDto>,
}

/// Parse `y2-platform homelab gifts check|list` JSON (unlocked drops only).
pub fn parse_gifts(value: serde_json::Value) -> Result<GiftsState, String> {
    let dto: GiftsDto =
        serde_json::from_value(value).map_err(|e| format!("invalid gifts payload: {e}"))?;
    Ok(GiftsState {
        observed: true,
        time_valid: dto.time_valid,
        newly_unlocked: dto.newly_unlocked,
        drops: dto
            .drops
            .into_iter()
            .filter(|d| !d.drop_id.is_empty())
            .map(|d| UnlockedDrop {
                drop_id: d.drop_id,
                revision: d.revision,
                kind: d.kind,
                title: d.title,
                subtitle: d.subtitle,
                liner_note: d.liner_note,
                banner_path: d.banner_path,
                accent_hex: d.accent_hex,
                unlocked_at_epoch: d.unlocked_at_epoch,
                unlocked_label: d.unlocked_label,
                seen: d.seen,
                track_count: d.track_count,
                playlist_path: d.playlist_path,
                skin_id: d.skin_id,
                skin_name: d.skin_name,
            })
            .collect(),
    })
}

/// Fast non-blocking fallback reader for `/data/subwave/config.toml`.
pub fn read_subwave_config() -> SubwaveStatus {
    read_subwave_config_at(Path::new(SUBWAVE_CONFIG_FILE))
}

fn read_subwave_config_at(path: &Path) -> SubwaveStatus {
    let Ok(raw) = fs::read_to_string(path) else {
        return SubwaveStatus::default();
    };
    let mut out = SubwaveStatus::default();
    let mut current: Option<SubwaveStationConfig> = None;
    let mut in_top_level = true;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed == "[[stations]]" || trimmed == "[[station]]" {
            in_top_level = false;
            if let Some(st) = current.take() {
                if !st.url.is_empty() {
                    out.stations.push(st);
                }
            }
            current = Some(SubwaveStationConfig::default());
            continue;
        }
        if trimmed.starts_with('[') {
            in_top_level = false;
            if let Some(st) = current.take() {
                if !st.url.is_empty() {
                    out.stations.push(st);
                }
            }
            continue;
        }
        if in_top_level {
            if let Some((key, val)) = trimmed.split_once('=') {
                if key.trim() == "auto_reconnect" {
                    match val.split('#').next().unwrap_or("").trim() {
                        "true" => out.auto_reconnect = true,
                        "false" => out.auto_reconnect = false,
                        _ => {}
                    }
                }
            }
        } else if let Some(st) = current.as_mut() {
            if let Some((key, val)) = trimmed.split_once('=') {
                let v = parse_toml_string(val);
                match key.trim() {
                    "name" => st.name = v,
                    "url" => st.url = crate::radio::normalize_http_url(&v),
                    "fallback_url" => st.fallback_url = crate::radio::normalize_http_url(&v),
                    _ => {}
                }
            }
        }
    }
    if let Some(st) = current {
        if !st.url.is_empty() {
            out.stations.push(st);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timezone_roundtrip_writes_and_reads() {
        let dir = std::env::temp_dir().join(format!("y2reborn-tz-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let tz_path = dir.join("timezone");
        write_timezone_at(&tz_path, "America/Los_Angeles");
        assert_eq!(
            read_timezone_at(&tz_path).as_deref(),
            Some("America/Los_Angeles")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_homelab_payloads() {
        let status_json = serde_json::json!({
            "wifi": {"state": "Online", "ssid": "Home", "ip": "10.0.0.5"},
            "tailscale": {"installed": true, "connected": true, "ip": "100.64.0.2"},
            "travel_mode": false,
            "power": {
                "battery_percent": 82,
                "charging_state": "Charging",
                "usb_mode": "Wall Charger"
            },
            "clock": {"valid": true, "timezone": "America/Los_Angeles"},
            "storage": {
                "sd_mounted": true,
                "total_bytes": 1000,
                "free_bytes": 500,
                "music_bytes": 200
            },
            "services": {
                "navidrome": {
                    "configured": true,
                    "url": "https://navidrome.homeport.fyi",
                    "state": "Online"
                },
                "subwave": {
                    "configured": true,
                    "url": "https://radio.homeport.fyi",
                    "state": "Online",
                    "station_count": 2
                }
            }
        });
        let parsed = parse_status(status_json).unwrap();
        assert_eq!(parsed.wifi_ssid, "Home");
        assert!(parsed.tailscale_connected);
        assert_eq!(parsed.subwave_stations, 2);

        let ts = parse_tailscale(serde_json::json!({
            "installed": true,
            "daemon_running": true,
            "enabled": true,
            "state": "NeedsLogin",
            "auth_url": "https://login.tailscale.com/a/abc"
        }))
        .unwrap();
        assert_eq!(ts.state, "NeedsLogin");
        assert_eq!(ts.auth_url, "https://login.tailscale.com/a/abc");

        let ssh = parse_ssh(serde_json::json!({
            "running": true,
            "tailscale_ip": "100.64.0.2",
            "authorized_keys": 2,
            "auto_off_enabled": true,
            "auto_off_minutes": 30,
            "host_fingerprint": "sha256!! xyz"
        }))
        .unwrap();
        assert!(ssh.running);
        assert_eq!(ssh.authorized_keys, 2);
        assert_eq!(ssh.host_fingerprint, "sha256!! xyz");

        let nav = parse_navidrome(serde_json::json!({
            "configured": true,
            "url": "https://navidrome.homeport.fyi",
            "username": "allen",
            "tailscale_connected": true,
            "auto_sync_on_charge": true,
            "auto_downgrade_evict": false,
            "scrobble_enabled": true,
            "star_sync_enabled": true,
            "tier1_percent": 50,
            "tier2_quality": "opus_192",
            "tier2_quality_label": "Opus 192k",
            "tier2_est_hours": 420,
            "budget": {
                "sd_mounted": true,
                "total_bytes": 128_000_000_000u64,
                "free_bytes": 64_000_000_000u64
            },
            "plan": {
                "failure_state": "quota_full",
                "message": "Storage full",
                "downgrade": 3,
                "forced_can_fit": true
            }
        }))
        .unwrap();
        assert!(nav.configured);
        assert_eq!(nav.tier1_percent, 50);
        assert_eq!(nav.tier2_est_hours, 420);
        assert_eq!(nav.plan.failure_state, "quota_full");
        assert!(nav.plan.forced_can_fit);

        let radio = parse_radio(serde_json::json!({
            "auto_reconnect": false,
            "tailscale_connected": true,
            "stations": [
                {"name": "Homeport Radio", "url": "https://radio.homeport.fyi", "fallback_url": ""}
            ]
        }))
        .unwrap();
        assert!(!radio.auto_reconnect);
        assert!(radio.tailscale_connected);
        assert_eq!(radio.stations.len(), 1);
        assert_eq!(radio.stations[0].name, "Homeport Radio");
    }

    #[test]
    fn reads_subwave_toml_fallback() {
        let dir = std::env::temp_dir().join(format!("y2reborn-subwave-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let cfg = dir.join("config.toml");
        fs::write(
            &cfg,
            "auto_reconnect = false\n\n[[stations]]\nname = \"Homeport Radio\"\nurl = \"https://radio.homeport.fyi\"\n",
        )
        .unwrap();
        let parsed = read_subwave_config_at(&cfg);
        assert!(!parsed.auto_reconnect);
        assert_eq!(parsed.stations.len(), 1);
        assert_eq!(parsed.stations[0].url, "https://radio.homeport.fyi");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_gifts_payload() {
        let parsed = parse_gifts(serde_json::json!({
            "time_valid": true,
            "newly_unlocked": 1,
            "drops": [{
                "drop_id": "ch01-xmas",
                "revision": 1,
                "kind": "chapter",
                "title": "Vice City Dawn",
                "subtitle": "Chapter 01",
                "liner_note": "Merry Christmas!",
                "accent_hex": "#FF5EA8",
                "unlocked_at_epoch": 1798185600,
                "unlocked_label": "2026-12-25",
                "seen": false,
                "track_count": 5,
                "playlist_path": "/media/sd/Gift/Playlists/Vice City Dawn.m3u8",
                "skin_id": "gta-vi-neon",
                "skin_name": "GTA VI Neon"
            }]
        }))
        .unwrap();
        assert!(parsed.observed);
        assert!(parsed.time_valid);
        assert_eq!(parsed.unseen_count(), 1);
        assert_eq!(parsed.drops[0].accent_rgba(), 0xFF5E_A8FF);
    }
}
