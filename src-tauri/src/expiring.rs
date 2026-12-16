pub struct Expiring<T> {
    at: Option<std::time::Instant>,
    value: Option<T>,
}

impl<T> Default for Expiring<T> {
    fn default() -> Self {
        Expiring { at: None, value: None }
    }
}

impl<T> Expiring<T> {
    pub fn get(&mut self, now: std::time::Instant, ttl: std::time::Duration, make: impl FnOnce() -> T) -> &T {
        if self.at.is_none_or(|at| now.duration_since(at) >= ttl) {
            self.value = Some(make());
            self.at = Some(now);
        }
        self.value.as_ref().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn a_recent_value_is_reused_until_it_goes_stale() {
        let t0 = std::time::Instant::now();
        let ms = |n| t0 + std::time::Duration::from_millis(n);
        let mut made = 0;
        let mut cache = Expiring::default();
        let mut get = |at| *cache.get(at, std::time::Duration::from_millis(1000), || { made += 1; made });
        assert_eq!(get(ms(0)), 1);
        assert_eq!(get(ms(400)), 1);
        assert_eq!(get(ms(999)), 1);
        assert_eq!(get(ms(1000)), 2);
        assert_eq!(get(ms(1500)), 2);
        assert_eq!(*cache.get(ms(1500), std::time::Duration::ZERO, || 9), 9, "age zero always reads fresh");
    }

}
