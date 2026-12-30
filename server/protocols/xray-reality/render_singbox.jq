# EasyNet Xray+Reality sing-box outbound renderer
# Usage: jq -c -f render_singbox.jq <metadata.json>
#
# XHTTP is an Xray-core-only transport; sing-box's vless outbound cannot speak
# it. The Xray inbound (deploy.sh write_xray_config_template) listens on exactly
# ONE transport — `xhttp` OR `tcp` — so an XHTTP server never accepts a raw-TCP
# VLESS dial. Downgrading such a node to `network: "tcp"` would produce an
# outbound that can never connect (earlier releases did exactly that, and also
# leaked an `xmux` key that sing-box's strict decoder rejects as unknown).
#
# Therefore an XHTTP node renders nothing and is omitted from the sing-box
# subscription (including the `Proxy` selector and `Auto` urltest);
# generate_subscription.sh logs a warning when that happens. XHTTP nodes stay
# available via the URI and Clash/Mihomo subscriptions.
.client.clash as $c
| ($c.name // .module) as $tag
| if ($c.network // "tcp") == "xhttp" then
    empty
  else
    {
        type: "vless",
        tag: $tag,
        server: $c.server,
        server_port: $c.port,
        uuid: $c.uuid,
        flow: ($c.flow // ""),
        # sing-box network is the allowed network list, not the transport.
        # Include UDP so VLESS/Reality can carry DNS and other UDP traffic.
        network: ["tcp", "udp"],
        tls: {
            enabled: true,
            server_name: $c.servername,
            utls: { enabled: true, fingerprint: ($c["client-fingerprint"] // "chrome") },
            reality: { enabled: true, public_key: $c["reality-opts"]["public-key"], short_id: $c["reality-opts"]["short-id"] }
        }
    }
    | walk(if type == "object" then with_entries(select(.value != null and .value != "")) else . end)
  end
