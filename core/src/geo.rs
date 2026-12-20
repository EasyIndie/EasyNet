//! Offline country lookup for server and subscription-node addresses.
//!
//! The compact IPv4 range database is embedded from the public-domain
//! `sapics/ip-location-db` `user-country` snapshot (see `data/README.md`).
//! No server address leaves the device for geolocation.

use std::collections::BTreeMap;
use std::io::Read;
#[cfg(not(test))]
use std::net::ToSocketAddrs;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::OnceLock;

#[cfg(not(test))]
use crate::profiles::fetch;
use crate::state::Dirs;

const DATABASE_GZ: &[u8] = include_bytes!("../data/geoip-country-ipv4.bin.gz");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeoLocation {
    pub country_code: String,
    pub country: String,
}

/// Extracts the ISO country code from a regional-indicator flag emoji pair in
/// a node name (e.g. "🇺🇸 US Node" -> "US").
pub fn country_code_from_flag(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    for pair in chars.windows(2) {
        let a = pair[0] as u32;
        let b = pair[1] as u32;
        if (0x1F1E6..=0x1F1FF).contains(&a) && (0x1F1E6..=0x1F1FF).contains(&b) {
            let first = b'A' + (a - 0x1F1E6) as u8;
            let second = b'A' + (b - 0x1F1E6) as u8;
            return Some(format!("{}{}", first as char, second as char));
        }
    }
    None
}

fn read_varint(bytes: &[u8], cursor: &mut usize) -> Option<u32> {
    let mut value = 0u32;
    let mut shift = 0u32;
    loop {
        let byte = *bytes.get(*cursor)?;
        *cursor += 1;
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
        shift += 7;
        if shift >= 35 {
            return None;
        }
    }
}

fn load_index() -> &'static [(u32, u32, [u8; 2])] {
    static INDEX: OnceLock<Vec<(u32, u32, [u8; 2])>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut decoded = Vec::new();
        let mut decoder = flate2::read::GzDecoder::new(DATABASE_GZ);
        if decoder.read_to_end(&mut decoded).is_err() {
            return Vec::new();
        }
        let mut entries = Vec::new();
        let mut cursor = 0usize;
        let mut previous_end: u64 = 0;
        while cursor < decoded.len() {
            let Some(start_delta) = read_varint(&decoded, &mut cursor) else {
                break;
            };
            let Some(length) = read_varint(&decoded, &mut cursor) else {
                break;
            };
            if cursor + 2 > decoded.len() {
                break;
            }
            let code = [decoded[cursor], decoded[cursor + 1]];
            cursor += 2;
            let start = previous_end + u64::from(start_delta);
            let end = start + u64::from(length);
            if start > u64::from(u32::MAX) || end > u64::from(u32::MAX) {
                break;
            }
            entries.push((start as u32, end as u32, code));
            previous_end = end + 1;
        }
        entries
    })
}

fn lookup_ipv4(ip: Ipv4Addr) -> Option<GeoLocation> {
    let index = load_index();
    if index.is_empty() {
        return None;
    }
    let value = u32::from(ip);
    let position = index.partition_point(|entry| entry.0 <= value);
    if position == 0 {
        return None;
    }
    let (_, end, code) = index[position - 1];
    if value > end {
        return None;
    }
    let country_code = String::from_utf8(code.iter().map(u8::to_ascii_uppercase).collect()).ok()?;
    Some(GeoLocation {
        country_code,
        country: String::new(),
    })
}

fn lookup_ip(ip: IpAddr) -> Option<GeoLocation> {
    match ip {
        IpAddr::V4(ip) => lookup_ipv4(ip),
        IpAddr::V6(ip) => ip.to_ipv4_mapped().and_then(lookup_ipv4),
    }
}

fn is_public_ip(ip: IpAddr) -> bool {
    #[cfg(not(test))]
    {
        fetch::is_public_ip(ip)
    }
    #[cfg(test)]
    {
        // Tests only use IP literals and must not touch the network; keep the
        // same public-address filtering so private fixtures stay unfiltered.
        match ip {
            IpAddr::V4(ip) => {
                let octets = ip.octets();
                !(octets[0] == 0
                    || octets[0] == 10
                    || octets[0] == 127
                    || (octets[0] == 100 && (64..=127).contains(&octets[1]))
                    || (octets[0] == 169 && octets[1] == 254)
                    || (octets[0] == 172 && (16..=31).contains(&octets[1]))
                    || (octets[0] == 192 && octets[1] == 168)
                    || (octets[0] == 198 && (octets[1] == 18 || octets[1] == 19))
                    || (octets[0] == 192 && octets[1] == 0 && octets[2] == 2)
                    || (octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
                    || (octets[0] == 203 && octets[1] == 0 && octets[2] == 113)
                    || octets[0] >= 224)
            }
            IpAddr::V6(ip) => {
                if let Some(mapped) = ip.to_ipv4_mapped() {
                    return is_public_ip(IpAddr::V4(mapped));
                }
                let segments = ip.segments();
                !(ip.is_loopback()
                    || ip.is_unspecified()
                    || ip.is_multicast()
                    || (segments[0] & 0xfe00) == 0xfc00
                    || (segments[0] & 0xffc0) == 0xfe80)
            }
        }
    }
}

fn resolve_public_ip(host: &str) -> Option<IpAddr> {
    let host = host.trim();
    if host.is_empty() {
        return None;
    }
    let stripped = host.trim_matches(['[', ']']);
    if let Ok(ip) = stripped.parse::<IpAddr>() {
        return is_public_ip(ip).then_some(ip);
    }
    #[cfg(test)]
    {
        let _ = stripped;
        None
    }
    #[cfg(not(test))]
    {
        let addresses = (stripped, 0u16).to_socket_addrs().ok()?;
        for address in addresses {
            let ip = address.ip();
            if is_public_ip(ip) {
                return Some(ip);
            }
        }
        None
    }
}

/// Looks up countries for several hostnames/IPs in the embedded offline
/// database. Unknown/private hosts and IPv6-only hosts are absent from the map.
pub fn lookup_hosts(_dirs: &Dirs, hosts: &[String]) -> BTreeMap<String, GeoLocation> {
    let mut out = BTreeMap::new();
    for host in hosts {
        let host = host.trim();
        if host.is_empty() || out.contains_key(host) {
            continue;
        }
        if let Some(ip) = resolve_public_ip(host)
            && let Some(location) = lookup_ip(ip)
        {
            out.insert(host.to_string(), location);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_flag_country_codes() {
        assert_eq!(country_code_from_flag("🇺🇸 EasyNet"), Some("US".into()));
        assert_eq!(country_code_from_flag("🇸🇬 Singapore"), Some("SG".into()));
        assert_eq!(country_code_from_flag("EasyNet-Reality"), None);
    }

    #[test]
    fn offline_database_maps_public_ips() {
        assert_eq!(
            lookup_ip("45.63.10.53".parse().unwrap())
                .unwrap()
                .country_code,
            "US"
        );
        assert_eq!(
            lookup_ip("64.176.82.52".parse().unwrap())
                .unwrap()
                .country_code,
            "SG"
        );
        assert!(lookup_ip("127.0.0.1".parse().unwrap()).is_none());
    }
}
