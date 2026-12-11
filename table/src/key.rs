//! Fresh random keys: request keys and seat credentials.

use std::io::Read;

/// `bytes` random bytes from the system, in hex.
pub fn fresh(bytes: usize) -> String {
    let mut random = vec![0u8; bytes];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut random))
        .expect("The system gives random bytes");
    random.iter().map(|byte| format!("{byte:02x}")).collect()
}
