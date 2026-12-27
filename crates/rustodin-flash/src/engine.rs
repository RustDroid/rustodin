use std::time::{Duration, Instant};

use rustodin_diagnostics::{Coded, DeviceCondition, Diagnosis, ErrorCode, Stage};
use rustodin_protocol::{After, ProtocolError, Session, WriteAuthorization};

use crate::FlashPlan;

/// What is happening right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress<'a> {
    /// The first byte is about to be written.
    Started,
    Image {
        index: usize,
        count: usize,
        partition: &'a str,
        file: &'a str,
        len: u64,
    },
    /// Bytes the device confirmed: in the whole operation and in this image.
    Bytes {
        done: u64,
        total: u64,
        image: u64,
    },
    ImageDone {
        partition: &'a str,
    },
    /// Every image was confirmed and the session is being closed.
    Closing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub partitions: Vec<String>,
    pub bytes: u64,
    pub elapsed: Duration,
    /// False when the device never answered the restart request. The images
    /// were confirmed all the same.
    pub reboot_confirmed: bool,
}

/// Flashes a prepared plan.
///
/// There is no way to stop it: an interrupted write leaves the device in a
/// worse state than a finished one. Any error ends the operation at once, and
/// the diagnosis lists what had already been confirmed.
pub fn run(
    mut session: Session,
    plan: &FlashPlan,
    authorization: &WriteAuthorization,
    after: After,
    observer: &mut dyn FnMut(Progress<'_>),
) -> Result<Summary, Box<Diagnosis>> {
    let untouched = |error: &dyn std::error::Error, code| {
        Box::new(
            Diagnosis::new(code, Stage::Preparation, error.to_string())
                .on_device(DeviceCondition::OnlyRead),
        )
    };
    plan.ensure_unchanged()
        .map_err(|e| untouched(&e, e.code()))?;
    session
        .authorize(authorization)
        .map_err(|e| untouched(&e, e.code()))?;
    session
        .announce_total(plan.total)
        .map_err(|e| untouched(&e, e.code()))?;

    let start = Instant::now();
    observer(Progress::Started);
    let mut completed: Vec<String> = Vec::new();
    let mut done = 0u64;
    for (index, item) in plan.items.iter().enumerate() {
        let partition = item.target.partition.as_str();
        observer(Progress::Image {
            index,
            count: plan.items.len(),
            partition,
            file: &item.image.name,
            len: item.len,
        });
        let result = plan
            .reader(item)
            .map_err(|e| ProtocolError::Source(e.to_string()))
            .and_then(|mut reader| {
                session.send_image(&item.target, &mut reader, item.len, &mut |image| {
                    observer(Progress::Bytes {
                        done: done + image,
                        total: plan.total,
                        image,
                    });
                })
            });
        if let Err(error) = result {
            let condition = DeviceCondition::WriteStarted {
                completed,
                current: Some(partition.to_owned()),
            };
            return Err(Box::new(
                Diagnosis::new(transfer_code(&error), Stage::Transfer, error.to_string())
                    .with("context.partition", partition)
                    .with("context.file", item.image.name.clone())
                    .on_device(condition),
            ));
        }
        done += item.len;
        completed.push(partition.to_owned());
        observer(Progress::ImageDone { partition });
    }

    observer(Progress::Closing);
    let reboot_confirmed = session.finish(after).is_ok();
    Ok(Summary {
        partitions: completed,
        bytes: done,
        elapsed: start.elapsed(),
        reboot_confirmed,
    })
}

/// Once writing started, a lost connection is more than a USB problem.
fn transfer_code(error: &ProtocolError) -> ErrorCode {
    match error {
        ProtocolError::Transport(_) => ErrorCode::FlashInterrupted,
        ProtocolError::UnexpectedReply { .. } => ErrorCode::FlashSequence,
        other => other.code(),
    }
}
