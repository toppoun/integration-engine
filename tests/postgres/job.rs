use std::{
    io,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::{ChildExt, CommandExt},
    },
    process::{Child, Command},
    ptr, thread,
    time::Instant,
};

use windows_sys::Win32::System::{
    JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation,
        QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
    },
    Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, ResumeThread},
};

use super::{POLL_INTERVAL, POSTGRES_TIMEOUT};

pub(super) struct PostgresJob(OwnedHandle);

impl PostgresJob {
    pub(super) fn new() -> io::Result<Self> {
        // SAFETY: Null arguments create an unnamed job with a non-inheritable handle.
        let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: CreateJobObjectW returned a new owned handle.
        let job = Self(unsafe { OwnedHandle::from_raw_handle(raw) });
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: The handle is live and the initialized struct matches this information class.
        if unsafe {
            SetInformationJobObject(
                job.0.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }

    pub(super) fn observer(&self) -> io::Result<Self> {
        self.0.try_clone().map(Self)
    }

    pub(super) fn spawn_suspended(command: &mut Command) -> io::Result<Child> {
        command
            .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED)
            .spawn()
    }

    pub(super) fn assign(&self, child: &Child) -> io::Result<()> {
        // SAFETY: Both handles are live. The only caller supplies its newly spawned,
        // suspended child. It retains the child for cleanup even if assignment fails.
        if unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), child.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Lets the suspended child run. The caller resumes it only after `assign` succeeded, so
    /// every process it starts belongs to the job.
    pub(super) fn resume(child: &Child) -> io::Result<()> {
        // SAFETY: This is the primary thread handle of the caller's suspended child.
        let previous = unsafe { ResumeThread(child.main_thread_handle().as_raw_handle()) };
        match previous {
            1 => Ok(()),
            u32::MAX => Err(io::Error::last_os_error()),
            _ => Err(io::Error::other(
                "unexpected PostgreSQL thread suspend count",
            )),
        }
    }

    pub(super) fn active_processes(&self) -> io::Result<u32> {
        let mut accounting = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: The live job handle and writable output match this information class.
        if unsafe {
            QueryInformationJobObject(
                self.0.as_raw_handle(),
                JobObjectBasicAccountingInformation,
                (&raw mut accounting).cast(),
                size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                ptr::null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(accounting.ActiveProcesses)
    }

    pub(super) fn wait_empty(&self) -> io::Result<()> {
        let deadline = Instant::now() + POSTGRES_TIMEOUT;
        while self.active_processes()? != 0 {
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "owned PostgreSQL job still has active processes",
                ));
            }
            thread::sleep(POLL_INTERVAL);
        }
        Ok(())
    }

    pub(super) fn terminate_remaining(&self) -> io::Result<()> {
        if self.active_processes()? != 0 {
            // SAFETY: This private job only contains children started by this fixture
            // and their descendants. Keep its handle open to confirm termination.
            if unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) } == 0 {
                return Err(io::Error::last_os_error());
            }
            self.wait_empty()?;
        }
        Ok(())
    }
}
