//! Datos que escribe redus en agenda.json (misma forma que agenda.Page en Go).

use serde::Deserialize;

#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct Block {
    pub title: String,
    pub account: String,
    pub color: String,
    pub link: String,
    pub join: String,
    pub time_text: String,
    pub top: i32,
    pub height: i32,
    pub left: f64,
    pub width: f64,
    pub start_ms: i64,
    pub end_ms: i64,
    pub short: bool,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct Hour {
    pub label: String,
    pub top: i32,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct AllDay {
    pub title: String,
    pub color: String,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct Upcoming {
    pub time: String,
    pub title: String,
    pub color: String,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct Legend {
    pub account: String,
    pub color: String,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct Page {
    pub date_label: String,
    pub summary: String,
    pub blocks: Vec<Block>,
    pub hours: Vec<Hour>,
    pub grid_height: i32,
    pub grid_start_ms: i64,
    pub px_per_min: f64,
    pub all_day: Vec<AllDay>,
    pub tomorrow: Vec<Upcoming>,
    pub tomorrow_label: String,
    pub legend: Vec<Legend>,
    pub multi_account: bool,
    pub synced: String,
    pub errors: Vec<String>,
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Urgency {
    Later,
    Soon,
    Now,
}

const MIN: i64 = 60_000;

impl Page {
    /// La reunión en curso o, si no hay, la próxima.
    pub fn next(&self, now: i64) -> Option<&Block> {
        self.blocks
            .iter()
            .find(|b| b.is_live(now))
            .or_else(|| self.blocks.iter().find(|b| b.start_ms > now))
    }

    /// Altura de la línea de la hora actual, si cae dentro de la grilla.
    pub fn now_top(&self, now: i64) -> Option<f64> {
        let top = (now - self.grid_start_ms) as f64 / MIN as f64 * self.px_per_min;
        (0.0..=self.grid_height as f64).contains(&top).then_some(top)
    }

    /// Igual salvo la hora de sincronización, que cambia cada minuto.
    pub fn same_content(&self, other: &Page) -> bool {
        let mut o = other.clone();
        o.synced.clone_from(&self.synced);
        *self == o
    }
}

impl Block {
    pub fn is_live(&self, now: i64) -> bool {
        self.start_ms <= now && now < self.end_ms
    }

    pub fn urgency(&self, now: i64) -> Urgency {
        match self.start_ms - now {
            left if left <= 2 * MIN => Urgency::Now,
            left if left <= 15 * MIN => Urgency::Soon,
            _ => Urgency::Later,
        }
    }

    pub fn next_label(&self, now: i64) -> String {
        if self.is_live(now) {
            let end = self.time_text.rsplit('–').next().unwrap_or_default();
            return format!("EN CURSO · TERMINA {end}");
        }
        let m = (self.start_ms - now + MIN - 1) / MIN;
        if m < 60 {
            format!("PRÓXIMA · EN {m} MIN")
        } else {
            format!("PRÓXIMA · EN {} H {:02}", m / 60, m % 60)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(title: &str, start: i64, end: i64) -> Block {
        Block {
            title: title.into(),
            account: String::new(),
            color: "#89b4fa".into(),
            link: String::new(),
            join: String::new(),
            time_text: "09:00–09:30".into(),
            top: 0,
            height: 30,
            left: 0.0,
            width: 100.0,
            start_ms: start * MIN,
            end_ms: end * MIN,
            short: false,
        }
    }

    fn page(blocks: Vec<Block>) -> Page {
        Page {
            date_label: String::new(),
            summary: String::new(),
            blocks,
            hours: vec![],
            grid_height: 100,
            grid_start_ms: 0,
            px_per_min: 1.0,
            all_day: vec![],
            tomorrow: vec![],
            tomorrow_label: String::new(),
            legend: vec![],
            multi_account: false,
            synced: "10:00".into(),
            errors: vec![],
        }
    }

    #[test]
    fn next_prefers_live_then_upcoming() {
        let p = page(vec![block("a", 10, 20), block("b", 30, 40)]);
        assert_eq!(p.next(15 * MIN).unwrap().title, "a");
        assert_eq!(p.next(20 * MIN).unwrap().title, "b");
        assert!(p.next(40 * MIN).is_none());
    }

    #[test]
    fn labels_and_urgency() {
        let b = block("a", 100, 130);
        assert_eq!(b.next_label(0), "PRÓXIMA · EN 1 H 40");
        assert_eq!(b.next_label(90 * MIN), "PRÓXIMA · EN 10 MIN");
        assert_eq!(b.next_label(110 * MIN), "EN CURSO · TERMINA 09:30");
        assert_eq!(b.urgency(0), Urgency::Later);
        assert_eq!(b.urgency(90 * MIN), Urgency::Soon);
        assert_eq!(b.urgency(99 * MIN), Urgency::Now);
    }

    #[test]
    fn now_line_and_content() {
        let p = page(vec![]);
        assert_eq!(p.now_top(50 * MIN), Some(50.0));
        assert_eq!(p.now_top(101 * MIN), None);
        let mut q = p.clone();
        q.synced = "10:01".into();
        assert!(p.same_content(&q));
        q.summary = "x".into();
        assert!(!p.same_content(&q));
    }
}
