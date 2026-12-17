//! Per-sensor rolling history (for graphs) and session statistics (for Summary mode).

use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug, Default)]
pub struct SensorHistory {
    pub samples: VecDeque<f32>,
    pub min: f64,
    pub max: f64,
    sum: f64,
    pub count: u64,
}

impl SensorHistory {
    pub fn average(&self) -> Option<f64> {
        (self.count > 0).then(|| self.sum / self.count as f64)
    }

    fn push(&mut self, value: f64, capacity: usize) {
        if self.count == 0 {
            self.min = value;
            self.max = value;
        } else {
            self.min = self.min.min(value);
            self.max = self.max.max(value);
        }
        self.sum += value;
        self.count += 1;
        self.samples.push_back(value as f32);
        while self.samples.len() > capacity {
            self.samples.pop_front();
        }
    }
}

#[derive(Debug, Default)]
pub struct HistoryStore {
    sensors: HashMap<String, SensorHistory>,
    capacity: usize,
}

impl HistoryStore {
    pub fn new(capacity: usize) -> Self {
        Self {
            sensors: HashMap::new(),
            capacity: capacity.max(2),
        }
    }

    pub fn set_capacity(&mut self, capacity: usize) {
        self.capacity = capacity.max(2);
        for history in self.sensors.values_mut() {
            while history.samples.len() > self.capacity {
                history.samples.pop_front();
            }
        }
    }

    pub fn record(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        let capacity = self.capacity;
        match self.sensors.get_mut(id) {
            Some(history) => history.push(value, capacity),
            None => {
                let mut history = SensorHistory::default();
                history.push(value, capacity);
                self.sensors.insert(id.to_owned(), history);
            }
        }
    }

    pub fn get(&self, id: &str) -> Option<&SensorHistory> {
        self.sensors.get(id)
    }

    /// Resets session statistics but keeps the recent graph samples.
    pub fn reset_session(&mut self) {
        for history in self.sensors.values_mut() {
            history.count = 0;
            history.sum = 0.0;
            if let Some(last) = history.samples.back().copied() {
                history.min = last as f64;
                history.max = last as f64;
            }
        }
    }

    /// Drops sensors that have not been reported for a whole snapshot so the store
    /// cannot grow without bound when hardware disappears.
    pub fn retain(&mut self, mut keep: impl FnMut(&str) -> bool) {
        self.sensors.retain(|id, _| keep(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_stats_and_bounds_capacity() {
        let mut store = HistoryStore::new(3);
        for value in [5.0, 1.0, 9.0, 3.0] {
            store.record("cpu", value);
        }
        let history = store.get("cpu").unwrap();
        assert_eq!(history.samples.len(), 3);
        assert_eq!(history.min, 1.0);
        assert_eq!(history.max, 9.0);
        assert_eq!(history.average(), Some(4.5));
        store.reset_session();
        assert_eq!(store.get("cpu").unwrap().average(), None);
        store.record("cpu", f64::NAN);
        assert_eq!(store.get("cpu").unwrap().count, 0);
    }
}
