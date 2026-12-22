//! Vultr API v2 provider implementation.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::http::{Http, NativeHttp};
use super::{
    AccountBilling, BillingHistoryEntry, BillingItem, CloudError, CloudInstance, CreateRequest,
    OsImage, Plan, Provider, ProviderBilling, Region, message,
};

const BASE: &str = "https://api.vultr.com/v2";

pub struct Vultr {
    http: Arc<dyn Http>,
}

impl Vultr {
    pub fn new(api_key: String) -> Self {
        Self {
            http: Arc::new(NativeHttp::new(api_key, BASE)),
        }
    }

    #[cfg(test)]
    pub fn with_http(http: Arc<dyn Http>) -> Self {
        Self { http }
    }

    fn list_pages(&self, path: &str) -> Result<Vec<Value>, CloudError> {
        let mut url = path.to_string();
        let mut items = Vec::new();
        for _ in 0..50 {
            let data = self.http.request("GET", &url, None)?;
            if let Some(array) = data.get("plans").and_then(Value::as_array) {
                items.extend(array.iter().cloned());
            } else if let Some(array) = data.get("instances").and_then(Value::as_array) {
                items.extend(array.iter().cloned());
            } else if let Some(array) = data.get("regions").and_then(Value::as_array) {
                items.extend(array.iter().cloned());
            } else if let Some(array) = data.get("os").and_then(Value::as_array) {
                items.extend(array.iter().cloned());
            } else if let Some(array) = data.get("ssh_keys").and_then(Value::as_array) {
                items.extend(array.iter().cloned());
            }
            let next = data
                .pointer("/meta/links/next")
                .and_then(Value::as_str)
                .filter(|next| !next.is_empty());
            match next {
                Some(next) => url = next.to_string(),
                None => break,
            }
        }
        Ok(items)
    }

    fn request_data(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, CloudError> {
        let data = self.http.request(method, path, body)?;
        Ok(data)
    }

    fn instance_from_value(value: &Value) -> Result<CloudInstance, CloudError> {
        let object = value
            .get("instance")
            .unwrap_or(value)
            .as_object()
            .ok_or_else(|| message("invalid Vultr instance response"))?;
        let text = |key: &str| {
            object
                .get(key)
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    Value::Null => String::new(),
                    other => other.to_string(),
                })
                .unwrap_or_default()
        };
        Ok(CloudInstance {
            id: text("id"),
            label: text("label"),
            hostname: text("hostname"),
            region: text("region"),
            plan: text("plan"),
            status: text("status"),
            power_status: text("power_status"),
            main_ip: text("main_ip"),
            os: text("os"),
        })
    }

    fn plan_from_value(value: &Value) -> Result<Plan, CloudError> {
        let object = value
            .as_object()
            .ok_or_else(|| message("invalid Vultr plan response"))?;
        let number = |key: &str| -> f64 {
            match object.get(key) {
                Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
                Some(Value::String(s)) => s.parse().unwrap_or(0.0),
                _ => 0.0,
            }
        };
        let integer = |key: &str| -> u64 {
            match object.get(key) {
                Some(Value::Number(n)) => n.as_u64().unwrap_or(0),
                Some(Value::String(s)) => s.parse().unwrap_or(0),
                _ => 0,
            }
        };
        let id = object
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let locations = object
            .get("locations")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        Ok(Plan {
            supports_ipv4: !id.contains("-v6"),
            id,
            kind: object
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            vcpu_count: integer("vcpu_count") as u32,
            ram_mb: integer("ram"),
            disk_gb: integer("disk"),
            monthly_usd: number("monthly_cost"),
            hourly_usd: number("hourly_cost"),
            locations,
            bandwidth_gb: integer("bandwidth"),
        })
    }

    fn region_from_value(value: &Value) -> Region {
        let text = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        Region {
            id: text("id"),
            city: text("city"),
            country: text("country"),
            continent: text("continent"),
        }
    }

    fn os_from_value(value: &Value) -> OsImage {
        let text = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        OsImage {
            id: value.get("id").and_then(Value::as_u64).unwrap_or(0) as u32,
            name: text("name"),
            family: text("family"),
            arch: text("arch"),
        }
    }

    fn ssh_key_id(value: &Value) -> String {
        value
            .get("id")
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_default()
    }

    fn money(value: &Value, key: &str) -> Result<String, CloudError> {
        let raw = Self::text(value, key);
        if !raw.parse::<f64>().is_ok_and(f64::is_finite) {
            return Err(message(format!(
                "missing or invalid Vultr billing field: {key}"
            )));
        }
        Ok(raw)
    }

    fn number(value: &Value) -> f64 {
        match value {
            Value::Number(n) => n.as_f64().unwrap_or(0.0),
            Value::String(s) => s.parse().unwrap_or(0.0),
            _ => 0.0,
        }
    }

    fn text(value: &Value, key: &str) -> String {
        value
            .get(key)
            .map(|v| match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            })
            .unwrap_or_default()
    }

    fn billing_item_from_value(value: &Value) -> Result<BillingItem, CloudError> {
        Ok(BillingItem {
            description: Self::text(value, "description"),
            product: Self::text(value, "product"),
            start_date: Self::text(value, "start_date"),
            end_date: Self::text(value, "end_date"),
            units: value.get("units").map(Self::number).unwrap_or(0.0),
            unit_type: Self::text(value, "unit_type"),
            unit_price: Self::money(value, "unit_price")?,
            total: Self::money(value, "total")?,
        })
    }

    fn billing_history_from_value(value: &Value) -> Result<BillingHistoryEntry, CloudError> {
        Ok(BillingHistoryEntry {
            id: value.get("id").map(Self::number).unwrap_or(0.0) as u64,
            date: Self::text(value, "date"),
            kind: Self::text(value, "type"),
            description: Self::text(value, "description"),
            amount: Self::money(value, "amount")?,
            balance: Self::money(value, "balance")?,
        })
    }

    fn ssh_key_content(value: &Value) -> String {
        value
            .get("ssh_key")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string()
    }
}

fn resource_id(id: &str) -> Result<&str, CloudError> {
    if id.is_empty() || id.len() > 80 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(message("invalid Vultr resource ID"));
    }
    Ok(id)
}

impl Provider for Vultr {
    fn name(&self) -> &'static str {
        "vultr"
    }

    fn validate(&self) -> Result<(), CloudError> {
        // Vultr's /plans, /regions and /os endpoints are public catalog APIs;
        // an invalid key can still list them. /instances is authenticated and
        // matches the entitlement needed for provisioning, so use it to reject
        // bad keys before saving them locally.
        self.request_data("GET", "/instances?per_page=1", None)
            .map(|_| ())
    }

    fn plans(&self) -> Result<Vec<Plan>, CloudError> {
        self.list_pages("/plans?type=all&per_page=500")?
            .iter()
            .map(Self::plan_from_value)
            .collect()
    }

    fn regions(&self) -> Result<Vec<Region>, CloudError> {
        Ok(self
            .list_pages("/regions?per_page=500")?
            .iter()
            .map(Self::region_from_value)
            .collect())
    }

    fn os_images(&self) -> Result<Vec<OsImage>, CloudError> {
        Ok(self
            .list_pages("/os?per_page=500")?
            .iter()
            .map(Self::os_from_value)
            .collect())
    }

    fn instances(&self) -> Result<Vec<CloudInstance>, CloudError> {
        self.list_pages("/instances?per_page=100")?
            .iter()
            .map(Self::instance_from_value)
            .collect()
    }

    fn ensure_ssh_key(&self, name: &str, public_key: &str) -> Result<String, CloudError> {
        let keys = self.list_pages("/ssh-keys?per_page=500")?;
        let wanted = public_key.trim();
        for key in &keys {
            if Self::ssh_key_content(key) == wanted {
                let id = Self::ssh_key_id(key);
                if id.is_empty() {
                    return Err(message("Vultr SSH key entry has no id"));
                }
                return Ok(id);
            }
        }
        let existing_names: HashSet<String> = keys
            .iter()
            .filter_map(|key| key.get("name").and_then(Value::as_str))
            .map(str::to_string)
            .collect();
        let mut key_name = name.to_string();
        if existing_names.contains(name) {
            let digest = Sha256::digest(wanted.as_bytes());
            let suffix: String = digest.iter().take(4).map(|b| format!("{b:02x}")).collect();
            key_name = format!("{name}-{suffix}");
            let mut n = 2;
            while existing_names.contains(&key_name) {
                key_name = format!("{name}-{suffix}-{n}");
                n += 1;
            }
        }
        let data = self.request_data(
            "POST",
            "/ssh-keys",
            Some(&json!({"name": key_name, "ssh_key": wanted})),
        )?;
        let id = data
            .get("ssh_key")
            .map(Self::ssh_key_id)
            .unwrap_or_default();
        if id.is_empty() {
            return Err(message("Vultr did not return an SSH key id"));
        }
        Ok(id)
    }

    fn create_instance(&self, request: &CreateRequest) -> Result<CloudInstance, CloudError> {
        let body = json!({
            "region": request.region,
            "plan": request.plan,
            "os_id": request.os_id,
            "label": request.label,
            "hostname": request.hostname,
            "backups": if request.backups { "enabled" } else { "disabled" },
            "sshkey_id": request.ssh_key_ids,
            "enable_ipv6": false,
            "ddos_protection": false,
            "activation_email": false
        });
        let data = self.request_data("POST", "/instances", Some(&body))?;
        Self::instance_from_value(&data)
    }

    fn get_instance(&self, id: &str) -> Result<Option<CloudInstance>, CloudError> {
        match self.request_data("GET", &format!("/instances/{id}"), None) {
            Ok(data) => Ok(Some(Self::instance_from_value(&data)?)),
            Err(CloudError::Http { status: 404, .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn delete_instance(&self, id: &str) -> Result<(), CloudError> {
        let _ = self.request_data("DELETE", &format!("/instances/{id}"), None)?;
        Ok(())
    }

    fn traffic(&self, id: &str) -> Result<Vec<super::DailyTraffic>, CloudError> {
        let data = self.request_data(
            "GET",
            &format!("/instances/{}/bandwidth", resource_id(id)?),
            None,
        )?;
        let mut days = Vec::new();
        for (date, row) in data["bandwidth"]
            .as_object()
            .ok_or_else(|| message("missing bandwidth history"))?
        {
            if !crate::costs::valid_date(date) {
                return Err(message("invalid traffic date"));
            }
            let bytes = |key: &str| {
                row[key]
                    .as_u64()
                    .ok_or_else(|| message("invalid traffic counter"))
            };
            days.push(super::DailyTraffic {
                date: date.clone(),
                incoming_bytes: bytes("incoming_bytes")?,
                outgoing_bytes: bytes("outgoing_bytes")?,
            });
        }
        days.sort_by(|a, b| a.date.cmp(&b.date));
        Ok(days)
    }
    fn firewall(&self, id: &str) -> Result<String, CloudError> {
        let d = self.request_data("GET", &format!("/instances/{}", resource_id(id)?), None)?;
        d["instance"]["firewall_group_id"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| message("missing firewall assignment"))
    }
    fn billing(&self) -> Result<ProviderBilling, CloudError> {
        let account_data = self.request_data("GET", "/account", None)?;
        let account = account_data.get("account").unwrap_or(&account_data);
        let pending_data =
            self.request_data("GET", "/billing/pending-charges?per_page=100", None)?;
        let pending = pending_data
            .get("pending_charges")
            .and_then(Value::as_array)
            .ok_or_else(|| message("missing Vultr pending_charges"))?
            .iter()
            .map(Self::billing_item_from_value)
            .collect::<Result<Vec<_>, _>>()?;
        let history_data = self.request_data("GET", "/billing/history?per_page=20", None)?;
        let mut history = history_data
            .get("billing_history")
            .and_then(Value::as_array)
            .ok_or_else(|| message("missing Vultr billing_history"))?
            .iter()
            .map(Self::billing_history_from_value)
            .collect::<Result<Vec<_>, _>>()?;
        history.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
        history.truncate(20);
        Ok(ProviderBilling {
            provider: "vultr".into(),
            account: AccountBilling {
                balance: Self::money(account, "balance")?,
                pending_charges: Self::money(account, "pending_charges")?,
                last_payment_date: Self::text(account, "last_payment_date"),
                last_payment_amount: if Self::text(account, "last_payment_date").is_empty() {
                    String::new()
                } else {
                    Self::money(account, "last_payment_amount")?
                },
            },
            pending,
            history,
            synced_unix: super::now_unix(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct FakeHttp {
        responses: Mutex<Vec<Value>>,
        requests: Mutex<Vec<(String, String, Option<Value>)>>,
    }

    impl FakeHttp {
        fn new(responses: Vec<Value>) -> Self {
            Self {
                responses: Mutex::new(responses),
                requests: Mutex::new(Vec::new()),
            }
        }
    }

    impl Http for FakeHttp {
        fn request(
            &self,
            method: &str,
            url: &str,
            body: Option<&Value>,
        ) -> Result<Value, CloudError> {
            self.requests.lock().unwrap().push((
                method.to_string(),
                url.to_string(),
                body.cloned(),
            ));
            let mut responses = self.responses.lock().unwrap();
            if responses.is_empty() {
                return Err(message("no fake response"));
            }
            Ok(responses.remove(0))
        }
    }

    #[test]
    fn bandwidth_and_firewall_are_read_only() {
        let http = Arc::new(FakeHttp::new(vec![
            json!({"bandwidth":{"2026-01-01":{"incoming_bytes":4,"outgoing_bytes":6}}}),
            json!({"instance":{"firewall_group_id":""}}),
        ]));
        let v = Vultr::with_http(http.clone());
        assert!(v.traffic("../other").is_err());
        assert_eq!(v.traffic("a").unwrap()[0].outgoing_bytes, 6);
        assert_eq!(v.firewall("a").unwrap(), "");
        let requests = http.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert!(
            requests
                .iter()
                .all(|(method, _, body)| method == "GET" && body.is_none())
        );
    }

    #[test]
    fn billing_does_not_invent_missing_balances() {
        let http = Arc::new(FakeHttp::new(vec![
            json!({"account":{}}),
            json!({"pending_charges":[]}),
            json!({"billing_history":[]}),
        ]));
        assert!(Vultr::with_http(http).billing().is_err());
    }

    #[test]
    fn validate_checks_authenticated_instances_endpoint() {
        let http = Arc::new(FakeHttp::new(vec![json!({
            "instances": [],
            "meta": {"links": {"next": null}}
        })]));
        let vultr = Vultr::with_http(http.clone());
        vultr.validate().unwrap();
        let requests = http.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].0, "GET");
        assert!(requests[0].1.starts_with("/instances"));
    }

    #[test]
    fn filters_ipv4_and_sorts_prices() {
        let http = Arc::new(FakeHttp::new(vec![json!({
            "plans": [
                {"id":"vc2-1c-0.5gb-v6","type":"vc2","vcpu_count":1,"ram":512,"disk":10,"monthly_cost":2.5,"hourly_cost":0.003,"locations":["ewr"],"bandwidth":512},
                {"id":"vc2-1c-0.5gb","type":"vc2","vcpu_count":1,"ram":512,"disk":10,"monthly_cost":3.5,"hourly_cost":0.005,"locations":["ewr"],"bandwidth":512},
                {"id":"vc2-1c-1gb","type":"vc2","vcpu_count":1,"ram":1024,"disk":25,"monthly_cost":5.0,"hourly_cost":0.007,"locations":["sgp"],"bandwidth":1024}
            ],
            "meta": {"links": {"next": null}}
        })]));
        let vultr = Vultr::with_http(http.clone());
        let plans = vultr.plans().unwrap();
        assert_eq!(plans.len(), 3);
        assert!(!plans[0].supports_ipv4);
        assert!(plans[1].supports_ipv4);
        assert_eq!(plans[1].id, "vc2-1c-0.5gb");
        assert_eq!(plans[2].monthly_usd, 5.0);
        let requests = http.requests.lock().unwrap();
        assert_eq!(requests[0].0, "GET");
        assert!(requests[0].1.starts_with("/plans?type=all"));
    }

    #[test]
    fn create_sets_backups_disabled_and_never_modifies_existing_instances() {
        let http = Arc::new(FakeHttp::new(vec![
            json!({"ssh_keys": [], "meta": {"links": {"next": null}}}),
            json!({"ssh_key": {"id": "key-1", "name": "easynet-test", "ssh_key": "ssh-ed25519 AAAA test"}}),
            json!({"instance": {"id": "new-id", "label": "byoc", "hostname": "byoc", "region": "ewr", "plan": "vc2-1c-0.5gb", "status": "pending", "power_status": "running", "main_ip": "0.0.0.0", "os": "Ubuntu 26.04 LTS x64"}}),
        ]));
        let vultr = Vultr::with_http(http.clone());
        let key_id = vultr
            .ensure_ssh_key("easynet-test", "ssh-ed25519 AAAA test")
            .unwrap();
        assert_eq!(key_id, "key-1");
        let instance = vultr
            .create_instance(&CreateRequest {
                label: "byoc".into(),
                hostname: "byoc".into(),
                region: "ewr".into(),
                plan: "vc2-1c-0.5gb".into(),
                os_id: 2760,
                ssh_key_ids: vec![key_id],
                backups: false,
            })
            .unwrap();
        assert_eq!(instance.id, "new-id");
        let requests = http.requests.lock().unwrap();
        let post = requests
            .iter()
            .find(|(method, path, _)| method == "POST" && path == "/instances")
            .unwrap();
        let body = post.2.as_ref().unwrap();
        assert_eq!(body["backups"], "disabled");
        assert_eq!(body["sshkey_id"][0], "key-1");
        assert_eq!(body["os_id"], 2760);
    }

    #[test]
    fn billing_reads_account_pending_charges_and_history() {
        let http = Arc::new(FakeHttp::new(vec![
            json!({"account": {"balance": 12.34, "pending_charges": 0.56, "last_payment_date": "2026-11-01", "last_payment_amount": 5.0}}),
            json!({"pending_charges": [{"description": "vc2-1c-0.5gb", "product": "Cloud Compute", "start_date": "2026-12-01", "end_date": "2026-12-31", "units": 24, "unit_type": "hours", "unit_price": 0.005, "total": 0.12}]}),
            json!({"billing_history": [
                {"id": 1, "date": "2026-11-01", "type": "invoice", "description": "Invoice #1", "amount": 5.0, "balance": 12.34},
                {"id": 2, "date": "2026-12-01", "type": "payment", "description": "Payment", "amount": -5.0, "balance": 7.34}
            ], "meta": {"links": {"next": null}}}),
        ]));
        let vultr = Vultr::with_http(http.clone());
        let billing = vultr.billing().unwrap();
        assert_eq!(billing.provider, "vultr");
        assert_eq!(billing.account.balance, "12.34");
        assert_eq!(billing.account.pending_charges, "0.56");
        assert_eq!(billing.account.last_payment_amount, "5.0");
        assert_eq!(billing.pending.len(), 1);
        assert_eq!(billing.pending[0].description, "vc2-1c-0.5gb");
        assert_eq!(billing.pending[0].total, "0.12");
        assert_eq!(billing.history.len(), 2);
        assert_eq!(billing.history[0].id, 2);
        assert_eq!(billing.history[0].amount, "-5.0");
        let requests = http.requests.lock().unwrap();
        assert!(requests.iter().any(|r| r.1 == "/account"));
        assert!(
            requests
                .iter()
                .any(|r| r.1.starts_with("/billing/pending-charges"))
        );
        assert!(requests.iter().any(|r| r.1.starts_with("/billing/history")));
    }

    #[test]
    fn ensure_ssh_key_creates_unique_key_when_name_exists_with_other_content() {
        let http = Arc::new(FakeHttp::new(vec![
            json!({"ssh_keys": [{"id": "old-key", "name": "easynet-mobile", "ssh_key": "ssh-ed25519 AAAA old"}], "meta": {"links": {"next": null}}}),
            json!({"ssh_key": {"id": "new-key", "name": "easynet-mobile-new", "ssh_key": "ssh-ed25519 AAAA new"}}),
        ]));
        let vultr = Vultr::with_http(http.clone());
        let key_id = vultr
            .ensure_ssh_key("easynet-mobile", "ssh-ed25519 AAAA new")
            .unwrap();
        assert_eq!(key_id, "new-key");
        let requests = http.requests.lock().unwrap();
        let post = requests
            .iter()
            .find(|(method, path, _)| method == "POST" && path == "/ssh-keys")
            .unwrap();
        let body = post.2.as_ref().unwrap();
        let created_name = body["name"].as_str().unwrap();
        assert!(
            created_name.starts_with("easynet-mobile-"),
            "{created_name}"
        );
        assert_ne!(created_name, "easynet-mobile");
        assert_eq!(body["ssh_key"], "ssh-ed25519 AAAA new");
    }
}
