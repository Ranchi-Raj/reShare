use serde::Serialize;
use std::{io, net::Ipv4Addr};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Adapter {
    pub(super) address: Ipv4Addr,
    pub(super) name: String,
    wifi: bool,
}

#[cfg(windows)]
pub(super) fn adapters() -> io::Result<Vec<Adapter>> {
    use std::{mem::size_of, ptr};
    use windows_sys::Win32::{
        NetworkManagement::{
            IpHelper::{
                GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
                GetAdaptersAddresses, IF_TYPE_IEEE80211, IP_ADAPTER_ADDRESSES_LH,
            },
            Ndis::IfOperStatusUp,
        },
        Networking::WinSock::{AF_INET, SOCKADDR_IN},
    };

    let mut size = 15_000;
    for _ in 0..3 {
        let mut buffer = vec![0u64; (size as usize).div_ceil(size_of::<u64>())];
        let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // The Windows API stores aligned structures and their strings in the same buffer.
        let result = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_INET),
                GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_SKIP_MULTICAST,
                ptr::null(),
                first,
                &mut size,
            )
        };
        if result == 111 {
            continue;
        }
        if result == 232 {
            return Ok(Vec::new());
        }
        if result != 0 {
            return Err(io::Error::from_raw_os_error(result as i32));
        }
        let mut found = Vec::new();
        let mut current = first;
        // Adapter and address pointers remain valid until the backing buffer is dropped.
        unsafe {
            while let Some(adapter) = current.as_ref() {
                current = adapter.Next;
                if adapter.OperStatus != IfOperStatusUp {
                    continue;
                }
                let name = if adapter.FriendlyName.is_null() {
                    "Network adapter".to_owned()
                } else {
                    let length = (0..)
                        .take_while(|offset| *adapter.FriendlyName.add(*offset) != 0)
                        .count();
                    String::from_utf16_lossy(std::slice::from_raw_parts(
                        adapter.FriendlyName,
                        length,
                    ))
                };
                let mut unicast = adapter.FirstUnicastAddress;
                while let Some(item) = unicast.as_ref() {
                    unicast = item.Next;
                    let socket = item.Address.lpSockaddr;
                    if socket.is_null()
                        || item.Address.iSockaddrLength < size_of::<SOCKADDR_IN>() as i32
                        || (*socket).sa_family != AF_INET
                    {
                        continue;
                    }
                    let address = Ipv4Addr::from(
                        (*socket.cast::<SOCKADDR_IN>())
                            .sin_addr
                            .S_un
                            .S_addr
                            .to_ne_bytes(),
                    );
                    if !address.is_loopback()
                        && !address.is_unspecified()
                        && !address.is_link_local()
                        && !found.iter().any(|item: &Adapter| item.address == address)
                    {
                        found.push(Adapter {
                            address,
                            name: name.clone(),
                            wifi: adapter.IfType == IF_TYPE_IEEE80211,
                        });
                    }
                }
            }
        }
        found.sort_by_key(|adapter| {
            (
                !adapter.wifi,
                !adapter.address.is_private(),
                adapter.name.clone(),
            )
        });
        return Ok(found);
    }
    Err(io::Error::other(
        "The list of network adapters kept changing. Try again.",
    ))
}

#[cfg(not(windows))]
pub(super) fn adapters() -> io::Result<Vec<Adapter>> {
    use std::net::{IpAddr, UdpSocket};
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    if socket.connect("192.0.2.1:80").is_ok() {
        if let IpAddr::V4(address) = socket.local_addr()?.ip() {
            return Ok(vec![Adapter {
                address,
                name: "Local network".to_owned(),
                wifi: false,
            }]);
        }
    }
    Ok(Vec::new())
}
