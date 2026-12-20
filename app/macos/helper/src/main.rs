//! Minimal EasyNet tunnel helper.
//!
//! Two modes:
//! - one-shot: `--config <path> [--sing-box <path>] [--check]`
//! - daemon:   `serve --socket <path> [--socket-uid N] [--sing-box <path>] [--log <path>]`
//!
//! The daemon accepts newline-delimited JSON requests on a Unix socket:
//!   {"action":"status"}
//!   {"action":"start","config":"<sing-box config JSON>","mode":"proxy|tun"}
//!   {"action":"stop"}
//!   {"action":"shutdown"}
//! It answers with a JSON status object. `tun` requires the daemon to run as
//! root (the installed launchd helper); proxy mode works as the current user so
//! the IPC can be tested without privileges.

use std::{
    env,
    fs::{self, DirBuilder, OpenOptions},
    io::{BufRead, BufReader, Write},
    os::unix::{
        fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
        net::{UnixListener, UnixStream},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::{Value, json};

unsafe extern "C" {
    fn geteuid() -> u32;
    fn chown(path: *const i8, uid: u32, gid: u32) -> i32;
}

fn is_root() -> bool {
    unsafe { geteuid() == 0 }
}

fn secure_runtime_dir() -> Result<PathBuf, String> {
    let dir = if is_root() {
        PathBuf::from("/var/run/easynet-helper")
    } else {
        let uid = unsafe { geteuid() };
        env::temp_dir().join(format!("easynet-helper-{uid}"))
    };
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| format!("cannot create helper runtime dir {}: {e}", dir.display()))?;
    let meta = fs::symlink_metadata(&dir)
        .map_err(|e| format!("cannot inspect helper runtime dir {}: {e}", dir.display()))?;
    if !meta.file_type().is_dir() || meta.file_type().is_symlink() {
        return Err(format!("helper runtime dir {} is unsafe", dir.display()));
    }
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
        .map_err(|e| format!("cannot secure helper runtime dir: {e}"))?;
    if meta.permissions().mode() & 0o077 != 0 {
        // Re-check after chmod in case it belonged to someone else (best effort).
        let updated = fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
        if updated.permissions().mode() & 0o077 != 0 {
            return Err(format!(
                "helper runtime dir {} is not private",
                dir.display()
            ));
        }
    }
    Ok(dir)
}

fn prepare_log(path: &Path) -> Result<(), String> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && (meta.file_type().is_symlink() || !meta.file_type().is_file())
    {
        return Err(format!("helper log path {} is unsafe", path.display()));
    }
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true).mode(0o600);
    let _ = opts
        .open(path)
        .map_err(|e| format!("cannot prepare helper log: {e}"))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("cannot secure helper log: {e}"))?;
    Ok(())
}

fn validated_config(config: &str) -> Result<(), String> {
    let value: Value =
        serde_json::from_str(config).map_err(|e| format!("invalid helper config JSON: {e}"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "helper config top-level must be an object".to_string())?;
    for key in object.keys() {
        if !matches!(
            key.as_str(),
            "log" | "dns" | "inbounds" | "outbounds" | "route" | "endpoints" | "http_clients"
        ) {
            return Err(format!("helper config contains unsupported section: {key}"));
        }
    }
    if object.contains_key("experimental") {
        return Err("helper config must not contain experimental settings".into());
    }
    if let Some(services) = object.get("services")
        && services.as_array().is_some_and(|items| !items.is_empty())
    {
        return Err("helper config must not start extra services".into());
    }
    if let Some(inbounds) = object.get("inbounds") {
        let items = inbounds
            .as_array()
            .ok_or_else(|| "inbounds must be an array".to_string())?;
        for inbound in items {
            let obj = inbound
                .as_object()
                .ok_or_else(|| "inbound must be an object".to_string())?;
            let kind = obj.get("type").and_then(Value::as_str).unwrap_or("");
            if kind == "tun" {
                continue;
            }
            if !matches!(kind, "mixed" | "socks" | "http") {
                return Err(format!("helper config refuses inbound type: {kind}"));
            }
            let listen = obj.get("listen").and_then(Value::as_str).unwrap_or("");
            let local = matches!(listen, "127.0.0.1" | "::1" | "[::1]");
            if !local {
                return Err(format!(
                    "helper config refuses non-loopback inbound listen address: {listen:?}"
                ));
            }
            let port = obj.get("listen_port").and_then(Value::as_u64).unwrap_or(0);
            if !(1..=65535).contains(&port) {
                return Err("helper config inbound has invalid port".into());
            }
        }
    }
    if let Some(route) = object.get("route").and_then(Value::as_object)
        && let Some(rule_sets) = route.get("rule_set").and_then(Value::as_array)
    {
        for rule_set in rule_sets {
            if let Some(url) = rule_set.get("url").and_then(Value::as_str)
                && !url.starts_with("https://")
            {
                return Err("helper config rule_set URL must use HTTPS".into());
            }
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
const TUN_DNS_SERVER: &str = "172.19.0.2";

#[cfg(target_os = "macos")]
fn parse_default_interface(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let value = line.trim().strip_prefix("interface:")?.trim();
        (!value.is_empty()).then(|| value.to_string())
    })
}

#[cfg(target_os = "macos")]
fn parse_netstat_default_interface(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.first() != Some(&"default") || fields.len() < 4 {
            return None;
        }
        let interface = fields[3];
        (!interface.starts_with("utun")).then(|| interface.to_string())
    })
}

#[cfg(target_os = "macos")]
fn parse_service_for_device(output: &str, device: &str) -> Option<String> {
    let wanted = format!("Device: {device}");
    let mut current: Option<String> = None;
    for line in output.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix('(')
            && let Some(index) = rest.find(") ")
        {
            let name = rest[index + 2..].trim();
            current = (!name.is_empty() && !name.starts_with('*')).then(|| name.to_string());
            continue;
        }
        if line.contains(&wanted)
            && line.split_once(&wanted).is_some_and(|(_, rest)| {
                rest.is_empty() || rest.starts_with(')') || rest.starts_with(',')
            })
            && let Some(service) = current.take()
        {
            return Some(service);
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn dns_backup_path() -> Result<PathBuf, String> {
    Ok(secure_runtime_dir()?.join("dns-backup.json"))
}

#[cfg(target_os = "macos")]
fn flush_dns_cache() {
    let _ = Command::new("/usr/bin/dscacheutil")
        .arg("-flushcache")
        .output();
    let _ = Command::new("/usr/bin/killall")
        .arg("-HUP")
        .arg("mDNSResponder")
        .output();
}

#[cfg(target_os = "macos")]
fn get_dns_servers(service: &str) -> Result<Vec<String>, String> {
    let out = Command::new("/usr/sbin/networksetup")
        .args(["-getdnsservers", service])
        .output()
        .map_err(|e| format!("networksetup -getdnsservers failed: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "networksetup -getdnsservers {service} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    if text.contains("There aren't any DNS Servers") {
        return Ok(Vec::new());
    }
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

#[cfg(target_os = "macos")]
fn restore_dns_backup() -> Result<(), String> {
    let path = dns_backup_path()?;
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("cannot read DNS backup: {error}")),
    };
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("invalid DNS backup: {e}"))?;
    let items = value.as_array().cloned().unwrap_or_default();
    for item in items {
        let Some(service) = item.get("service").and_then(Value::as_str) else {
            continue;
        };
        let servers: Vec<String> = item
            .get("servers")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let mut command = Command::new("/usr/sbin/networksetup");
        command.arg("-setdnsservers").arg(service);
        if servers.is_empty() {
            command.arg("Empty");
        } else {
            for server in &servers {
                command.arg(server);
            }
        }
        let out = command
            .output()
            .map_err(|e| format!("networksetup restore DNS failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "networksetup restore DNS for {service} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    let _ = fs::remove_file(&path);
    flush_dns_cache();
    Ok(())
}

#[cfg(target_os = "macos")]
fn prepare_tun_dns() -> Result<String, String> {
    // Clear any stale backup from an interrupted helper before recording the
    // current system resolver values. The actual DNS switch happens after the
    // TUN is up, but the network service lookup must run before sing-box
    // changes the routing table.
    let _ = restore_dns_backup();
    let route = Command::new("/sbin/route")
        .args(["n", "get", "default"])
        .output()
        .map_err(|e| format!("route get default failed: {e}"))?;
    let mut device = if route.status.success() {
        parse_default_interface(&String::from_utf8_lossy(&route.stdout))
    } else {
        None
    };
    if device.is_none() {
        let netstat = Command::new("/usr/sbin/netstat")
            .args(["-rn", "-f", "inet"])
            .output()
            .map_err(|e| format!("netstat default route failed: {e}"))?;
        if netstat.status.success() {
            device = parse_netstat_default_interface(&String::from_utf8_lossy(&netstat.stdout));
        }
    }
    let device = device.ok_or_else(|| {
        format!(
            "cannot determine default network interface: {}",
            String::from_utf8_lossy(&route.stderr).trim()
        )
    })?;
    if device.starts_with("utun") {
        return Err(format!("default route is already on {device}"));
    }
    let order = Command::new("/usr/sbin/networksetup")
        .arg("-listnetworkserviceorder")
        .output()
        .map_err(|e| format!("networksetup -listnetworkserviceorder failed: {e}"))?;
    if !order.status.success() {
        return Err("cannot list network services".into());
    }
    let service = parse_service_for_device(&String::from_utf8_lossy(&order.stdout), &device)
        .ok_or_else(|| format!("no network service uses default interface {device}"))?;
    let original = get_dns_servers(&service)?;
    let backup = json!([{"service": service, "servers": original}]);
    let path = dns_backup_path()?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true).mode(0o600);
    let mut file = options
        .open(&path)
        .map_err(|e| format!("cannot write DNS backup: {e}"))?;
    file.write_all(backup.to_string().as_bytes())
        .map_err(|e| format!("cannot write DNS backup: {e}"))?;
    Ok(service)
}

#[cfg(target_os = "macos")]
fn apply_tun_dns(service: &str) -> Result<(), String> {
    let out = Command::new("/usr/sbin/networksetup")
        .args(["-setdnsservers", service, TUN_DNS_SERVER])
        .output()
        .map_err(|e| format!("networksetup set DNS failed: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "networksetup set DNS for {service} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    flush_dns_cache();
    eprintln!("helper: set {service} DNS to {TUN_DNS_SERVER}");
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn restore_dns_backup() -> Result<(), String> {
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn prepare_tun_dns() -> Result<String, String> {
    Ok(String::new())
}

#[cfg(not(target_os = "macos"))]
fn apply_tun_dns(_service: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "macos")]
mod macos_peer {
    use std::ffi::{CString, c_char, c_int, c_void};
    use std::os::unix::io::AsRawFd;
    use std::os::unix::net::UnixStream;

    type OSStatus = i32;
    type CFTypeRef = *const c_void;
    type CFStringRef = *const c_void;
    type CFDictionaryRef = *const c_void;
    type CFNumberRef = *const c_void;
    type SecCodeRef = *mut c_void;
    type SecRequirementRef = *const c_void;

    const SOL_LOCAL: c_int = 0;
    const LOCAL_PEERPID: c_int = 0x002;
    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_CF_NUMBER_SINT32_TYPE: c_int = 3;

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecCodeCopyGuestWithAttributes(
            code: SecCodeRef,
            attributes: CFDictionaryRef,
            flags: u32,
            out: *mut SecCodeRef,
        ) -> OSStatus;
        fn SecCodeCheckValidity(
            code: SecCodeRef,
            flags: u32,
            requirement: SecRequirementRef,
        ) -> OSStatus;
        fn SecRequirementCreateWithString(
            text: CFStringRef,
            flags: u32,
            out: *mut SecRequirementRef,
        ) -> OSStatus;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFDictionaryCreate(
            allocator: *const c_void,
            keys: *const CFTypeRef,
            values: *const CFTypeRef,
            num_values: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> CFDictionaryRef;
        fn CFStringCreateWithCString(
            allocator: *const c_void,
            text: *const c_char,
            encoding: u32,
        ) -> CFStringRef;
        fn CFNumberCreate(
            allocator: *const c_void,
            number_type: c_int,
            value: *const c_void,
        ) -> CFNumberRef;
        fn CFRelease(value: CFTypeRef);
        fn getpeereid(fd: c_int, euid: *mut u32, egid: *mut u32) -> c_int;
        fn getsockopt(
            fd: c_int,
            level: c_int,
            optname: c_int,
            optval: *mut c_void,
            optlen: *mut u32,
        ) -> c_int;
        static kSecGuestAttributePid: CFTypeRef;
        static kCFTypeDictionaryKeyCallBacks: u8;
        static kCFTypeDictionaryValueCallBacks: u8;
    }

    pub fn peer_uid(stream: &UnixStream) -> Result<u32, String> {
        let mut uid = 0u32;
        let mut gid = 0u32;
        let rc = unsafe { getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
        if rc != 0 {
            return Err("cannot determine peer uid".into());
        }
        Ok(uid)
    }

    fn peer_pid(stream: &UnixStream) -> Result<i32, String> {
        let mut pid: i32 = 0;
        let mut len = std::mem::size_of::<i32>() as u32;
        let rc = unsafe {
            getsockopt(
                stream.as_raw_fd(),
                SOL_LOCAL,
                LOCAL_PEERPID,
                &mut pid as *mut i32 as *mut c_void,
                &mut len,
            )
        };
        if rc != 0 || pid <= 0 {
            return Err("cannot determine peer pid".into());
        }
        Ok(pid)
    }

    pub fn verify_requirement(stream: &UnixStream, requirement: &str) -> Result<(), String> {
        let pid = peer_pid(stream)?;
        let requirement_c = CString::new(requirement).map_err(|_| "invalid host requirement")?;
        let mut code: SecCodeRef = std::ptr::null_mut();
        let mut req: SecRequirementRef = std::ptr::null();
        let mut dict: CFDictionaryRef = std::ptr::null();
        let mut req_string: CFStringRef = std::ptr::null();
        let mut pid_number: CFNumberRef = std::ptr::null();
        let result = (|| -> Result<(), String> {
            let string = unsafe {
                CFStringCreateWithCString(
                    std::ptr::null(),
                    requirement_c.as_ptr(),
                    K_CF_STRING_ENCODING_UTF8,
                )
            };
            if string.is_null() {
                return Err("cannot create host requirement string".into());
            }
            req_string = string;
            let status = unsafe { SecRequirementCreateWithString(req_string, 0, &mut req) };
            if status != 0 || req.is_null() {
                return Err(format!("invalid host code requirement (OSStatus {status})"));
            }
            let pid_value = pid;
            let number = unsafe {
                CFNumberCreate(
                    std::ptr::null(),
                    K_CF_NUMBER_SINT32_TYPE,
                    &pid_value as *const i32 as *const c_void,
                )
            };
            if number.is_null() {
                return Err("cannot create peer pid attribute".into());
            }
            pid_number = number;
            let keys = [unsafe { kSecGuestAttributePid }];
            let values = [pid_number as CFTypeRef];
            let dictionary = unsafe {
                CFDictionaryCreate(
                    std::ptr::null(),
                    keys.as_ptr(),
                    values.as_ptr(),
                    1,
                    std::ptr::addr_of!(kCFTypeDictionaryKeyCallBacks) as *const c_void,
                    std::ptr::addr_of!(kCFTypeDictionaryValueCallBacks) as *const c_void,
                )
            };
            if dictionary.is_null() {
                return Err("cannot create peer attributes dictionary".into());
            }
            dict = dictionary;
            let status =
                unsafe { SecCodeCopyGuestWithAttributes(std::ptr::null_mut(), dict, 0, &mut code) };
            if status != 0 || code.is_null() {
                return Err(format!(
                    "peer process has no valid code signature (OSStatus {status})"
                ));
            }
            let status = unsafe { SecCodeCheckValidity(code, 0, req) };
            if status != 0 {
                return Err(format!(
                    "peer code signature does not satisfy EasyNet host requirement (OSStatus {status})"
                ));
            }
            Ok(())
        })();
        unsafe {
            if !pid_number.is_null() {
                CFRelease(pid_number as CFTypeRef);
            }
            if !req_string.is_null() {
                CFRelease(req_string as CFTypeRef);
            }
            if !dict.is_null() {
                CFRelease(dict as CFTypeRef);
            }
            if !req.is_null() {
                CFRelease(req as CFTypeRef);
            }
            if !code.is_null() {
                CFRelease(code as CFTypeRef);
            }
        }
        result
    }

    pub fn authorize(
        stream: &UnixStream,
        allowed_uid: u32,
        requirement: Option<&str>,
    ) -> Result<(), String> {
        let uid = peer_uid(stream)?;
        if uid != allowed_uid {
            return Err(format!(
                "peer uid {uid} is not allowed (expected {allowed_uid})"
            ));
        }
        if let Some(requirement) = requirement {
            verify_requirement(stream, requirement)?;
        }
        Ok(())
    }
}

#[cfg(not(target_os = "macos"))]
mod macos_peer {
    use std::os::unix::net::UnixStream;

    pub fn authorize(
        _stream: &UnixStream,
        _allowed_uid: u32,
        _requirement: Option<&str>,
    ) -> Result<(), String> {
        Err("helper peer authentication is only implemented on macOS".into())
    }
}

struct State {
    sing_box: PathBuf,
    log_path: PathBuf,
    child: Option<Child>,
    config_path: Option<PathBuf>,
    mode: String,
    status: String,
    detail: String,
}

impl State {
    fn new(sing_box: PathBuf, log_path: PathBuf) -> Self {
        Self {
            sing_box,
            log_path,
            child: None,
            config_path: None,
            mode: "proxy".into(),
            status: "disconnected".into(),
            detail: String::new(),
        }
    }

    fn log_tail(&self) -> String {
        let text = fs::read_to_string(&self.log_path).unwrap_or_default();
        let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        lines[lines.len().saturating_sub(4)..].join(" | ")
    }

    fn refresh(&mut self) {
        let Some(child) = self.child.as_mut() else {
            return;
        };
        match child.try_wait() {
            Ok(Some(status)) => {
                self.child = None;
                self.status = "error".into();
                self.detail = format!("sing-box exited ({status}): {}", self.log_tail());
                if is_root() {
                    let _ = restore_dns_backup();
                }
            }
            Ok(None) => {}
            Err(e) => {
                self.status = "error".into();
                self.detail = format!("wait failed: {e}");
            }
        }
    }

    fn payload(&self) -> Value {
        let pid = self.child.as_ref().map(Child::id).unwrap_or(0);
        json!({
            "status": self.status,
            "mode": self.mode,
            "detail": self.detail,
            "pid": pid,
            "root": is_root(),
        })
    }

    fn stop_inner(&mut self) -> Value {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(path) = self.config_path.take() {
            let _ = fs::remove_file(path);
        }
        if is_root() {
            let _ = restore_dns_backup();
        }
        self.status = "disconnected".into();
        self.detail.clear();
        self.payload()
    }

    fn check_config(&self, config_path: &Path) -> Result<(), String> {
        let out = Command::new(&self.sing_box)
            .arg("check")
            .arg("-c")
            .arg(config_path)
            .output()
            .map_err(|e| format!("cannot run {}: {e}", self.sing_box.display()))?;
        if out.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            Err(format!(
                "sing-box check failed ({}): {} {}",
                out.status,
                stderr.trim(),
                stdout.trim()
            ))
        }
    }

    fn start(&mut self, config_content: &str, mode: &str) -> Value {
        self.refresh();
        if self.child.is_some() {
            // A start request while connected switches servers / reloads the
            // config: the old sing-box process must stop before starting new.
            self.stop_inner();
        }
        self.mode = mode.to_string();
        if mode == "tun" && !is_root() {
            self.status = "error".into();
            self.detail =
                "privileged helper is not running as root; install/launch the helper with sudo"
                    .into();
            return self.payload();
        }
        if let Err(err) = validated_config(config_content) {
            self.status = "error".into();
            self.detail = err;
            return self.payload();
        }
        let log_target = if self.log_path.as_os_str().is_empty() {
            match secure_runtime_dir() {
                Ok(dir) => dir.join("helper.log"),
                Err(err) => {
                    self.status = "error".into();
                    self.detail = err;
                    return self.payload();
                }
            }
        } else {
            self.log_path.clone()
        };
        if let Err(err) = prepare_log(&log_target) {
            self.status = "error".into();
            self.detail = err;
            return self.payload();
        }
        let runtime_dir = match secure_runtime_dir() {
            Ok(dir) => dir,
            Err(err) => {
                self.status = "error".into();
                self.detail = err;
                return self.payload();
            }
        };
        let config_path = runtime_dir.join(format!(
            "config-{}-{}.json",
            std::process::id(),
            now_nanos()
        ));
        let mut create_opts = OpenOptions::new();
        create_opts.write(true).create_new(true).mode(0o600);
        let mut config_file = match create_opts.open(&config_path) {
            Ok(file) => file,
            Err(e) => {
                self.status = "error".into();
                self.detail = format!("cannot create secure temp config: {e}");
                return self.payload();
            }
        };
        if let Err(e) = config_file.write_all(config_content.as_bytes()) {
            let _ = fs::remove_file(&config_path);
            self.status = "error".into();
            self.detail = format!("cannot write temp config: {e}");
            return self.payload();
        }
        drop(config_file);
        if let Err(err) = self.check_config(&config_path) {
            let _ = fs::remove_file(&config_path);
            self.status = "error".into();
            self.detail = err;
            return self.payload();
        }
        let tun_dns_service = if mode == "tun" && is_root() {
            match prepare_tun_dns() {
                Ok(service) => Some(service),
                Err(err) => {
                    let _ = fs::remove_file(&config_path);
                    self.status = "error".into();
                    self.detail = format!("failed to prepare system DNS: {err}");
                    return self.payload();
                }
            }
        } else {
            None
        };
        let log = match OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&log_target)
        {
            Ok(file) => file,
            Err(e) => {
                let _ = fs::remove_file(&config_path);
                if is_root() {
                    let _ = restore_dns_backup();
                }
                self.status = "error".into();
                self.detail = format!("cannot open helper log: {e}");
                return self.payload();
            }
        };
        let log_err = match log.try_clone() {
            Ok(file) => file,
            Err(e) => {
                let _ = fs::remove_file(&config_path);
                if is_root() {
                    let _ = restore_dns_backup();
                }
                self.status = "error".into();
                self.detail = format!("cannot clone helper log: {e}");
                return self.payload();
            }
        };
        let spawn = Command::new(&self.sing_box)
            .arg("run")
            .arg("-c")
            .arg(&config_path)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err))
            .spawn();
        match spawn {
            Ok(child) => {
                self.child = Some(child);
                self.config_path = Some(config_path);
                self.status = "connected".into();
                self.detail = format!("mode={mode}");
                std::thread::sleep(Duration::from_millis(500));
                self.refresh();
                if self.status == "connected"
                    && let Some(service) = tun_dns_service.as_deref()
                    && let Err(error) = apply_tun_dns(service)
                {
                    self.stop_inner();
                    self.status = "error".into();
                    self.detail = format!("failed to configure system DNS: {error}");
                    return self.payload();
                }
                if self.status != "connected" && is_root() {
                    let _ = restore_dns_backup();
                }
                if self.status == "connected" {
                    self.detail = format!(
                        "pid={} mode={} root={}",
                        self.child.as_ref().map(Child::id).unwrap_or(0),
                        self.mode,
                        is_root()
                    );
                }
            }
            Err(e) => {
                let _ = fs::remove_file(&config_path);
                if is_root() {
                    let _ = restore_dns_backup();
                }
                self.status = "error".into();
                self.detail = format!("spawn sing-box failed: {e}");
            }
        }
        self.payload()
    }
}

impl Drop for State {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

fn now_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn send_json(stream: &mut UnixStream, value: &Value) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(value).unwrap_or_default();
    bytes.push(b'\n');
    stream.write_all(&bytes)
}

fn handle_request(state: &Arc<Mutex<State>>, request: &Value) -> (Value, bool) {
    let action = request
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match action {
        "status" => {
            let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
            guard.refresh();
            (guard.payload(), false)
        }
        "start" => {
            let config = request
                .get("config")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let mode = request
                .get("mode")
                .and_then(Value::as_str)
                .unwrap_or("proxy");
            let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
            if config.trim().is_empty() {
                guard.status = "error".into();
                guard.detail = "missing config".into();
                (guard.payload(), false)
            } else {
                (guard.start(config, mode), false)
            }
        }
        "stop" => {
            let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
            (guard.stop_inner(), false)
        }
        "shutdown" => {
            let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
            let payload = guard.stop_inner();
            (payload, true)
        }
        other => (
            json!({"status":"error","detail":format!("unknown action: {other}")}),
            false,
        ),
    }
}

fn serve(
    socket: PathBuf,
    socket_uid: Option<u32>,
    sing_box: PathBuf,
    log_path: PathBuf,
    host_requirement: Option<String>,
) -> ExitCode {
    let allowed_uid =
        socket_uid.unwrap_or_else(|| if is_root() { 0 } else { unsafe { geteuid() } });
    if is_root() && host_requirement.is_none() {
        eprintln!("helper: root mode requires --host-requirement (refusing to start)");
        return ExitCode::from(2);
    }
    if is_root()
        && let Err(error) = restore_dns_backup()
    {
        eprintln!("helper: stale DNS backup restore failed: {error}");
    }
    if let Some(parent) = socket.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket);
    let cleanup_socket = socket.clone();
    let listener = match UnixListener::bind(&socket) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("helper: cannot bind {}: {e}", socket.display());
            return ExitCode::from(1);
        }
    };
    let _ = fs::set_permissions(&socket, fs::Permissions::from_mode(0o600));
    if let Some(uid) = socket_uid
        && let Ok(cpath) = std::ffi::CString::new(socket.as_os_str().as_encoded_bytes())
    {
        unsafe {
            let _ = chown(cpath.as_ptr(), uid, u32::MAX);
        }
    }
    eprintln!(
        "helper: listening on {} (root={}, sing-box={})",
        socket.display(),
        is_root(),
        sing_box.display()
    );
    let state = Arc::new(Mutex::new(State::new(sing_box, log_path)));
    'accept: for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        if let Err(error) = macos_peer::authorize(&stream, allowed_uid, host_requirement.as_deref())
        {
            let _ = send_json(
                &mut stream,
                &json!({"status":"error","detail":format!("helper refused client: {error}")}),
            );
            continue;
        }
        let mut line = String::new();
        let mut reader = match stream.try_clone() {
            Ok(clone) => BufReader::new(clone),
            Err(_) => continue,
        };
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(line.trim()) {
            Ok(value) => value,
            Err(e) => {
                let _ = send_json(
                    &mut stream,
                    &json!({"status":"error","detail":format!("invalid json: {e}")}),
                );
                continue;
            }
        };
        let (response, shutdown) = handle_request(&state, &request);
        let _ = send_json(&mut stream, &response);
        if shutdown {
            break 'accept;
        }
    }
    let _ = fs::remove_file(cleanup_socket);
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "serve") {
        args.remove(0);
        let mut socket: Option<PathBuf> = None;
        let mut socket_uid: Option<u32> = None;
        let mut sing_box = default_sing_box();
        let mut log_path = PathBuf::new();
        let mut host_requirement: Option<String> = None;
        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--socket" => socket = it.next().map(PathBuf::from),
                "--socket-uid" => socket_uid = it.next().and_then(|v| v.parse().ok()),
                "--sing-box" => {
                    if let Some(v) = it.next() {
                        sing_box = PathBuf::from(v);
                    }
                }
                "--log" => log_path = it.next().map(PathBuf::from).unwrap_or_default(),
                "--host-requirement" => {
                    let value = it
                        .next()
                        .or_else(|| env::var("EASYNET_HELPER_HOST_REQUIREMENT").ok());
                    host_requirement = value.map(|value| {
                        fs::read_to_string(&value)
                            .map(|text| text.trim().to_string())
                            .ok()
                            .filter(|text| !text.is_empty())
                            .unwrap_or(value)
                    });
                }
                other => {
                    eprintln!("helper: unknown serve argument {other}");
                    return ExitCode::from(2);
                }
            }
        }
        let Some(socket) = socket else {
            eprintln!("helper: serve requires --socket");
            return ExitCode::from(2);
        };
        return serve(socket, socket_uid, sing_box, log_path, host_requirement);
    }

    let mut config: Option<PathBuf> = None;
    let mut sing_box = default_sing_box();
    let mut check_only = false;
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--config" | "-c" => config = it.next().map(PathBuf::from),
            "--sing-box" => sing_box = it.next().map(PathBuf::from).unwrap_or(sing_box),
            "--check" => check_only = true,
            other => {
                eprintln!("helper: unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(config) = config else {
        eprintln!("helper: --config is required (or use serve)");
        return ExitCode::from(2);
    };
    if !config.is_file() {
        eprintln!("helper: config not found: {}", config.display());
        return ExitCode::from(2);
    }
    if check_only {
        let status = Command::new(&sing_box)
            .arg("check")
            .arg("-c")
            .arg(&config)
            .status();
        return match status {
            Ok(s) if s.success() => {
                println!("helper: sing-box check OK ({})", config.display());
                ExitCode::SUCCESS
            }
            Ok(s) => ExitCode::from(s.code().unwrap_or(1) as u8),
            Err(e) => {
                eprintln!("helper: cannot run {}: {e}", sing_box.display());
                ExitCode::from(1)
            }
        };
    }
    eprintln!(
        "helper: starting sing-box ({}) with {}",
        sing_box.display(),
        config.display()
    );
    let err = Command::new(&sing_box)
        .arg("run")
        .arg("-c")
        .arg(&config)
        .exec();
    eprintln!("helper: exec {} failed: {err}", sing_box.display());
    ExitCode::from(1)
}

fn default_sing_box() -> PathBuf {
    env::var_os("EASYNET_SINGBOX")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/opt/homebrew/bin/sing-box"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn config_validation_enforces_loopback_and_safe_sections() {
        let good = json!({
            "log": {"level": "info"},
            "inbounds": [
                {"type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 7890},
                {"type": "tun", "tag": "tun-in"}
            ],
            "outbounds": [{"type": "direct", "tag": "DIRECT"}],
            "route": {"final": "DIRECT"}
        });
        assert!(validated_config(&good.to_string()).is_ok());

        let mut lan = good.clone();
        lan["inbounds"][0]["listen"] = json!("0.0.0.0");
        assert!(validated_config(&lan.to_string()).is_err());

        let mut experimental = good.clone();
        experimental["experimental"] =
            json!({"clash_api": {"external_controller": "0.0.0.0:9090"}});
        assert!(validated_config(&experimental.to_string()).is_err());

        let mut unknown_inbound = good.clone();
        unknown_inbound["inbounds"][0]["type"] = json!("shadowsocks");
        assert!(validated_config(&unknown_inbound.to_string()).is_err());

        let mut remote_plain = good.clone();
        remote_plain["route"]["rule_set"] =
            json!([{"type": "remote", "url": "http://127.0.0.1/x"}]);
        assert!(validated_config(&remote_plain.to_string()).is_err());
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn parse_macos_network_helpers() {
        let order = "(1) USB LAN\n(Hardware Port: USB, Device: en6)\n\n(2) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en0)\n\n(3) Shadowrocket\n(Hardware Port: tun, Device: )\n";
        assert_eq!(
            parse_service_for_device(order, "en0").as_deref(),
            Some("Wi-Fi")
        );
        assert_eq!(
            parse_service_for_device(order, "en6").as_deref(),
            Some("USB LAN")
        );
        assert_eq!(parse_service_for_device(order, "en99"), None);
        let route = "   route to: default\ninterface: en0\n    flags: UP\n";
        assert_eq!(parse_default_interface(route).as_deref(), Some("en0"));
        let netstat = "Routing tables\n\ndefault            192.168.0.1        UGScg                 en0\n128.0/1            172.19.0.1         UGSc                  utun7\n";
        assert_eq!(
            parse_netstat_default_interface(netstat).as_deref(),
            Some("en0")
        );
        assert_eq!(
            parse_netstat_default_interface("default 172.19.0.1 UGSc utun7\n"),
            None
        );
    }

    #[test]
    fn peer_uid_check_rejects_mismatch() {
        // A fresh socket pair has a valid peer uid; mismatched expectations fail.
        let (a, _b) = std::os::unix::net::UnixStream::pair().unwrap();
        let uid = macos_peer::peer_uid(&a).unwrap();
        assert!(macos_peer::authorize(&a, uid, None).is_ok());
        assert!(macos_peer::authorize(&a, uid.wrapping_add(1), None).is_err());
    }
}
