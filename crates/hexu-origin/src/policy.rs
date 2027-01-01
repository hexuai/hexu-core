/// Transport policy for an already parsed, host-bearing origin.
pub fn permits_transport(https: bool, http: bool, loopback: bool, zero_port: bool) -> bool {
    !zero_port && (https || (http && loopback))
}
