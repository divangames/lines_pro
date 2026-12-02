use eframe::egui::{self, RichText};
use std::{
    hint::black_box,
    path::PathBuf,
    sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering}},
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use crate::{widgets, MUTED};

const BATCH: u64 = 1024;

struct Run {
    started: Instant,
    deadline: Instant,
    seconds: u64,
    cancelled: Arc<AtomicBool>,
    counters: Vec<Arc<AtomicU64>>,
    workers: Vec<JoinHandle<()>>,
    reason: String,
}

/// Owns native CPU workers. Opening the UI does not start any workload.
pub struct CpuTest {
    monitor:crate::native_cpu::Cpu,
    selected_workers: usize,
    maximum_workers: usize,
    seconds: u64,
    run: Option<Run>,
    result: Option<serde_json::Value>,
    result_path: String,
    error: String,
}

fn bounded_workers(requested: usize, available: usize) -> usize {
    requested.clamp(1, available.max(1))
}
fn deadline_reached(now: Instant, deadline: Instant) -> bool { now >= deadline }

impl Default for CpuTest {
    fn default() -> Self {
        let maximum_workers=thread::available_parallelism().map(|n|n.get()).unwrap_or(1);
        Self {monitor:Default::default(),selected_workers:maximum_workers,maximum_workers,seconds:60,run:None,result:None,result_path:String::new(),error:String::new()}
    }
}

impl CpuTest {
    pub fn smoke_wave(&mut self){self.selected_workers=1;self.seconds=3;self.start();}
    pub fn smoke_cancel(&mut self){self.selected_workers=1;self.seconds=1;self.start();self.stop();}
    pub fn active(&self) -> bool { self.run.is_some() }

    fn start(&mut self) {
        if self.active() { return; }
        self.error.clear(); self.result=None; self.result_path.clear();
        let started=Instant::now();
        let seconds=self.seconds.clamp(1,600);
        let deadline=started+Duration::from_secs(seconds);
        let cancelled=Arc::new(AtomicBool::new(false));
        let count=bounded_workers(self.selected_workers,self.maximum_workers);
        let mut run=Run {started,deadline,seconds,cancelled:cancelled.clone(),counters:Vec::new(),workers:Vec::new(),reason:String::new()};
        for index in 0..count {
            let counter=Arc::new(AtomicU64::new(0));
            let worker_counter=counter.clone();
            let worker_cancel=cancelled.clone();
            let spawn=thread::Builder::new().name(format!("linea-cpu-{index}")).spawn(move || {
                let mut value=0.25+(index as f64)*0.0001;
                // Bound each cancellation interval; every worker enforces its own deadline.
                while !worker_cancel.load(Ordering::Acquire) && !deadline_reached(Instant::now(),deadline) {
                    for _ in 0..BATCH {
                        let input=black_box(value);
                        value=black_box((input.sin().mul_add(input.cos(),1.25)).sqrt());
                    }
                    black_box(value);
                    worker_counter.fetch_add(BATCH,Ordering::Relaxed);
                }
            });
            match spawn {
                Ok(worker)=>{run.counters.push(counter);run.workers.push(worker);}
                Err(error)=>{
                    self.error=format!("Не удалось создать поток нагрузки: {error}");
                    run.reason="Ошибка создания рабочих потоков".into();
                    run.cancelled.store(true,Ordering::Release);
                    break;
                }
            }
        }
        self.run=Some(run);
        self.poll();
    }

    /// Requests cancellation without blocking the UI. Workers finish their short current batch.
    pub fn stop(&mut self) {
        if let Some(run)=&mut self.run {
            if run.reason.is_empty() { run.reason="Остановлено пользователем".into(); }
            run.cancelled.store(true,Ordering::Release);
        }
        self.poll();
    }

    fn poll(&mut self) {
        let Some(run)=&mut self.run else {return;};
        if run.reason.is_empty() && deadline_reached(Instant::now(),run.deadline) {
            run.reason="Заданное время истекло".into();
            run.cancelled.store(true,Ordering::Release);
        }
        if run.workers.iter().any(|worker|!worker.is_finished()) { return; }
        let run=self.run.take().unwrap();
        self.finish(run);
    }

    fn finish(&mut self,mut run:Run) {
        let mut panicked=false;
        for worker in run.workers.drain(..) { if worker.join().is_err() {panicked=true;} }
        let elapsed=run.started.elapsed().as_secs_f64();
        let per_worker:Vec<u64>=run.counters.iter().map(|v|v.load(Ordering::Relaxed)).collect();
        let iterations:u64=per_worker.iter().sum();
        if panicked {run.reason="Рабочий поток завершился с ошибкой".into();}
        if run.reason.is_empty() {run.reason="Рабочие потоки завершены".into();}
        let report=serde_json::json!({
            "test":"linea-cpu-f64-v1", "requestedSeconds":run.seconds,
            "elapsedSeconds":elapsed, "workers":per_worker.len(),
            "completedIterations":iterations, "iterationsPerWorker":per_worker,
            "iterationsPerSecond":iterations as f64/elapsed.max(0.001),
            "stopReason":run.reason, "workerPanic":panicked,
            "temperatureMonitoring":false,
            "stabilityVerdict":"Не устанавливается автоматически"
        });
        let root=std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.join("reports"))).unwrap_or_else(||PathBuf::from("reports"));
        let args:Vec<_>=std::env::args().collect();let root=args.windows(2).find(|a|a[0]=="--stress-ui-smoke").map(|a|PathBuf::from(&a[1])).unwrap_or(root);
        let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let path=root.join(format!("cpu-stress-{stamp}.json"));
        self.result_path=path.display().to_string();
        if let Err(error)=crate::stress_report::save(&path,&report){self.error=format!("Не удалось сохранить результат: {error}");}
        self.result=Some(report);
    }

    pub fn ui(&mut self,ui:&mut egui::Ui,smoke:bool) {
        self.poll();
        if self.active(){self.monitor.tick(ui.ctx());}
        if ui.input(|i|i.key_pressed(egui::Key::Escape)) {self.stop();}
        ui.label(crate::title("Стресс-тест процессора",22.));
        ui.label(RichText::new("Собственная многопоточная вычислительная нагрузка Линии").color(MUTED));
        ui.add_space(12.);
        if self.result.is_some()&&!self.active(){
        if let Some(result)=&self.result {
            widgets::section(ui,widgets::Icon::Cpu,"Результат",|ui| {
                ui.label(result["stopReason"].as_str().unwrap_or("Завершено"));
                widgets::row(ui,"Время",format!("{:.1} с",result["elapsedSeconds"].as_f64().unwrap_or(0.)));
                widgets::row(ui,"Итераций выполнено",result["completedIterations"].to_string());
                ui.add(egui::Label::new("Завершение не подтверждает стабильность процессора во всех программах. Аппаратные ошибки автоматически не диагностируются.").wrap());
                if !self.result_path.is_empty(){crate::stress_report::actions(ui,&PathBuf::from(&self.result_path),&mut self.error);}
            });
        }
            if ui.add(widgets::button("К параметрам CPU-теста")).clicked(){self.result=None;}
            if !self.error.is_empty(){ui.colored_label(crate::RED,&self.error);}
            return;
        }
        if let Some(run)=&self.run {
            let elapsed=run.started.elapsed().as_secs_f64();
            let completed:u64=run.counters.iter().map(|v|v.load(Ordering::Relaxed)).sum();
            let stopping=run.cancelled.load(Ordering::Acquire);
            let workers=run.workers.len();
            let seconds=run.seconds;
            widgets::section(ui,widgets::Icon::Cpu,if stopping{"Завершаем нагрузку"}else{"Нагрузка выполняется"},|ui| {
                widgets::row(ui,"Время",format!("{elapsed:.1} / {seconds} с"));
                widgets::row(ui,"Рабочих потоков",workers.to_string());
                widgets::row(ui,"Итераций выполнено",completed.to_string());
                widgets::row(ui,"Итераций в секунду",format!("{:.0}",completed as f64/elapsed.max(0.001)));
                ui.add_space(10.);self.monitor.overview(ui);ui.add_space(10.);
                if ui.add_enabled(!stopping,widgets::primary("Остановить · Esc")).clicked(){self.stop();}
            });
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        } else {
            widgets::section(ui,widgets::Icon::Settings,"Параметры нагрузки",|ui| {
                widgets::control_row(ui,|ui| {
                    ui.add_sized([120.,38.],egui::Label::new("Рабочие потоки"));
                    widgets::field_scope(ui,|ui|{widgets::combo("cpu-workers").selected_text(self.selected_workers.to_string()).show_ui(ui,|ui| {
                        for n in 1..=self.maximum_workers {ui.selectable_value(&mut self.selected_workers,n,n.to_string());}
                    });});
                    ui.label(RichText::new(format!("Доступно системе: {}",self.maximum_workers)).small().color(MUTED));
                });
                widgets::control_row(ui,|ui| {
                    ui.add_sized([120.,38.],egui::Label::new("Длительность"));
                    for seconds in [60,300,600] {widgets::choice(ui,&mut self.seconds,seconds,format!("{} мин",seconds/60));}
                });
                ui.add(egui::Label::new("Тест увеличивает нагрузку, нагрев и энергопотребление ЦПУ. Сохраните работу. Температурная остановка в этом тесте недоступна.").wrap());
                if ui.add_enabled(!smoke,widgets::primary("Начать нагрузку на ЦПУ")).clicked() {self.start();}
            });
        }
        if !self.error.is_empty(){ui.colored_label(crate::RED,&self.error);}
    }
}

impl Drop for CpuTest {
    fn drop(&mut self) {
        if let Some(mut run)=self.run.take() {
            run.cancelled.store(true,Ordering::Release);
            if run.reason.is_empty(){run.reason="Окно тестов закрыто".into();}
            // No detached worker can keep burning CPU after the window closes.
            self.finish(run);
        }
    }
}

#[cfg(test)]mod tests {
    use super::*;
    #[test]fn worker_count_is_bounded(){assert_eq!(bounded_workers(0,8),1);assert_eq!(bounded_workers(99,8),8);assert_eq!(bounded_workers(2,0),1);}
    #[test]fn independent_deadline_boundary(){let now=Instant::now();assert!(!deadline_reached(now,now+Duration::from_millis(1)));assert!(deadline_reached(now,now));}
    #[test]fn opening_state_does_not_start_workers(){let state=CpuTest::default();assert!(!state.active());assert!(state.selected_workers>=1);}
}

