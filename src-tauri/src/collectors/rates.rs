use crate::core::{Metric, MetricStatus, Network};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::time::Instant;

pub(super) fn counter_rate(previous: u64, current: u64, seconds: f64) -> Option<f64> {
    if seconds <= 0.0 || !seconds.is_finite() {
        return None;
    }
    let rate = current.checked_sub(previous)? as f64 / seconds;
    rate.is_finite().then_some(rate)
}

#[derive(Default)]
pub(crate) struct NetworkSampler {
    previous: Option<(Instant, InterfaceCounters)>,
}

pub(crate) type InterfaceCounters = BTreeMap<(OsString, Option<[u8; 6]>), (u64, u64)>;

impl NetworkSampler {
    pub(crate) fn update(&mut self, current: Metric<InterfaceCounters>) -> Metric<Vec<Network>> {
        const MAX_INTERFACES: usize = 4096;
        let Some(current_counters) = current.value else {
            self.previous = None;
            return Metric {
                status: current.status,
                value: None,
                reason: current.reason,
            };
        };
        if current_counters.len() > MAX_INTERFACES {
            self.previous = None;
            return Metric::missing(
                MetricStatus::Unavailable,
                "Network interfaces exceeded the sampling limit",
            );
        }
        let now = Instant::now();
        let rows = self.rows(now, &current_counters);
        self.previous = Some((now, current_counters));
        Metric::ok(rows)
    }

    fn rows(&self, now: Instant, current: &InterfaceCounters) -> Vec<Network> {
        current
            .iter()
            .map(|(identity, &(received_bytes, transmitted_bytes))| {
                let (receive_bytes_per_second, transmit_bytes_per_second) = self
                    .previous
                    .as_ref()
                    .and_then(|(sampled_at, previous)| {
                        let elapsed = now.checked_duration_since(*sampled_at)?.as_secs_f64();
                        let &(previous_received, previous_transmitted) = previous.get(identity)?;
                        Some((
                            counter_rate(previous_received, received_bytes, elapsed),
                            counter_rate(previous_transmitted, transmitted_bytes, elapsed),
                        ))
                    })
                    .unwrap_or((None, None));
                Network {
                    name: identity.0.to_string_lossy().into_owned(),
                    received_bytes,
                    transmitted_bytes,
                    receive_bytes_per_second,
                    transmit_bytes_per_second,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn rates_reject_resets_and_bad_elapsed_time() {
        assert_eq!(counter_rate(100, 700, 2.0), Some(300.0));
        assert_eq!(counter_rate(100, 100, 2.0), Some(0.0));
        assert_eq!(counter_rate(100, 99, 2.0), None);
        for seconds in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(counter_rate(1, 2, seconds), None);
        }
    }

    #[test]
    fn network_rates_require_a_previous_sample_for_the_same_interface() {
        let now = Instant::now();
        let identity = ("Ethernet".into(), Some([1; 6]));
        let counters = InterfaceCounters::from([(identity, (100, 200))]);
        let mut sampler = NetworkSampler::default();
        assert_eq!(
            sampler.rows(now, &counters)[0].receive_bytes_per_second,
            None
        );
        sampler.previous = Some((now, counters));

        let counters = InterfaceCounters::from([
            (("Ethernet".into(), Some([1; 6])), (90, 260)),
            (("Ethernet 2".into(), Some([2; 6])), (400, 500)),
        ]);
        let rows = sampler.rows(now + Duration::from_secs(2), &counters);
        assert_eq!(rows[0].receive_bytes_per_second, None);
        assert_eq!(rows[0].transmit_bytes_per_second, Some(30.0));
        assert_eq!(rows[1].receive_bytes_per_second, None);
    }

    #[test]
    fn unavailable_network_sample_discards_previous_counter_baseline() {
        let mut sampler = NetworkSampler::default();
        let counters = InterfaceCounters::from([(("Ethernet".into(), None), (100, 200))]);
        sampler.update(Metric::ok(counters.clone()));
        let unavailable = sampler.update(Metric::missing(MetricStatus::Unavailable, "Unavailable"));
        assert_eq!(unavailable.status, MetricStatus::Unavailable);
        assert!(unavailable.value.is_none());
        let recovered = sampler.update(Metric::ok(counters)).value.unwrap();
        assert_eq!(recovered[0].receive_bytes_per_second, None);
    }
}
