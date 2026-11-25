// Whether another LocalSend already holds the announcement port, which decides if a scan can run at all.
use super::host_port_free;

// Another LocalSend holds the port for its announcements, so discovery can say so without spawning a CLI that could only refuse.
#[test]
fn a_bound_port_reads_as_taken() {
    let tcp = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("an ephemeral port");
    let port = tcp.local_addr().expect("its address").port();
    assert!(!host_port_free(port), "a bound TCP port read as free");
    drop(tcp);
    let udp = std::net::UdpSocket::bind(("127.0.0.1", 0)).expect("an ephemeral datagram port");
    let port = udp.local_addr().expect("its address").port();
    assert!(!host_port_free(port), "a bound UDP port read as free");
}

// The port number is the OS's to hand out to anyone: another process, or another test in this same
// binary, can take a number the instant this one lets it go, and something already listening in UDP
// on a freshly released TCP number reads as a held port. So the property is checked across fresh
// numbers rather than pinned to one, which keeps the assertion honest without making it a coin toss.
#[test]
fn a_released_port_reads_as_free() {
    let reads_free = (0..8).any(|_| {
        let port = {
            let probe = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("an ephemeral port");
            probe.local_addr().expect("its address").port()
        };
        host_port_free(port)
    });
    assert!(
        reads_free,
        "a port the OS had just released never once read as free"
    );
}
