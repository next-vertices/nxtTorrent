//! Interface d'administration derrière un reverse proxy. Les en-têtes de transfert sont fournis par le client : ils
//! ne sont crus QUE s'ils arrivent d'un proxy déclaré de confiance par l'administrateur.
use axum::http::{header, HeaderMap};
use std::net::IpAddr;
use std::str::FromStr;

/// Adresse ou plage (`192.0.2.10`, `10.0.0.0/24`, `fd00::/64`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrustedProxy {
    net: IpAddr,
    prefix: u8,
}

fn bits(ip: IpAddr) -> (u128, u8) {
    match ip {
        IpAddr::V4(v) => (u128::from(u32::from(v)), 32),
        IpAddr::V6(v) => (u128::from(v), 128),
    }
}

impl TrustedProxy {
    pub fn contains(&self, ip: IpAddr) -> bool {
        // Écoute sur `[::]` : un proxy IPv4 apparaît sous la forme `::ffff:a.b.c.d`.
        let (a, width) = bits(ip.to_canonical());
        let (b, own) = bits(self.net);
        width == own
            && (a ^ b)
                .checked_shr(u32::from(width - self.prefix))
                .unwrap_or(0)
                == 0
    }
}

impl FromStr for TrustedProxy {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad =
            || format!("proxy de confiance invalide : « {s} » (adresse ou plage CIDR attendue)");
        let (addr, prefix) = match s.trim().split_once('/') {
            Some((a, p)) => (a, Some(p.parse::<u8>().map_err(|_| bad())?)),
            None => (s.trim(), None),
        };
        let net: IpAddr = addr.parse().map_err(|_| bad())?;
        let width = bits(net).1;
        let prefix = prefix.unwrap_or(width);
        // `/0` ferait confiance à n'importe qui : chacun choisirait son adresse.
        if prefix == 0 || prefix > width {
            return Err(bad());
        }
        Ok(Self { net, prefix })
    }
}

/// Adresse du visiteur. Hors proxy de confiance : celle de la connexion. Sinon `X-Forwarded-For` est lu de DROITE à
/// gauche (chaque proxy ajoute à la fin) jusqu'à la première adresse qui n'est pas un proxy de confiance ; ce que le
/// visiteur a écrit lui-même, plus à gauche, est ignoré.
pub fn client_ip(peer: IpAddr, headers: &HeaderMap, trusted: &[TrustedProxy]) -> IpAddr {
    let is_proxy = |ip: IpAddr| trusted.iter().any(|t| t.contains(ip));
    let mut client = peer.to_canonical();
    let chain: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .flat_map(|v| v.to_str().unwrap_or("?").split(','))
        .collect();
    for entry in chain.iter().rev() {
        if !is_proxy(client) {
            break;
        }
        let Ok(ip) = entry.trim().parse::<IpAddr>() else {
            break;
        };
        client = ip.to_canonical();
    }
    client
}

/// Requête faite directement depuis la machine : adresse de boucle locale, nom local demandé et aucune trace de proxy.
/// L'adresse seule ne suffit pas : un proxy installé sur la même machine se présente lui aussi en boucle locale.
pub fn is_direct_local(peer: IpAddr, headers: &HeaderMap) -> bool {
    const FORWARDED: [&str; 5] = [
        "forwarded",
        "x-forwarded-for",
        "x-forwarded-host",
        "x-forwarded-proto",
        "x-real-ip",
    ];
    peer.to_canonical().is_loopback()
        && !FORWARDED.iter().any(|h| headers.contains_key(*h))
        && headers
            .get(header::HOST)
            .and_then(|v| v.to_str().ok())
            .is_some_and(local_host)
}

fn local_host(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or("", |(n, _)| n),
        None => host.split_once(':').map_or(host, |(n, _)| n),
    };
    name.eq_ignore_ascii_case("localhost")
        || name.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.append(*k, HeaderValue::from_str(v).unwrap());
        }
        h
    }

    #[test]
    fn proxies_are_single_addresses_or_ranges() {
        let one: TrustedProxy = "192.0.2.10".parse().unwrap();
        assert!(one.contains(ip("192.0.2.10")) && one.contains(ip("::ffff:192.0.2.10")));
        assert!(!one.contains(ip("192.0.2.11")));
        let range: TrustedProxy = "10.1.0.0/16".parse().unwrap();
        assert!(range.contains(ip("10.1.200.3")) && !range.contains(ip("10.2.0.1")));
        let six: TrustedProxy = "fd00::/64".parse().unwrap();
        assert!(six.contains(ip("fd00::1")) && !six.contains(ip("fd00:0:0:1::1")));
        assert!(!six.contains(ip("10.1.0.1")));
        for bad in [
            "",
            "proxy",
            "10.0.0.0/0",
            "::/0",
            "10.0.0.0/33",
            "10.0.0.1/x",
        ] {
            assert!(bad.parse::<TrustedProxy>().is_err(), "{bad}");
        }
    }

    #[test]
    fn forwarded_for_is_believed_only_from_a_trusted_proxy() {
        let trusted = ["127.0.0.1".parse().unwrap(), "10.0.0.0/24".parse().unwrap()];
        let forged = headers(&[("x-forwarded-for", "203.0.113.7")]);
        // Visiteur direct : son en-tête est ignoré.
        assert_eq!(
            client_ip(ip("198.51.100.1"), &forged, &trusted),
            ip("198.51.100.1")
        );
        assert_eq!(client_ip(ip("127.0.0.1"), &forged, &[]), ip("127.0.0.1"));
        // Le visiteur écrit une fausse adresse, le proxy ajoute la vraie à la fin.
        let chain = headers(&[("x-forwarded-for", "1.1.1.1, 203.0.113.7, 10.0.0.5")]);
        assert_eq!(
            client_ip(ip("127.0.0.1"), &chain, &trusted),
            ip("203.0.113.7")
        );
        // Sur plusieurs en-têtes aussi.
        let split = headers(&[
            ("x-forwarded-for", "1.1.1.1"),
            ("x-forwarded-for", "203.0.113.7"),
        ]);
        assert_eq!(
            client_ip(ip("127.0.0.1"), &split, &trusted),
            ip("203.0.113.7")
        );
        // En-tête absent ou illisible : adresse du proxy.
        assert_eq!(
            client_ip(ip("127.0.0.1"), &HeaderMap::new(), &trusted),
            ip("127.0.0.1")
        );
        let junk = headers(&[("x-forwarded-for", "203.0.113.7, n'importe quoi")]);
        assert_eq!(client_ip(ip("127.0.0.1"), &junk, &trusted), ip("127.0.0.1"));
    }

    #[test]
    fn a_local_proxy_is_not_a_local_visitor() {
        let local = ip("127.0.0.1");
        for host in [
            "localhost:7080",
            "127.0.0.1:7080",
            "[::1]:7080",
            "localhost",
        ] {
            assert!(
                is_direct_local(local, &headers(&[("host", host)])),
                "{host}"
            );
        }
        assert!(!is_direct_local(local, &HeaderMap::new()));
        for host in ["nxt.example.org", "10.0.0.8:7080", "localhost.example.org"] {
            assert!(
                !is_direct_local(local, &headers(&[("host", host)])),
                "{host}"
            );
        }
        let proxied = headers(&[("host", "localhost"), ("x-real-ip", "203.0.113.7")]);
        assert!(!is_direct_local(local, &proxied));
        assert!(!is_direct_local(
            ip("203.0.113.7"),
            &headers(&[("host", "localhost")])
        ));
    }
}
