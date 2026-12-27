// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding other players on the local network (mDNS).
//!
//! The ready-made `iroh-mdns-address-lookup` only asks on the network that leads to the internet. Then two computers with
//! nothing but a cable between them do not find each other, and neither do two on the same Wi-Fi if one of them uses a VPN.
//! This one asks on every network that the computer is connected to. Both understand each other.
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use data_encoding::BASE32_NOPAD;
use iroh::address_lookup::{AddressLookup, EndpointData, EndpointInfo, Error, Item};
use n0_future::{boxed::BoxStream, stream};
use swarm_discovery::{Discoverer, DropGuard, Peer};
use tokio::{runtime::Handle, sync::mpsc};

use crate::PeerId;

/// The sign that a player shows to everybody.
const SIGN: &str = "user-data";
/// More players than this on one network are not listed, so that nobody can fill our memory.
const MOST: usize = 500;

/// Somebody with the sign they show, or without one if they have gone.
pub type Sighting = (PeerId, Option<String>);
type Seen = Arc<Mutex<BTreeMap<PeerId, EndpointInfo>>>;

pub struct Neighbourhood {
    radio: DropGuard,
    /// Our own addresses, one for each network that we ask on.
    networks: Mutex<BTreeSet<Ipv4Addr>>,
    seen: Seen,
}

impl fmt::Debug for Neighbourhood {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Neighbourhood").field("networks", &self.networks).finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Neighbourhood {
    pub fn new(service: &str, me: PeerId) -> Option<(Self, mpsc::UnboundedReceiver<Sighting>)> {
        let (tell, sightings) = mpsc::unbounded_channel();
        let seen = Seen::default();
        let known = seen.clone();
        let name = BASE32_NOPAD.encode(me.as_bytes()).to_ascii_lowercase();
        let radio = Discoverer::new_interactive(service.to_owned(), name)
            .with_callback(move |name, peer| {
                if let Some(news) = notice(&mut lock(&known), me, name, peer) {
                    let _ = tell.send(news);
                }
            })
            .spawn(&Handle::current())
            .ok()?;
        Some((Self { radio, networks: Mutex::default(), seen }, sightings))
    }
}

/// Remembers what somebody says about themselves. Returns only news.
fn notice(seen: &mut BTreeMap<PeerId, EndpointInfo>, me: PeerId, name: &str, peer: &Peer) -> Option<Sighting> {
    let id: PeerId = name.parse().ok().filter(|id| *id != me)?;
    if peer.is_expiry() {
        return seen.remove(&id).map(|_| (id, None));
    }
    let addresses: BTreeSet<_> = peer.addrs().iter().map(|&(ip, port)| SocketAddr::new(ip, port)).collect();
    let sign = peer.txt_attribute(SIGN).flatten().unwrap_or_default().to_owned();
    let mut data = EndpointData::from(addresses);
    data.set_user_data(sign.parse().ok());
    let info = EndpointInfo::from_parts(id, data);
    let news = seen.get(&id) != Some(&info) && (seen.len() < MOST || seen.contains_key(&id));
    news.then(|| {
        seen.insert(id, info);
        (id, Some(sign))
    })
}

impl AddressLookup for Neighbourhood {
    /// iroh calls this whenever our addresses or our sign have changed, for example after joining another Wi-Fi.
    fn publish(&self, data: &EndpointData) {
        let mut ports: BTreeMap<u16, Vec<IpAddr>> = BTreeMap::new();
        for a in data.ip_addrs() {
            ports.entry(a.port()).or_default().push(a.ip());
        }
        let v4 = |ip: &IpAddr| if let IpAddr::V4(ip) = ip { Some(*ip) } else { None };
        let now: BTreeSet<_> = ports.values().flatten().filter_map(v4).collect();
        let mut old = lock(&self.networks);
        old.difference(&now).for_each(|&ip| self.radio.remove_interface_v4(ip));
        now.difference(&old).for_each(|&ip| self.radio.add_interface_v4(ip));
        *old = now;
        self.radio.remove_all();
        for (port, ips) in ports {
            self.radio.add(port, ips);
        }
        let sign = data.user_data().map(ToString::to_string);
        // Signs are never too long, because the name in them is not.
        let _ = self.radio.set_txt_attribute(SIGN.into(), sign);
    }

    fn resolve(&self, peer: PeerId) -> Option<BoxStream<Result<Item, Error>>> {
        let info = lock(&self.seen).get(&peer)?.clone();
        Some(Box::pin(stream::once(Ok(Item::new(info, "neighbourhood", None)))))
    }
}
