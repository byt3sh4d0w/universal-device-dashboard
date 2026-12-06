use crate::history::{MetricKey, Observation, ObservationState};
use serde::Serialize;

const MAX_SAMPLE_GAP_MS: i64 = 20_000;
const COOLDOWN_MS: i64 = 180_000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub metric: MetricKey,
    pub title: &'static str,
    pub component: &'static str,
    pub started_at_ms: i64,
    pub confirmed_at_ms: i64,
    pub peak: f64,
    pub sample_count: usize,
    pub severity: &'static str,
    pub contributing_factors: &'static str,
    pub limitation: &'static str,
    pub recommendation: &'static str,
}

pub(crate) struct Rule {
    pub metric: MetricKey,
    enter: f64,
    hold: f64,
    duration_ms: i64,
    title: &'static str,
    component: &'static str,
    factors: &'static str,
    limitation: &'static str,
    recommendation: &'static str,
}

pub(crate) const RULES: [Rule; 4] = [
    Rule {
        metric: MetricKey::CpuPercent,
        enter: 90.0,
        hold: 85.0,
        duration_ms: 120_000,
        title: "Sustained high CPU utilization",
        component: "CPU",
        factors: "Foreground workloads or background activity can keep the processor busy.",
        limitation: "Aggregate utilization cannot identify the process or establish a fault.",
        recommendation: "Compare the incident with expected workloads and inspect CPU use in Processes.",
    },
    Rule {
        metric: MetricKey::MemoryUsedPercent,
        enter: 95.0,
        hold: 92.0,
        duration_ms: 180_000,
        title: "Sustained high memory use",
        component: "Physical memory",
        factors: "Large applications or concurrent workloads can raise physical memory use.",
        limitation: "Memory occupancy alone cannot establish paging, contention, or a leak.",
        recommendation: "Review the memory used by running applications and compare it with the usual workload.",
    },
    Rule {
        metric: MetricKey::StorageHighestUsedPercent,
        enter: 95.0,
        hold: 93.0,
        duration_ms: 60_000,
        title: "Low available space on a monitored volume",
        component: "Storage",
        factors: "Stored files, installed applications, or reserved filesystem space can reduce available capacity.",
        limitation: "The aggregate series may reflect different volumes over time.",
        recommendation: "Open Storage to identify the volume and review large files before removing anything.",
    },
    Rule {
        metric: MetricKey::GpuTemperatureCelsius,
        enter: 90.0,
        hold: 87.0,
        duration_ms: 120_000,
        title: "Sustained high reported GPU temperature",
        component: "GPU",
        factors: "Graphics workloads or limited cooling can raise GPU temperature.",
        limitation: "Sensor coverage and manufacturer limits vary. Temperature alone cannot establish throttling.",
        recommendation: "Check airflow, reduce the graphics workload, and compare with the device manufacturer's limits.",
    },
];

pub(crate) fn assess(rule: &Rule, observations: &[Observation]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut start = None;
    let mut previous = None;
    let mut peak = f64::NEG_INFINITY;
    let mut count = 0;
    let mut reported = false;
    let mut cooldown_until = 0;
    for point in observations
        .iter()
        .filter(|point| point.metric == rule.metric)
    {
        let time = point.timestamp_ms;
        let value = match point.state {
            ObservationState::Available(value) if value.is_finite() => Some(value),
            _ => None,
        };
        if previous.is_some_and(|last| time <= last || time - last > MAX_SAMPLE_GAP_MS)
            || value.is_none_or(|value| value < rule.hold)
        {
            start = None;
            count = 0;
            peak = f64::NEG_INFINITY;
            if reported {
                cooldown_until = time.saturating_add(COOLDOWN_MS);
            }
            reported = false;
        }
        previous = Some(time);
        let Some(value) = value else { continue };
        if start.is_none() && value >= rule.enter && time >= cooldown_until {
            start = Some(time);
        }
        let Some(started_at_ms) = start else { continue };
        peak = peak.max(value);
        count += 1;
        if !reported && time - started_at_ms >= rule.duration_ms {
            findings.push(Finding {
                metric: rule.metric,
                title: rule.title,
                component: rule.component,
                started_at_ms,
                confirmed_at_ms: time,
                peak,
                sample_count: count,
                severity: "warning",
                contributing_factors: rule.factors,
                limitation: rule.limitation,
                recommendation: rule.recommendation,
            });
            reported = true;
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu(index: i64, state: ObservationState) -> Observation {
        Observation {
            timestamp_ms: index * 10_000,
            metric: MetricKey::CpuPercent,
            state,
        }
    }

    #[test]
    fn ignores_spikes_and_gaps_and_reports_continuous_evidence_once() {
        use ObservationState::{Available, Gap};
        let mut samples = vec![
            cpu(0, Available(99.0)),
            cpu(1, Available(0.0)),
            cpu(2, Available(95.0)),
            cpu(3, Gap),
        ];
        samples.extend(
            (4..24).map(|index| cpu(index, Available(if index == 4 { 92.0 } else { 88.0 }))),
        );
        let findings = assess(&RULES[0], &samples);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].started_at_ms, 40_000);
        assert_eq!(findings[0].confirmed_at_ms, 160_000);
        assert_eq!(findings[0].sample_count, 13);
    }
}
