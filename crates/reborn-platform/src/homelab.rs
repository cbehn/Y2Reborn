//! Typed Y2Allen Home Lab IPC parsers, setup session reader, and `/data/system/timezone` bridge.

use reborn_core::platform::{
    CronJob, HomeLabStatus, ServiceReach, SetupSession, SshStatus, TailscaleStatus,
};
use serde::Deserialize;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const TIMEZONE_FILE: &str = "/data/system/timezone";
const SETUP_SESSION_FILE: &str = "/run/y2/setup-session.json";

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
    }
}
