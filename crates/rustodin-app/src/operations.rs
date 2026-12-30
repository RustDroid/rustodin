//! Dry run and flash.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use rustodin_core::AppState;
use rustodin_diagnostics::{DeviceCondition, Diagnosis, ErrorCode, Stage};
use rustodin_flash::{FlashPlan, Progress, RateMeter, prepare, run};
use rustodin_logging::{Level, Module, RecordBuilder};
use rustodin_protocol::{After, HardwareConsent, WriteAuthorization};
use rustodin_storage::{HistoryEntry, Operation, OperationResult};
use rustodin_validator::{Check, CheckId, Exception, Outcome, Verdict};

use crate::{
    App, Event, FlashOptions, OperationReport, ProgressUpdate, StepOutcome, StepReport, awake,
};

/// What a dry run went through.
struct Rehearsal {
    /// Empty without a partition table.
    partitions: Vec<String>,
    bytes: u64,
}

impl App {
    /// Does everything a flash does, except writing.
    ///
    /// With a device in Download Mode it also connects and reads the partition
    /// table. Without one, the table inside the firmware is used if there is
    /// one, and the report says what could not be checked.
    pub fn dry_run(&mut self) -> Option<OperationReport> {
        if self.firmware.is_empty() {
            return None;
        }
        self.analyze()?;
        if !self.go(AppState::Simulating) {
            return None;
        }
        let start = Instant::now();
        self.log.begin_operation();
        self.begin_cancellable();
        self.log
            .write(self.info(Module::Flash, "log.dry_run").stage(Stage::DryRun));
        let mut steps = Vec::new();
        let result = self.rehearse(&mut steps);
        let success = result.is_ok() && steps.iter().all(|s| s.outcome != StepOutcome::Failed);
        let read = result.as_ref().ok();
        steps.push(StepReport::new(
            "step.hardware_pending",
            StepOutcome::NeedsHardware,
        ));
        let report = OperationReport {
            operation: Operation::DryRun,
            success,
            steps,
            partitions: read.map(|r| r.partitions.clone()).unwrap_or_default(),
            bytes: read.map_or(0, |r| r.bytes),
            elapsed: start.elapsed(),
            problem: result.err(),
            confirmed: true,
            logs: None,
        };
        self.rehearsed = success;
        if let Some(diagnosis) = &report.problem {
            self.problem(diagnosis.clone());
        }
        self.finish(&report);
        self.settle();
        Some(report)
    }

    fn rehearse(&mut self, steps: &mut Vec<StepReport>) -> Result<Rehearsal, Diagnosis> {
        use StepOutcome::{Attention, Failed, NeedsHardware, Passed};
        let verdict = self
            .report
            .as_ref()
            .map_or(Verdict::NotVerified, |r| r.verdict);
        steps.push(
            StepReport::new(
                "step.compatibility",
                match verdict {
                    Verdict::Compatible => Passed,
                    Verdict::Attention | Verdict::NotVerified => Attention,
                    Verdict::Incompatible => Failed,
                },
            )
            .arg("verdict", self.settings.lang().t(verdict.key())),
        );
        for check in self.failed_checks() {
            steps.push(StepReport {
                key: check.key,
                args: check.args,
                outcome: Failed,
            });
        }
        let connected = self.simulator.is_some()
            || self
                .device
                .as_ref()
                .is_some_and(|d| d.mode == rustodin_core::ConnectionMode::Download);
        if connected {
            self.ensure_pit().inspect_err(|_| {
                steps.push(StepReport::new("step.connection_failed", Failed));
            })?;
            self.reevaluate();
            steps.push(StepReport::new("step.connection", Passed));
            self.ensure_known_protocol()?;
        } else {
            steps.push(StepReport::new("step.no_device", NeedsHardware));
        }
        let own = self
            .firmware
            .pit
            .as_ref()
            .map(|(_, pit)| Arc::new(pit.clone()));
        let (pit, from_device) = match (self.device_pit.clone(), own) {
            (Some(pit), _) => (pit, true),
            (None, Some(pit)) => (pit, false),
            (None, None) => {
                steps.push(StepReport::new("step.no_pit", NeedsHardware));
                return self.check_images_alone(steps);
            }
        };
        let plan = self.prepare_plan(&pit).inspect_err(|_| {
            steps.push(StepReport::new("step.images_failed", Failed));
        })?;
        steps.push(
            StepReport::new("step.images", Passed)
                .arg("count", plan.items.len())
                .arg("size", rustodin_core::format::bytes(plan.total)),
        );
        let key = if from_device {
            "step.partitions_device"
        } else {
            "step.partitions_firmware"
        };
        steps.push(StepReport::new(
            key,
            if from_device { Passed } else { Attention },
        ));
        Ok(Rehearsal {
            partitions: plan
                .items
                .iter()
                .map(|item| item.target.partition.clone())
                .collect(),
            bytes: plan.total,
        })
    }

    /// The answers of the report that block the flash.
    fn failed_checks(&self) -> Vec<Check> {
        let checks = self.report.iter().flat_map(|report| &report.checks);
        checks
            .filter(|check| check.outcome == Outcome::Fail)
            .cloned()
            .collect()
    }

    /// A refusal that says why, because not everyone has the report at hand.
    fn blocked(&self, stage: Stage, original: impl Into<String>) -> Diagnosis {
        let lang = self.settings.lang();
        let blocked = Diagnosis::new(ErrorCode::SecBlocked, stage, original);
        self.failed_checks().iter().fold(blocked, |blocked, check| {
            blocked.with("context.reason", check.explanation(lang))
        })
    }

    /// Without a partition table the images can still be decoded and checked.
    fn check_images_alone(&mut self, steps: &mut Vec<StepReport>) -> Result<Rehearsal, Diagnosis> {
        let set = Arc::clone(&self.firmware);
        let (mut count, mut bytes) = (0, 0);
        for (_, package) in set.packages() {
            let images: Vec<_> = package.flashable().collect();
            for (index, image) in images.iter().enumerate() {
                let item = Some((image.name.clone(), index, images.len()));
                let read = self.reading(item, |job| {
                    rustodin_firmware::reader::check_image(&package.path, image, job)
                });
                bytes += read.map_err(|error| {
                    steps.push(StepReport::new("step.images_failed", StepOutcome::Failed));
                    Diagnosis::of(&error, Stage::DryRun).with("context.file", image.name.clone())
                })?;
                count += 1;
            }
        }
        if count == 0 {
            steps.push(StepReport::new("step.images_failed", StepOutcome::Failed));
            return Err(Diagnosis::new(
                ErrorCode::FwEmpty,
                Stage::DryRun,
                "no images to flash",
            ));
        }
        let size = rustodin_core::format::bytes(bytes);
        steps.push(
            StepReport::new("step.images", StepOutcome::Passed)
                .arg("count", count)
                .arg("size", size),
        );
        Ok(Rehearsal {
            partitions: Vec::new(),
            bytes,
        })
    }

    fn prepare_plan(&mut self, pit: &rustodin_pit::Pit) -> Result<FlashPlan, Diagnosis> {
        let set = Arc::clone(&self.firmware);
        self.reading(None, |job| prepare(&set, pit, job))
    }

    /// Stops here with a device that no public source explains how to flash.
    fn ensure_known_protocol(&self) -> Result<(), Diagnosis> {
        self.session.as_ref().map_or(Ok(()), |session| {
            session.ensure_known().map_err(|e| {
                Diagnosis::of(&e, Stage::Preparation).on_device(DeviceCondition::OnlyRead)
            })
        })
    }

    /// Whether Start may be pressed, or the reason it may not.
    #[must_use]
    pub fn flash_blocker(&self) -> Option<ErrorCode> {
        self.snapshot().flash_blocker(self.settings.hardware_flash)
    }

    /// Flashes the selected firmware.
    ///
    /// The device and the files are checked again here, whatever the interface
    /// showed before.
    pub fn flash(&mut self, options: FlashOptions) -> Option<OperationReport> {
        let blocker = self.flash_blocker().filter(|code| {
            // The new analysis decides whether this one can be accepted.
            !(options.accept_risk && *code == ErrorCode::SecBlocked)
        });
        if let Some(code) = blocker {
            let original = "the flash was not started";
            self.problem(if code == ErrorCode::SecBlocked {
                self.blocked(Stage::Compatibility, original)
            } else {
                Diagnosis::new(code, Stage::Preparation, original)
            });
            return None;
        }
        self.accepting = options.accept_risk;
        let report = self.checked_flash(options);
        // What was accepted for one flash says nothing about the next one.
        self.accepting = false;
        report
    }

    fn checked_flash(&mut self, options: FlashOptions) -> Option<OperationReport> {
        if self.accepting {
            // The exception needs the partition table, so it is read first.
            self.analyze_with_device()?;
        } else {
            self.analyze()?;
        }
        if self.state() != AppState::Ready {
            // The analysis has just explained a file with a wrong checksum.
            let checks = self.failed_checks();
            if checks.is_empty() || checks.iter().any(|c| c.id != CheckId::Integrity) {
                self.problem(self.blocked(Stage::Compatibility, "incompatible firmware"));
            }
            return None;
        }
        if !self.go(AppState::Preparing) {
            return None;
        }
        let start = Instant::now();
        self.log.begin_operation();
        self.begin_cancellable();
        // Dropped at the end of the function, on this same thread.
        let _awake = self.stay_awake();
        let operation = if self.simulator.is_some() {
            Operation::SimulatedFlash
        } else {
            Operation::Flash
        };
        let mut sent = 0;
        let result = self.flash_steps(options, &mut sent);
        self.log.end_operation();
        let (state, problem, summary) = match result {
            Ok(summary) => (AppState::Completed, None, Some(summary)),
            Err(diagnosis) => {
                let started = matches!(diagnosis.condition, DeviceCondition::WriteStarted { .. });
                let state = if started {
                    AppState::RecoveryRequired
                } else {
                    AppState::Failed
                };
                (state, Some(*diagnosis), None)
            }
        };
        // The session is over in every case. A new one needs a fresh Download Mode.
        self.close_session();
        // The device was told to leave, which says nothing about the cable.
        self.expecting_restart =
            summary.is_some() && options.auto_reboot && self.simulator.is_none();
        if let Some((_, device)) = &self.simulator {
            device.restart();
        }
        self.reevaluate();
        let mut steps = Vec::new();
        if summary.as_ref().is_some_and(|s| !s.reboot_confirmed) {
            steps.push(StepReport::new(
                "step.reboot_unconfirmed",
                StepOutcome::Attention,
            ));
        }
        let report = OperationReport {
            operation,
            success: problem.is_none(),
            steps,
            partitions: match (&summary, &problem) {
                (Some(summary), _) => summary.partitions.clone(),
                (
                    None,
                    Some(Diagnosis {
                        condition: DeviceCondition::WriteStarted { completed, .. },
                        ..
                    }),
                ) => completed.clone(),
                _ => Vec::new(),
            },
            // Also of a flash that stopped in the middle.
            bytes: sent,
            elapsed: start.elapsed(),
            problem: problem.clone(),
            confirmed: true,
            logs: None,
        };
        if let Some(diagnosis) = problem {
            self.problem(diagnosis);
        }
        self.go(state);
        self.finish(&report);
        Some(report)
    }

    /// Not being able to do this is a reason to warn, not to refuse the flash.
    pub(crate) fn stay_awake(&self) -> Option<keepawake::KeepAwake> {
        match awake::hold(self.settings.lang().t("log.awake_reason")) {
            Ok(awake) => {
                self.log.write(self.info(Module::App, "log.awake"));
                Some(awake)
            }
            Err(error) => {
                self.log.write(
                    RecordBuilder::new(Level::Warning, Module::App, "log.awake_failed")
                        .details(error.to_string()),
                );
                None
            }
        }
    }

    fn flash_steps(
        &mut self,
        options: FlashOptions,
        sent: &mut u64,
    ) -> Result<rustodin_flash::Summary, Box<Diagnosis>> {
        self.ensure_pit().map_err(Box::new)?;
        self.ensure_known_protocol().map_err(Box::new)?;
        self.reevaluate();
        let verdict = self
            .report
            .as_ref()
            .map_or(Verdict::NotVerified, |r| r.verdict);
        let accepted = self.accepted();
        if let Some(exception) = self.exception().filter(|_| accepted) {
            let key = match exception {
                Exception::UnrecognizedFirmware => "log.unrecognized",
                Exception::CustomImage => "log.false_positive",
            };
            self.log.write(
                RecordBuilder::new(Level::Warning, Module::Flash, key).stage(Stage::Preparation),
            );
        }
        let possible = verdict != Verdict::Incompatible || accepted;
        let authorization = if self.simulator.is_some() && possible {
            Some(WriteAuthorization::simulated())
        } else {
            WriteAuthorization::hardware(HardwareConsent {
                experimental_enabled: self.settings.hardware_flash && self.simulator.is_none(),
                analysis_allows: verdict.allows_flash() || accepted,
                user_confirmed: options.confirmed,
            })
        };
        let Some(authorization) = authorization else {
            let original = format!("verdict {verdict:?}, confirmed {}", options.confirmed);
            let refused = if verdict == Verdict::Incompatible {
                self.blocked(Stage::Preparation, original)
            } else {
                Diagnosis::new(ErrorCode::SecNotAuthorized, Stage::Preparation, original)
            };
            return Err(Box::new(refused.on_device(DeviceCondition::OnlyRead)));
        };
        let internal = |text: &str| {
            Box::new(
                Diagnosis::new(ErrorCode::SysInternal, Stage::Preparation, text)
                    .on_device(DeviceCondition::OnlyRead),
            )
        };
        let pit = self
            .device_pit
            .clone()
            .ok_or_else(|| internal("no partition table"))?;
        self.log.write(
            self.info(Module::Flash, "log.preparing")
                .stage(Stage::Preparation),
        );
        let plan = self
            .prepare_plan(&pit)
            .map_err(|d| Box::new(d.on_device(DeviceCondition::OnlyRead)))?;
        let session = self
            .session
            .take()
            .ok_or_else(|| internal("no open session"))?;
        let after = if options.auto_reboot {
            After::Reboot
        } else {
            After::Stay
        };

        let start = Instant::now();
        let mut meter = RateMeter::default();
        let mut update = ProgressUpdate {
            total: plan.total,
            ..ProgressUpdate::default()
        };
        let mut last_event = Duration::ZERO;
        run(
            session,
            &plan,
            &authorization,
            after,
            &mut |progress| match progress {
                Progress::Started => {
                    self.go(AppState::Flashing);
                }
                Progress::Image {
                    index,
                    count,
                    partition,
                    file,
                    len,
                } => {
                    self.log.write(
                        self.info(Module::Flash, "log.sending")
                            .stage(Stage::Transfer)
                            .arg("partition", partition)
                            .arg("size", rustodin_core::format::bytes(len))
                            .details(file),
                    );
                    update.item = Some(partition.to_owned());
                    update.position = Some((index, count));
                }
                Progress::Bytes { done, total, .. } => {
                    *sent = done;
                    let elapsed = start.elapsed();
                    meter.update(elapsed, done);
                    update.done = done;
                    update.elapsed = elapsed;
                    // Ten updates a second are smooth enough and keep the link busy.
                    if done == total
                        || elapsed.saturating_sub(last_event) >= Duration::from_millis(100)
                    {
                        last_event = elapsed;
                        update.bytes_per_second = meter.bytes_per_second();
                        update.remaining = meter.remaining(total);
                        update.samples = Arc::new(meter.samples().to_vec());
                        self.emit(Event::Progress(update.clone()));
                    }
                }
                Progress::ImageDone { partition } => self.log.write(
                    RecordBuilder::new(Level::Success, Module::Flash, "log.confirmed")
                        .stage(Stage::Transfer)
                        .arg("partition", partition),
                ),
                Progress::Closing => {
                    self.go(AppState::Verifying);
                }
            },
        )
    }

    /// Logs, records and announces a finished operation.
    pub(crate) fn finish(&mut self, report: &OperationReport) {
        let (level, key) = match (report.success, report.confirmed) {
            (true, true) => (Level::Success, "log.pass"),
            (true, false) => (Level::Warning, "log.unconfirmed"),
            (false, _) => (Level::Critical, "log.fail"),
        };
        let package = self
            .sideload
            .clone()
            .filter(|_| report.operation == Operation::Sideload);
        let lang = self.settings.lang();
        self.log.write(
            RecordBuilder::new(level, Module::Flash, key)
                .arg("operation", lang.t(report.operation.key()))
                .arg("time", rustodin_core::format::clock(report.elapsed)),
        );
        self.log.end_operation();
        let entry = HistoryEntry {
            at: Local::now(),
            operation: report.operation,
            result: match (report.success, report.confirmed) {
                (true, true) => OperationResult::Success,
                (true, false) => OperationResult::Unconfirmed,
                (false, _) => OperationResult::Failure,
            },
            model: self
                .device
                .as_ref()
                .and_then(|d| d.model())
                .map(|m| m.as_str().to_owned()),
            firmware: match &package {
                Some(package) => package.build.clone(),
                None => self
                    .firmware
                    .versions()
                    .next()
                    .map(|(_, v)| v.value.raw.clone()),
            },
            files: match &package {
                Some(package) => vec![("ZIP".to_owned(), package.file_name())],
                None => self
                    .firmware
                    .packages()
                    .map(|(s, p)| (s.to_string(), p.file_name()))
                    .collect(),
            },
            bytes: report.bytes,
            seconds: report.elapsed.as_secs(),
            code: report.problem.as_ref().map(|p| p.code),
            unrecognized: self.accepting,
        };
        if let Err(error) = self.storage.record(&entry) {
            self.problem(Diagnosis::of(&error, Stage::Finish));
        }
        let flashed = matches!(
            report.operation,
            Operation::Flash | Operation::SimulatedFlash
        );
        if report.success && flashed && self.settings.reset_after {
            self.firmware = Arc::default();
            self.report = None;
        }
        self.emit(Event::Finished(report.clone()));
        self.publish();
    }
}
