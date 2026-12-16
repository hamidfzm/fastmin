pub mod gen;
pub mod pattern;
pub mod search;
pub mod spec;
#[cfg(test)]
pub mod tests;
pub mod whitespace;

// std's SipHash is slow for the short keys of the static tag and attribute
// tables. Their keys are fixed at build time, so hash flooding does not apply.
#[derive(Default)]
pub struct Fx(u64);

impl std::hash::Hasher for Fx {
  fn finish(&self) -> u64 {
    self.0
  }

  fn write(&mut self, bytes: &[u8]) {
    // Table keys are at most 26 bytes, and the map still compares whole
    // keys; hashing all of a long input name made lookups cost its length.
    for &b in bytes.iter().take(32) {
      self.write_u8(b);
    }
  }

  fn write_u8(&mut self, b: u8) {
    self.write_usize(b as usize);
  }

  fn write_usize(&mut self, n: usize) {
    self.0 = (self.0.rotate_left(5) ^ n as u64).wrapping_mul(0x517cc1b727220a95);
  }
}

pub type HashMap<K, V> = std::collections::HashMap<K, V, std::hash::BuildHasherDefault<Fx>>;
pub type HashSet<K> = std::collections::HashSet<K, std::hash::BuildHasherDefault<Fx>>;
