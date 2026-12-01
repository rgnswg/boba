//! Minimal, safe wrapper over system `libenet` (ENet 1.3.x).

use std::ffi::{CString, c_char, c_int, c_void};
use std::ptr;
use std::sync::Once;

pub const ENET_HOST_ANY: u32 = 0;
pub const ENET_PACKET_FLAG_RELIABLE: u32 = 1 << 0;
pub const ENET_PACKET_FLAG_UNSEQUENCED: u32 = 1 << 1;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ENetAddress {
    pub host: u32,
    pub port: u16,
}

#[repr(C)]
pub struct ENetHost {
    _opaque: [u8; 0],
}

#[repr(C)]
pub struct ENetPeer {
    _opaque: [u8; 0],
}

#[repr(C)]
pub struct ENetPacket {
    pub reference_count: usize,
    pub flags: u32,
    pub data: *mut u8,
    pub data_length: usize,
    pub free_callback: Option<unsafe extern "C" fn(*mut ENetPacket)>,
    pub user_data: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ENetEventType {
    None = 0,
    Connect = 1,
    Disconnect = 2,
    Receive = 3,
}

#[repr(C)]
pub struct ENetEvent {
    pub kind: ENetEventType,
    pub peer: *mut ENetPeer,
    pub channel_id: u8,
    pub data: u32,
    pub packet: *mut ENetPacket,
}

unsafe extern "C" {
    fn enet_initialize() -> c_int;
    fn enet_address_set_host(address: *mut ENetAddress, host_name: *const c_char) -> c_int;
    fn enet_host_create(
        address: *const ENetAddress,
        peer_count: usize,
        channel_limit: usize,
        incoming_bandwidth: u32,
        outgoing_bandwidth: u32,
    ) -> *mut ENetHost;
    fn enet_host_destroy(host: *mut ENetHost);
    fn enet_host_connect(
        host: *mut ENetHost,
        address: *const ENetAddress,
        channel_count: usize,
        data: u32,
    ) -> *mut ENetPeer;
    fn enet_host_service(host: *mut ENetHost, event: *mut ENetEvent, timeout_ms: u32) -> c_int;
    fn enet_host_flush(host: *mut ENetHost);
    fn enet_packet_create(data: *const c_void, data_length: usize, flags: u32) -> *mut ENetPacket;
    fn enet_packet_destroy(packet: *mut ENetPacket);
    fn enet_peer_send(peer: *mut ENetPeer, channel_id: u8, packet: *mut ENetPacket) -> c_int;
    fn enet_peer_disconnect(peer: *mut ENetPeer, data: u32);
}

static INIT_ONCE: Once = Once::new();

fn ensure_init() -> Result<(), String> {
    let mut rc = 0;
    INIT_ONCE.call_once(|| {
        rc = unsafe { enet_initialize() };
    });
    if rc != 0 {
        Err("enet_initialize failed".to_string())
    } else {
        Ok(())
    }
}

/// Opaque peer handle (valid only while peer remains connected in its Host).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PeerHandle(*mut ENetPeer);

pub enum NetEvent {
    Connect {
        peer: PeerHandle,
    },
    Disconnect {
        peer: PeerHandle,
    },
    Receive {
        peer: PeerHandle,
        channel: u8,
        data: Vec<u8>,
    },
}

/// Zero-copy borrowed network event delivered via `NetHost::poll_with` (no `Vec<u8>` alloc per packet!).
pub enum NetEventRef<'a> {
    Connect {
        peer: PeerHandle,
    },
    Disconnect {
        peer: PeerHandle,
    },
    Receive {
        peer: PeerHandle,
        channel: u8,
        data: &'a [u8],
    },
}

pub struct NetHost {
    raw: *mut ENetHost,
}

// Safety: NetHost owns its underlying ENetHost exclusively and is never shared concurrently across threads.
unsafe impl Send for NetHost {}

impl NetHost {
    pub fn bind_server(port: u16, max_peers: usize, channels: usize) -> Result<Self, String> {
        ensure_init()?;
        let addr = ENetAddress {
            host: ENET_HOST_ANY,
            port,
        };
        let raw = unsafe { enet_host_create(&addr, max_peers, channels, 0, 0) };
        if raw.is_null() {
            return Err(format!("Failed to bind ENet server on UDP port {port}"));
        }
        Ok(Self { raw })
    }

    pub fn new_client(channels: usize) -> Result<Self, String> {
        ensure_init()?;
        let raw = unsafe { enet_host_create(ptr::null(), 1, channels, 0, 0) };
        if raw.is_null() {
            return Err("Failed to create ENet client host".to_string());
        }
        Ok(Self { raw })
    }

    pub fn connect(&mut self, host: &str, port: u16, channels: usize) -> Result<PeerHandle, String> {
        let c_host = CString::new(host).map_err(|_| "invalid host string".to_string())?;
        let mut addr = ENetAddress { host: 0, port };
        let rc = unsafe { enet_address_set_host(&mut addr, c_host.as_ptr()) };
        if rc != 0 {
            return Err(format!("Failed to resolve host '{host}'"));
        }
        let peer = unsafe { enet_host_connect(self.raw, &addr, channels, 0) };
        if peer.is_null() {
            return Err("enet_host_connect returned null".to_string());
        }
        Ok(PeerHandle(peer))
    }

    /// Zero-copy packet poll: borrows ENet's packet buffer directly into `on_event`
    /// and destroys the packet immediately after (0 heap allocations per incoming UDP datagram).
    /// Returns `true` if an event was delivered.
    pub fn poll_with<F: FnMut(NetEventRef<'_>)>(&mut self, timeout_ms: u32, mut on_event: F) -> bool {
        let mut ev = ENetEvent {
            kind: ENetEventType::None,
            peer: ptr::null_mut(),
            channel_id: 0,
            data: 0,
            packet: ptr::null_mut(),
        };
        let rc = unsafe { enet_host_service(self.raw, &mut ev, timeout_ms) };
        if rc <= 0 {
            return false;
        }
        match ev.kind {
            ENetEventType::Connect => {
                on_event(NetEventRef::Connect {
                    peer: PeerHandle(ev.peer),
                });
                true
            }
            ENetEventType::Disconnect => {
                on_event(NetEventRef::Disconnect {
                    peer: PeerHandle(ev.peer),
                });
                true
            }
            ENetEventType::Receive => {
                if !ev.packet.is_null() {
                    unsafe {
                        let pkt = &*ev.packet;
                        let slice = std::slice::from_raw_parts(pkt.data, pkt.data_length);
                        on_event(NetEventRef::Receive {
                            peer: PeerHandle(ev.peer),
                            channel: ev.channel_id,
                            data: slice,
                        });
                        enet_packet_destroy(ev.packet);
                    }
                } else {
                    on_event(NetEventRef::Receive {
                        peer: PeerHandle(ev.peer),
                        channel: ev.channel_id,
                        data: &[],
                    });
                }
                true
            }
            ENetEventType::None => false,
        }
    }

    pub fn poll(&mut self, timeout_ms: u32) -> Option<NetEvent> {
        let mut ev = ENetEvent {
            kind: ENetEventType::None,
            peer: ptr::null_mut(),
            channel_id: 0,
            data: 0,
            packet: ptr::null_mut(),
        };
        let rc = unsafe { enet_host_service(self.raw, &mut ev, timeout_ms) };
        if rc <= 0 {
            return None;
        }
        match ev.kind {
            ENetEventType::Connect => Some(NetEvent::Connect {
                peer: PeerHandle(ev.peer),
            }),
            ENetEventType::Disconnect => Some(NetEvent::Disconnect {
                peer: PeerHandle(ev.peer),
            }),
            ENetEventType::Receive => {
                let bytes = if !ev.packet.is_null() {
                    unsafe {
                        let pkt = &*ev.packet;
                        let slice = std::slice::from_raw_parts(pkt.data, pkt.data_length);
                        let owned = slice.to_vec();
                        enet_packet_destroy(ev.packet);
                        owned
                    }
                } else {
                    Vec::new()
                };
                Some(NetEvent::Receive {
                    peer: PeerHandle(ev.peer),
                    channel: ev.channel_id,
                    data: bytes,
                })
            }
            ENetEventType::None => None,
        }
    }

    pub fn send_reliable(&mut self, peer: PeerHandle, channel: u8, payload: &[u8]) -> bool {
        self.send_raw(peer, channel, payload, ENET_PACKET_FLAG_RELIABLE)
    }

    /// Unreliable but sequenced: ENet drops stale out-of-order snapshots automatically.
    pub fn send_unreliable_sequenced(
        &mut self,
        peer: PeerHandle,
        channel: u8,
        payload: &[u8],
    ) -> bool {
        self.send_raw(peer, channel, payload, 0)
    }

    fn send_raw(&mut self, peer: PeerHandle, channel: u8, payload: &[u8], flags: u32) -> bool {
        let pkt = unsafe {
            enet_packet_create(payload.as_ptr() as *const c_void, payload.len(), flags)
        };
        if pkt.is_null() {
            return false;
        }
        let rc = unsafe { enet_peer_send(peer.0, channel, pkt) };
        if rc != 0 {
            unsafe { enet_packet_destroy(pkt) };
            return false;
        }
        true
    }

    pub fn disconnect(&mut self, peer: PeerHandle) {
        unsafe { enet_peer_disconnect(peer.0, 0) };
    }

    pub fn flush(&mut self) {
        unsafe { enet_host_flush(self.raw) };
    }
}

impl Drop for NetHost {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe { enet_host_destroy(self.raw) };
            self.raw = ptr::null_mut();
        }
    }
}
