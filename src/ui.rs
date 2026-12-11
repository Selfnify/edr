use crate::meter::{format_rate, Meter, RateTracker};
use indicatif::{HumanBytes, MultiProgress, ProgressBar, ProgressStyle};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const GRAY: &str = "\x1b[90m";
const GREEN: &str = "\x1b[32m";
const RED: &str = "\x1b[31m";
const RESET: &str = "\x1b[0m";
const SLOTS: usize = 5;
const NAME_WIDTH: usize = 30;
const BAR_WIDTH: usize = 30;
const DONE_HOLD: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Moving,
    Done,
    Failed,
}

struct Row {
    name: String,
    size: u64,
    done: u64,
    status: Status,
    finished_at: Option<Instant>,
}

struct Board {
    rows: Vec<Row>,
    waiting: VecDeque<usize>,
    visible: Vec<usize>,
}

pub struct Ui {
    multi: MultiProgress,
    slots: Vec<ProgressBar>,
    footer: ProgressBar,
    board: Mutex<Board>,
    rate: Mutex<RateTracker>,
    meter: Meter,
    label: &'static str,
    verb: &'static str,
    started: Instant,
    stopped: AtomicBool,
}

impl Ui {
    pub fn new(meter: Meter, label: &'static str, verb: &'static str) -> Arc<Self> {
        let multi = MultiProgress::new();
        let style = ProgressStyle::with_template("{msg}").unwrap();
        let slots = (0..SLOTS)
            .map(|_| {
                let bar = multi.add(ProgressBar::new(0));
                bar.set_style(style.clone());
                bar
            })
            .collect();
        let footer = multi.add(ProgressBar::new(0));
        footer.set_style(style);
        Arc::new(Self {
            multi,
            slots,
            footer,
            board: Mutex::new(Board {
                rows: Vec::new(),
                waiting: VecDeque::new(),
                visible: Vec::new(),
            }),
            rate: Mutex::new(RateTracker::new()),
            meter,
            label,
            verb,
            started: Instant::now(),
            stopped: AtomicBool::new(false),
        })
    }

    pub fn start_ticker(self: &Arc<Self>) {
        let ui = Arc::clone(self);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_millis(200));
            loop {
                tick.tick().await;
                if ui.stopped.load(Ordering::Relaxed) {
                    break;
                }
                ui.draw();
            }
        });
    }

    pub fn file_started(&self, name: &str, size: u64) -> usize {
        let mut board = self.board.lock().unwrap();
        let id = board.rows.len();
        board.rows.push(Row {
            name: name.to_string(),
            size,
            done: 0,
            status: Status::Moving,
            finished_at: None,
        });
        board.waiting.push_back(id);
        id
    }

    pub fn add_bytes(&self, id: usize, n: u64) {
        self.board.lock().unwrap().rows[id].done += n;
    }

    pub fn file_finished(&self, id: usize, ok: bool) {
        {
            let mut board = self.board.lock().unwrap();
            let row = &mut board.rows[id];
            row.status = if ok { Status::Done } else { Status::Failed };
            row.finished_at = Some(Instant::now());
        }
    }

    pub fn println(&self, msg: impl AsRef<str>) {
        let _ = self.multi.println(msg);
    }

    pub fn warn(&self, msg: impl AsRef<str>) {
        let msg = msg.as_ref();
        self.println(format!("warning: {msg}"));
        if let Some(tip) = crate::tips::for_message(msg) {
            self.println(format!("tip: {tip}"));
        }
    }

    pub fn summary(&self, verb: &str, ok: usize, failed: usize) {
        self.stopped.store(true, Ordering::Relaxed);
        self.draw();
        let elapsed = self.started.elapsed().as_secs_f64();
        let duration = format!("{}m {}s", elapsed as u64 / 60, elapsed as u64 % 60);
        let bytes = self.meter.total();
        let average = if elapsed > 0.0 {
            bytes as f64 / elapsed
        } else {
            0.0
        };
        let mut text = format!(
            "{verb} {ok} of {} files ({}) in {duration} · average {}",
            ok + failed,
            HumanBytes(bytes),
            format_rate(average)
        );
        if failed > 0 {
            text.push_str(&format!(" · {failed} failed"));
        }
        self.println(format!("{GREEN}{text}{RESET}"));
        for slot in &self.slots {
            slot.finish_and_clear();
        }
        self.footer.finish_and_clear();
    }

    fn draw(&self) {
        let mut board = self.board.lock().unwrap();
        let now = Instant::now();
        let Board {
            rows,
            waiting,
            visible,
        } = &mut *board;

        visible.retain(|&i| !expired(&rows[i], now));
        while visible.len() < SLOTS {
            let Some(i) = waiting.pop_front() else {
                break;
            };
            if !expired(&rows[i], now) {
                visible.push(i);
            }
        }

        for (slot, bar) in self.slots.iter().enumerate() {
            let text = visible
                .get(slot)
                .map(|&i| row_line(&rows[i]))
                .unwrap_or_default();
            bar.set_message(text);
        }

        let moving = rows.iter().filter(|r| r.status == Status::Moving).count();
        let speed = self.rate.lock().unwrap().sample(self.meter.total());
        let status = if moving == 0 {
            "No files in progress.".to_string()
        } else {
            files_line(moving, self.verb)
        };
        self.footer.set_message(format!(
            "{GRAY}{status}  ·  {} {}{RESET}",
            self.label,
            format_rate(speed)
        ));
    }
}

fn expired(row: &Row, now: Instant) -> bool {
    match row.finished_at {
        Some(t) => now.duration_since(t) >= DONE_HOLD,
        None => false,
    }
}

fn row_line(row: &Row) -> String {
    match row.status {
        Status::Moving => {
            let fraction = if row.size == 0 {
                1.0
            } else {
                (row.done as f64 / row.size as f64).min(1.0)
            };
            let filled = (fraction * BAR_WIDTH as f64) as usize;
            format!(
                "{:<w$} [{}{}] {:>3}%  {} / {}",
                row.name,
                "=".repeat(filled),
                " ".repeat(BAR_WIDTH - filled),
                (fraction * 100.0) as u32,
                HumanBytes(row.done),
                HumanBytes(row.size),
                w = NAME_WIDTH
            )
        }
        Status::Done => format!(
            "{GREEN}{:<w$} [{}] done{RESET}",
            row.name,
            "=".repeat(BAR_WIDTH),
            w = NAME_WIDTH
        ),
        Status::Failed => format!("{RED}{:<w$} failed{RESET}", row.name, w = NAME_WIDTH),
    }
}

fn files_line(n: usize, verb: &str) -> String {
    if n == 1 {
        format!("1 file is being {verb}.")
    } else {
        format!("{n} files are being {verb}.")
    }
}
